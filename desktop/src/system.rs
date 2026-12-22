//! What Windows knows about its user.

use windows::Win32::Globalization::{GetUserDefaultGeoName, GetUserDefaultLocaleName};

/// The longest name of a locale, from Windows' headers.
const LOCALE_NAME_MAX_LENGTH: usize = 85;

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

/// The user's language, such as "tr".
pub fn language() -> String {
    let mut buffer = [0; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: the binding passes the buffer's length along.
    unsafe { GetUserDefaultLocaleName(&mut buffer) };
    match text(&buffer).split('-').next() {
        Some(language) if !language.is_empty() => language.to_lowercase(),
        _ => "en".into(),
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
}
