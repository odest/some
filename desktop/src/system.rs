//! What Windows knows about its user, its clipboard for files, and its pointer.

use std::{
    cmp::Ordering,
    mem::size_of,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr,
};

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HANDLE, HGLOBAL, HWND},
        Globalization::{
            CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringEx, GetUserDefaultGeoName,
            GetUserPreferredUILanguages, LINGUISTIC_IGNORECASE, MUI_LANGUAGE_NAME,
            NORM_LINGUISTIC_CASING,
        },
        Storage::FileSystem::{GetDiskFreeSpaceExW, REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_HDROP,
            SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW},
        },
        UI::{
            Shell::DROPFILES,
            WindowsAndMessaging::{
                FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, ShowCursor,
            },
        },
    },
    core::{Error, HSTRING, Owned, PCWSTR, PWSTR, Result},
};

/// The text in a buffer Windows filled, up to its first zero.
pub fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|letter| *letter == 0);
    String::from_utf16_lossy(&buffer[..end.unwrap_or(buffer.len())])
}

/// Hides the pointer while it is over the app's windows, or shows it again. Windows counts how often
/// each is asked for, so one has to follow the other. Only for the window's thread.
pub fn show_pointer(shown: bool) {
    // SAFETY: it takes nothing but that.
    unsafe { ShowCursor(shown) };
}

/// Has the button of `window` in the taskbar flash until the user comes to it.
pub fn call_attention(window: &Window) {
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    let Ok(RawWindowHandle::Win32(handle)) = handle else {
        return;
    };
    let flash = FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: HWND(handle.hwnd.get() as _),
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: u32::MAX,
        dwTimeout: 0,
    };
    // SAFETY: the window is open.
    let _ = unsafe { FlashWindowEx(&flash) };
}

/// What the user calls this computer.
pub fn computer_name() -> String {
    let mut buffer = [0; 256];
    let mut length = buffer.len() as u32;
    let to = Some(PWSTR(buffer.as_mut_ptr()));
    // SAFETY: the length is the buffer's.
    let named = unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, to, &mut length) };
    let name = named.map(|()| text(&buffer)).unwrap_or_default();
    if name.is_empty() {
        "Windows".into()
    } else {
        name
    }
}

/// How much room is left for the user where `folder` is or will be, in bytes.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = folder.ancestors().find(|folder| folder.is_dir())?;
    let mut free = 0;
    // SAFETY: the path outlives the call.
    let asked = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) };
    asked.ok().map(|()| free)
}

/// Puts the file `new` in the place of the one at `path`, whose name, permissions, and age it takes
/// over. Both have to be on the same drive. Whatever goes wrong, there is a whole file at `path`.
pub fn replace_file(path: &Path, new: &Path) -> Result<()> {
    // Without a place for the old one, Windows can lose it halfway.
    let old = new.with_extension("old");
    let [at, by, aside] = [path, new, &old].map(|path| HSTRING::from(path.as_os_str()));
    // SAFETY: the paths live until it returns.
    let replaced = unsafe {
        ReplaceFileW(
            &at,
            &by,
            &aside,
            REPLACEFILE_IGNORE_MERGE_ERRORS,
            None,
            None,
        )
    };
    if replaced.is_err() && !path.exists() {
        _ = std::fs::rename(&old, path);
    }
    _ = std::fs::remove_file(old);
    replaced
}

/// The country the user is in, such as "TR".
pub fn region() -> String {
    let mut buffer = [0; 16];
    // SAFETY: the binding passes the buffer's length along.
    unsafe { GetUserDefaultGeoName(&mut buffer) };
    let name = text(&buffer);
    // It can be a number too, for a part of the world instead of a country.
    if name.len() == 2 && name.chars().all(|letter| letter.is_ascii_alphabetic()) {
        name
    } else {
        "US".into()
    }
}

