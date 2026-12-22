//! What Windows knows about its user.

use std::{cmp::Ordering, ffi::CString};

use windows::{
    Win32::Globalization::{
        CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringEx, GetUserDefaultGeoName,
        GetUserPreferredUILanguages, LINGUISTIC_IGNORECASE, MUI_LANGUAGE_NAME,
        NORM_LINGUISTIC_CASING, UErrorCode, uloc_getDisplayLanguage, uloc_getDisplayName,
    },
    core::{PCSTR, PCWSTR, PWSTR},
};

use crate::language;

/// The text in a buffer Windows filled, up to its first zero.
fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|letter| *letter == 0);
    String::from_utf16_lossy(&buffer[..end.unwrap_or(buffer.len())])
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
