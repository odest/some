//! The libmpv calls the player needs. `libmpv-2.dll` is loaded when something is to play, so the
//! app opens without it too.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    fmt::Display,
    path::PathBuf,
    ptr,
    sync::OnceLock,
    time::Duration,
};

use windows::{
    Win32::{
        Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D},
        System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            LoadLibraryExW,
        },
    },
    core::{HSTRING, Interface, PCSTR},
};

const PARAM_INVALID: c_int = 0;
const PARAM_API_TYPE: c_int = 1;
const PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;
const PARAM_SKIP_RENDERING: c_int = 13;
const PARAM_D3D11_INIT_PARAMS: c_int = 21;
const PARAM_D3D11_FBO: c_int = 22;
const UPDATE_FRAME: u64 = 1;

const EVENT_NONE: c_int = 0;
const EVENT_LOG_MESSAGE: c_int = 2;
const EVENT_COMMAND_REPLY: c_int = 5;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const EVENT_PLAYBACK_RESTART: c_int = 21;
const EVENT_PROPERTY_CHANGE: c_int = 22;
const REASON_ERROR: c_int = 4;

const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

/// `mpv_d3d11_init_params` and `mpv_d3d11_fbo` both hold one pointer.
#[repr(C)]
struct Pointer(*mut c_void);

#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawLogMessage {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    log_level: c_int,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

type Callback = unsafe extern "C" fn(*mut c_void);

macro_rules! library {
    ($($name:ident($($argument:ty),*) $(-> $answer:ty)?;)*) => {
        struct Library {
            $($name: unsafe extern "C" fn($($argument),*) $(-> $answer)?,)*
        }

        impl Library {
            fn load() -> Result<Self, String> {
                let path = HSTRING::from(place().as_os_str());
                let module = unsafe {
                    LoadLibraryExW(
                        &path,
                        None,
                        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
                    )
                }
                .map_err(|error| format!("{path} couldn't be loaded: {error}"))?;
                Ok(Self {
                    $($name: {
                        let name = concat!(stringify!($name), "\0");
                        let address = unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) };
                        let address = address
                            .ok_or(concat!("libmpv-2.dll has no ", stringify!($name)))?;
                        // SAFETY: the types are those of `client.h` and `render.h`.
                        unsafe {
                            std::mem::transmute::<
                                unsafe extern "system" fn() -> isize,
                                unsafe extern "C" fn($($argument),*) $(-> $answer)?,
                            >(address)
                        }
                    },)*
                })
            }
        }
    };
}

library! {
    mpv_create() -> *mut c_void;
    mpv_initialize(*mut c_void) -> c_int;
    mpv_terminate_destroy(*mut c_void);
    mpv_error_string(c_int) -> *const c_char;
    mpv_set_option_string(*mut c_void, *const c_char, *const c_char) -> c_int;
    mpv_command_async(*mut c_void, u64, *mut *const c_char) -> c_int;
    mpv_observe_property(*mut c_void, u64, *const c_char, c_int) -> c_int;
    mpv_request_log_messages(*mut c_void, *const c_char) -> c_int;
    mpv_wait_event(*mut c_void, f64) -> *mut RawEvent;
    mpv_set_wakeup_callback(*mut c_void, Option<Callback>, *mut c_void);
    mpv_render_context_create(*mut *mut c_void, *mut c_void, *mut RenderParam) -> c_int;
    mpv_render_context_set_update_callback(*mut c_void, Option<Callback>, *mut c_void);
    mpv_render_context_update(*mut c_void) -> u64;
    mpv_render_context_render(*mut c_void, *mut RenderParam) -> c_int;
    mpv_render_context_free(*mut c_void);
}

/// Where the library is: beside the app, never where someone else could have put another.
fn place() -> PathBuf {
    let app = std::env::current_exe().unwrap_or_default();
    let mut folders = app.ancestors().skip(1);
    let beside = folders.next().unwrap_or(&app).join("libmpv-2.dll");
    // Tests run from further down in the build's folder.
    let above = || {
        folders
            .map(|folder| folder.join("libmpv-2.dll"))
            .find(|path| path.exists())
    };
    if cfg!(test) && !beside.exists() {
        return above().unwrap_or(beside);
    }
    beside
}

fn library() -> Result<&'static Library, String> {
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    LIBRARY
        .get_or_init(Library::load)
        .as_ref()
        .map_err(Clone::clone)
}

impl Library {
    fn check(&self, code: c_int) -> Result<(), String> {
        if code < 0 {
            let message = unsafe { CStr::from_ptr((self.mpv_error_string)(code)) };
            return Err(format!("mpv: {}", message.to_string_lossy()));
        }
        Ok(())
    }
}

