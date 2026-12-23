//! Textures mpv draws frames into and the window shows, without a copy through main memory.

use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui_kit::{DevicePixels, SharedTexture, size};
use windows::{
    Win32::{
        Foundation::{HMODULE, S_OK},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1},
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{Error, HRESULT, Interface, PCWSTR, Result},
};

use super::mpv::Renderer;

/// A width and a height in pixels.
pub type Pixels = (u32, u32);

/// The newest frame, until the window takes it, and the number it was drawn with.
pub type Newest = Mutex<Option<(u64, Arc<SharedTexture>)>>;

struct Texture {
    texture: ID3D11Texture2D,
    mutex: IDXGIKeyedMutex,
    shared: Arc<SharedTexture>,
}

/// A graphics device of the player's own, and what it draws on.
pub struct Frames {
    pub device: ID3D11Device,
    context: ID3D11DeviceContext,
    /// Tells when the device has finished what it was asked for.
    finished: ID3D11Query,
    /// Three: one the window shows, one that waits for it, and one to draw on.
    textures: Vec<Texture>,
    size: Pixels,
}

impl Frames {
    /// `adapter` is the name of the graphics card the window is drawn with. Textures can only be
    /// shared on the card they were made on.
    pub fn new(adapter: &str) -> Result<Self> {
        let (device, context) = create_device(adapter)?;
        let mut finished = None;
        unsafe {
            device.CreateQuery(
                &D3D11_QUERY_DESC {
                    Query: D3D11_QUERY_EVENT,
                    MiscFlags: 0,
                },
                Some(&mut finished),
            )?;
        }
        Ok(Self {
            device,
            context,
            finished: finished.ok_or_else(Error::empty)?,
            textures: Vec::new(),
            size: (0, 0),
        })
    }

    pub fn size(&self) -> Pixels {
        self.size
    }

    /// Makes the frames that follow this large.
    pub fn resize(&mut self, size: Pixels) -> Result<()> {
        self.textures = (0..3)
            .map(|_| Texture::new(&self.device, size))
            .collect::<Result<_>>()?;
        self.size = size;
        Ok(())
    }

    /// Draws what `renderer` has into a texture the window isn't showing, and hands it over once
    /// the graphics card has finished it. The window would wait for the card otherwise.
    pub fn draw(
        &mut self,
        renderer: &Renderer,
        number: u64,
        newest: &Newest,
    ) -> std::result::Result<(), String> {
        let failed = |error: Error| error.to_string();
        let texture = {
            let mut newest = newest.lock().unwrap();
            let free = |texture: &&Texture| Arc::strong_count(&texture.shared) == 1;
            if !self.textures.iter().any(|texture| free(&texture)) {
                // The window hasn't taken the last frame, so this one goes in its place.
                *newest = None;
            }
            // While the window is being drawn it can hold two of them.
            match self.textures.iter().find(free) {
                Some(texture) => texture,
                None => return renderer.skip(),
            }
        };
        texture.lock().map_err(failed)?;
        let drawn = renderer.draw(&texture.texture);
        unsafe { texture.mutex.ReleaseSync(0) }.map_err(failed)?;
        drawn?;
        self.finish().map_err(failed)?;
        *newest.lock().unwrap() = Some((number, texture.shared.clone()));
        Ok(())
    }

    /// Waits until the graphics card has done all it was asked for.
    fn finish(&self) -> Result<()> {
        unsafe {
            self.context.End(&self.finished);
            self.context.Flush();
            // Called directly because the safe wrapper reports "not ready" as success.
            while (Interface::vtable(&self.context).GetData)(
                Interface::as_raw(&self.context),
                Interface::as_raw(&self.finished),
                std::ptr::null_mut(),
                0,
                0,
            ) != S_OK
            {
                self.device.GetDeviceRemovedReason()?;
                std::thread::sleep(Duration::from_micros(500));
            }
        }
        Ok(())
    }
}

impl Texture {
    fn new(device: &ID3D11Device, (width, height): Pixels) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: (D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0
                | D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0) as u32,
        };
        let mut texture = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
        let texture = texture.ok_or_else(Error::empty)?;
        // SAFETY: the handle is new and no one else's.
        let handle = unsafe {
            let handle = texture.cast::<IDXGIResource1>()?.CreateSharedHandle(
                None,
                DXGI_SHARED_RESOURCE_READ.0 | DXGI_SHARED_RESOURCE_WRITE.0,
                PCWSTR::null(),
            )?;
            OwnedHandle::from_raw_handle(handle.0)
        };
        let size = size(DevicePixels(width as i32), DevicePixels(height as i32));
        Ok(Self {
            mutex: texture.cast()?,
            shared: Arc::new(SharedTexture::new(handle, size)),
            texture,
        })
    }

    /// Takes the texture for drawing on it.
    fn lock(&self) -> Result<()> {
        /// In milliseconds; the window only holds it while it draws.
        const PATIENCE: u32 = 100;
        // Called directly because the safe wrapper reports a timeout as success.
        let answer: HRESULT = unsafe {
            (Interface::vtable(&self.mutex).AcquireSync)(
                Interface::as_raw(&self.mutex),
                0,
                PATIENCE,
            )
        };
        if answer == S_OK {
            Ok(())
        } else {
            Err(Error::from_hresult(answer))
        }
    }
}

fn create_device(name: &str) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    let adapter = (0..)
        .map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok())
        .find(|adapter| {
            unsafe { adapter.GetDesc1() }.is_ok_and(|desc| {
                String::from_utf16_lossy(&desc.Description).trim_matches('\0') == name
            })
        })
        .ok_or_else(|| Error::from(DXGI_ERROR_NOT_FOUND))?;
    let (mut device, mut context) = (None, None);
    unsafe {
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
    }
    device.zip(context).ok_or_else(Error::empty)
}

/// The name of the first graphics card there is.
#[cfg(test)]
pub fn any_adapter() -> String {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.unwrap();
    let adapter = unsafe { factory.EnumAdapters1(0) }.unwrap();
    let desc = unsafe { adapter.GetDesc1() }.unwrap();
    String::from_utf16_lossy(&desc.Description)
        .trim_matches('\0')
        .to_owned()
}