/// The language the user has Windows in, such as "tr-TR".
pub fn language() -> String {
    let (mut count, mut length) = (0, 0);
    let mut names = |buffer| {
        // SAFETY: without a buffer it only says how long one has to be, and else gets that long a
        // one.
        unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buffer, &mut length) }
            .inspect_err(|error| log::warn!("couldn't get the language of Windows: {error}"))
            .map(|()| length)
    };
    let mut buffer = vec![0; names(None).unwrap_or(0) as usize];
    let _ = names(Some(PWSTR(buffer.as_mut_ptr())));
    // The one the user likes best is the first of the list.
    let language = text(&buffer);
    if language.is_empty() {
        "en".into()
    } else {
        language
    }
}

/// Compares text as the user's language orders it, whether in capitals or not.
pub fn compare(one: &str, other: &str) -> Ordering {
    let [one, other] = [one, other].map(|text| text.encode_utf16().collect::<Vec<u16>>());
    let flags = LINGUISTIC_IGNORECASE | NORM_LINGUISTIC_CASING;
    // SAFETY: the binding passes the lengths along. No name stands for the user's locale.
    let result = unsafe { CompareStringEx(PCWSTR::null(), flags, &one, &other, None, None, None) };
    match result {
        CSTR_LESS_THAN => Ordering::Less,
        CSTR_GREATER_THAN => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

/// `files` as programs hand them to each other: where the names start, and the names, each ended by a
/// zero and all of them by another.
fn list_of(files: &[PathBuf]) -> Vec<u8> {
    let head = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: true.into(),
        ..Default::default()
    };
    let mut list = vec![0; size_of::<DROPFILES>()];
    // SAFETY: it is as long as what is written there, which can be anywhere in memory.
    unsafe { ptr::write_unaligned(list.as_mut_ptr().cast(), head) };
    let names = files
        .iter()
        .flat_map(|file| file.as_os_str().encode_wide().chain([0]));
    list.extend(names.chain([0]).flat_map(u16::to_le_bytes));
    list
}

/// Puts `files` on the clipboard, as the Explorer does with those that are copied there. GPUI's own
/// clipboard leaves files out on Windows.
pub fn copy_files(files: &[PathBuf]) -> Result<()> {
    let list = list_of(files);
    // SAFETY: the memory is as long as the list, and belongs to Windows once it has taken it. The
    // clipboard is closed again.
    unsafe {
        let memory: Owned<HGLOBAL> = Owned::new(GlobalAlloc(GMEM_MOVEABLE, list.len())?);
        let start = GlobalLock(*memory);
        if start.is_null() {
            return Err(Error::from_thread());
        }
        ptr::copy_nonoverlapping(list.as_ptr(), start.cast(), list.len());
        // Says that it failed when nothing holds the memory any more, which is what is wanted.
        _ = GlobalUnlock(*memory);
        OpenClipboard(None)?;
        let given = EmptyClipboard()
            .and_then(|()| SetClipboardData(CF_HDROP.0.into(), Some(HANDLE(memory.0))));
        CloseClipboard()?;
        given?;
        std::mem::forget(memory);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn windows_answers_in_codes() {
        assert_eq!(region().len(), 2);
        let language = language();
        assert!((2..=3).contains(&language.split('-').next().unwrap().len()));
    }

    #[test]
    fn files_are_listed_as_windows_reads_them() {
        let files = [r"C:\Music\şarkı.mp3", r"D:\b.mp4"].map(PathBuf::from);
        let list = list_of(&files);
        assert_eq!(list[..4], 20_u32.to_le_bytes());
        // The names are in UTF-16.
        assert_eq!(list[16..20], 1_u32.to_le_bytes());
        let names: Vec<u16> = list[20..]
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let names = String::from_utf16(&names).unwrap();
        assert_eq!(names, "C:\\Music\\şarkı.mp3\0D:\\b.mp4\0\0");
    }

    #[test]
    fn names_are_ordered_as_in_a_dictionary() {
        let mut names = ["Zebra", "élan", "apple", "Banana", "eleven", ""];
        names.sort_by(|a, b| compare(a, b));
        assert_eq!(names, ["", "apple", "Banana", "élan", "eleven", "Zebra"]);
    }
}