/// What a property that is watched is now, or `None` while it has no value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Flag(bool),
    Number(f64),
    /// What has more parts comes as JSON.
    Text(String),
    None,
}

/// What mpv tells about what it does.
#[derive(Debug)]
pub enum Event {
    /// The property watched under this number changed.
    Property(u64, Value),
    /// The command sent under this number is done.
    Done(u64),
    /// The file is open and its tracks are known.
    Loaded,
    /// Playback goes on after opening a file or seeking.
    Restarted,
    /// The file was played, or another took its place.
    Ended,
    /// The file couldn't be opened or played on.
    Failed(String),
    /// Something mpv warns of.
    Warning { from: String, text: String },
}

/// One mpv, which plays one file at a time.
pub struct Mpv {
    handle: *mut c_void,
    library: &'static Library,
}

// SAFETY: any thread may call mpv's functions, and `&mut` or ownership keeps it to one at a time.
unsafe impl Send for Mpv {}

impl Mpv {
    /// Starts mpv with these options, by name.
    pub fn new(options: &[(&str, &str)]) -> Result<Self, String> {
        let library = library()?;
        let handle = unsafe { (library.mpv_create)() };
        if handle.is_null() {
            return Err("mpv couldn't be created".into());
        }
        let mpv = Self { handle, library };
        for (name, value) in options {
            let (name_text, value) = (text(name)?, text(value)?);
            library
                .check(unsafe {
                    (library.mpv_set_option_string)(handle, name_text.as_ptr(), value.as_ptr())
                })
                .map_err(|error| format!("{name}: {error}"))?;
        }
        library.check(unsafe { (library.mpv_request_log_messages)(handle, c"warn".as_ptr()) })?;
        library.check(unsafe { (library.mpv_initialize)(handle) })?;
        Ok(mpv)
    }

    /// Sends a command without waiting for it. [`Event::Done`] with `number` follows, unless it
    /// is 0.
    pub fn command(&self, number: u64, arguments: &[&str]) -> Result<(), String> {
        let arguments = arguments
            .iter()
            .map(text)
            .collect::<Result<Vec<CString>, String>>()?;
        let mut pointers: Vec<_> = arguments.iter().map(|argument| argument.as_ptr()).collect();
        pointers.push(ptr::null());
        self.library.check(unsafe {
            (self.library.mpv_command_async)(self.handle, number, pointers.as_mut_ptr())
        })
    }

    pub fn set(&self, property: &str, value: impl Display) -> Result<(), String> {
        self.command(0, &["set", property, &value.to_string()])
    }

    /// Tells of changes of `property`, a yes or no, under `number`.
    pub fn watch_flag(&self, number: u64, property: &CStr) -> Result<(), String> {
        self.watch(number, property, FORMAT_FLAG)
    }

    /// Tells of changes of `property`, a number, under `number`.
    pub fn watch_number(&self, number: u64, property: &CStr) -> Result<(), String> {
        self.watch(number, property, FORMAT_DOUBLE)
    }

    /// Tells of changes of `property`, a text or a list, under `number`.
    pub fn watch_text(&self, number: u64, property: &CStr) -> Result<(), String> {
        self.watch(number, property, FORMAT_STRING)
    }

    fn watch(&self, number: u64, property: &CStr, format: c_int) -> Result<(), String> {
        self.library.check(unsafe {
            (self.library.mpv_observe_property)(self.handle, number, property.as_ptr(), format)
        })
    }

    /// Has mpv call `wake` with `data`, on any thread, whenever there are new events.
    ///
    /// # Safety
    ///
    /// `data` must stay valid for `wake` until this is dropped.
    pub unsafe fn on_events(&self, wake: Callback, data: *mut c_void) {
        unsafe { (self.library.mpv_set_wakeup_callback)(self.handle, Some(wake), data) };
    }

    /// The next thing mpv has to tell, if there is any. Only one thread may ask.
    pub fn event(&self) -> Option<Event> {
        self.wait(Duration::ZERO)
    }

