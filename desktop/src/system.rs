//! What Windows knows about its user, its clipboard for files, and its pointer.

use std::{
    cmp::Ordering, ffi::CString, mem::size_of, os::windows::ffi::OsStrExt, path::PathBuf, ptr,
};

use windows::{
    Win32::{
        Foundation::{HANDLE, HGLOBAL},
        Globalization::{
            CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringEx, GetUserDefaultGeoName,
            GetUserPreferredUILanguages, LINGUISTIC_IGNORECASE, MUI_LANGUAGE_NAME,
            NORM_LINGUISTIC_CASING, UErrorCode, uloc_getDisplayLanguage, uloc_getDisplayName,
        },
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_HDROP,
        },
        UI::{Shell::DROPFILES, WindowsAndMessaging::ShowCursor},
    },
    core::{Error, Owned, PCSTR, PCWSTR, PWSTR, Result},
};

use crate::language;

/// The text in a buffer Windows filled, up to its first zero.
fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|letter| *letter == 0);
    String::from_utf16_lossy(&buffer[..end.unwrap_or(buffer.len())])
}

/// Hides the pointer while it is over the app's windows, or shows it again. Windows counts how often
/// each is asked for, so one has to follow the other. Only for the window's thread.
pub fn show_pointer(shown: bool) {
    // SAFETY: it takes nothing but that.
    unsafe { ShowCursor(shown) };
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

/// The language the user has Windows in, such as "tr".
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
    match text(&buffer).split('-').next() {
        Some(language) if !language.is_empty() => language.to_lowercase(),
        _ => "en".into(),
    }
}

/// What the language of `code`, such as "tr" or "en-US", is called in the language of the app, with
/// its region if `whole`.
pub fn language_name(code: &str, whole: bool) -> Option<String> {
    let code = CString::new(code).ok()?;
    let app = if language::is_turkish() { c"tr" } else { c"en" };
    let [code, app] = [code.as_c_str(), app].map(|text| PCSTR(text.as_ptr().cast()));
    let mut buffer = [0; 128];
    let size = buffer.len() as i32;
    let mut status = UErrorCode(0);
    let ask = if whole {
        uloc_getDisplayName
    } else {
        uloc_getDisplayLanguage
    };
    // SAFETY: the texts end with a zero, and the buffer's length goes along.
    unsafe { ask(code, app, buffer.as_mut_ptr(), size, &mut status) };
    // Below zero are only remarks.
    let name = text(&buffer);
    (status.0 <= 0 && !name.is_empty()).then_some(name)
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
        assert!((2..=3).contains(&language().len()));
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
    fn languages_have_names() {
        let name = |code, whole| language_name(code, whole).unwrap();
        assert_eq!(name("tr", false), "Turkish");
        assert_eq!(name("pt-BR", false), "Portuguese");
        assert_eq!(name("pt-BR", true), "Portuguese (Brazil)");
        assert_eq!(name("deu", false), "German");
    }

    #[test]
    fn names_are_ordered_as_in_a_dictionary() {
        let mut names = ["Zebra", "élan", "apple", "Banana", "eleven", ""];
        names.sort_by(|a, b| compare(a, b));
        assert_eq!(names, ["", "apple", "Banana", "élan", "eleven", "Zebra"]);
    }
}