    /// The same, after waiting for it this long at most.
    pub fn wait(&self, time: Duration) -> Option<Event> {
        loop {
            // SAFETY: the event and what it points to stay valid until the next call.
            let event = unsafe { &*(self.library.mpv_wait_event)(self.handle, time.as_secs_f64()) };
            return Some(match event.id {
                EVENT_NONE => return None,
                EVENT_PROPERTY_CHANGE => {
                    let property = unsafe { &*event.data.cast::<RawProperty>() };
                    let value = match property.format {
                        FORMAT_FLAG => Value::Flag(unsafe { *property.data.cast::<c_int>() } != 0),
                        FORMAT_DOUBLE => Value::Number(unsafe { *property.data.cast::<f64>() }),
                        FORMAT_STRING => {
                            let text = unsafe { *property.data.cast::<*const c_char>() };
                            let text = unsafe { CStr::from_ptr(text) };
                            Value::Text(text.to_string_lossy().into_owned())
                        }
                        _ => Value::None,
                    };
                    Event::Property(event.userdata, value)
                }
                EVENT_COMMAND_REPLY if event.userdata != 0 => Event::Done(event.userdata),
                EVENT_FILE_LOADED => Event::Loaded,
                EVENT_PLAYBACK_RESTART => Event::Restarted,
                EVENT_END_FILE => {
                    let end = unsafe { &*event.data.cast::<RawEndFile>() };
                    match self.library.check(end.error) {
                        Err(error) if end.reason == REASON_ERROR => Event::Failed(error),
                        _ => Event::Ended,
                    }
                }
                EVENT_LOG_MESSAGE => {
                    let message = unsafe { &*event.data.cast::<RawLogMessage>() };
                    let read = |text| {
                        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
                        text.trim().to_owned()
                    };
                    Event::Warning {
                        from: read(message.prefix),
                        text: read(message.text),
                    }
                }
                _ => continue,
            });
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe {
            (self.library.mpv_set_wakeup_callback)(self.handle, None, ptr::null_mut());
            (self.library.mpv_terminate_destroy)(self.handle);
        }
    }
}

fn text(text: impl AsRef<str>) -> Result<CString, String> {
    CString::new(text.as_ref()).map_err(|_| "mpv takes no text with a null in it".into())
}

/// Draws mpv's video into Direct3D 11 textures. It must be dropped before its [`Mpv`].
pub struct Renderer {
    context: *mut c_void,
    library: &'static Library,
}

impl Renderer {
    /// Has mpv call `wake` with `data`, on any thread, whenever there is something to draw.
    ///
    /// # Safety
    ///
    /// `data` must stay valid for `wake` until the renderer is dropped.
    pub unsafe fn new(
        mpv: &Mpv,
        device: &ID3D11Device,
        wake: Callback,
        data: *mut c_void,
    ) -> Result<Self, String> {
        let library = mpv.library;
        let mut init = Pointer(device.as_raw());
        let mut params = [
            RenderParam {
                kind: PARAM_API_TYPE,
                data: c"d3d11".as_ptr().cast_mut().cast(),
            },
            RenderParam {
                kind: PARAM_D3D11_INIT_PARAMS,
                data: (&raw mut init).cast(),
            },
            RenderParam {
                kind: PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];
        let mut context = ptr::null_mut();
        library.check(unsafe {
            (library.mpv_render_context_create)(&mut context, mpv.handle, params.as_mut_ptr())
        })?;
        unsafe {
            (library.mpv_render_context_set_update_callback)(context, Some(wake), data);
        }
        Ok(Self { context, library })
    }

    /// Whether a new frame is due.
    pub fn has_frame(&self) -> bool {
        unsafe { (self.library.mpv_render_context_update)(self.context) & UPDATE_FRAME != 0 }
    }

    /// Draws the frame that is due, or the last one again.
    pub fn draw(&self, texture: &ID3D11Texture2D) -> Result<(), String> {
        let mut target = Pointer(texture.as_raw());
        self.render(PARAM_D3D11_FBO, (&raw mut target).cast())
    }

    /// Lets the frame that is due go by without drawing it.
    pub fn skip(&self) -> Result<(), String> {
        let mut skip: c_int = 1;
        self.render(PARAM_SKIP_RENDERING, (&raw mut skip).cast())
    }

    fn render(&self, kind: c_int, data: *mut c_void) -> Result<(), String> {
        // mpv announces a frame when it is due, since `video-timing-offset` is 0.
        let mut block: c_int = 0;
        let mut params = [
            RenderParam { kind, data },
            RenderParam {
                kind: PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&raw mut block).cast(),
            },
            RenderParam {
                kind: PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];
        self.library.check(unsafe {
            (self.library.mpv_render_context_render)(self.context, params.as_mut_ptr())
        })
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            (self.library.mpv_render_context_set_update_callback)(
                self.context,
                None,
                ptr::null_mut(),
            );
            (self.library.mpv_render_context_free)(self.context);
        }
    }
}
