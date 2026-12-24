//! How a language writes numbers and times, and what it calls other languages. Windows' own copy of
//! ICU knows it for every language, as Android's does for the mobile app.

use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CString, c_void},
    ptr::{self, NonNull},
};

use windows::{
    Win32::Globalization::{
        UDAT_REL_UNIT_DAY, UDAT_REL_UNIT_HOUR, UDAT_REL_UNIT_MINUTE, UDAT_REL_UNIT_MONTH,
        UDAT_REL_UNIT_WEEK, UDAT_REL_UNIT_YEAR, UDAT_STYLE_SHORT, UDISPCTX_CAPITALIZATION_NONE,
        UErrorCode, UNUM_DECIMAL, UNUM_DECIMAL_COMPACT_SHORT, UNUM_MAX_FRACTION_DIGITS,
        UNumberFormatStyle, URelativeDateTimeFormatter, URelativeDateTimeUnit,
        uloc_getDisplayLanguage, uloc_getDisplayName, unum_close, unum_formatDouble, unum_open,
        unum_setAttribute, ureldatefmt_close, ureldatefmt_formatNumeric, ureldatefmt_open,
    },
    core::PCSTR,
};

use crate::{language, system::text};

/// What time is counted in.
#[derive(Clone, Copy)]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    fn code(self) -> URelativeDateTimeUnit {
        match self {
            Self::Minute => UDAT_REL_UNIT_MINUTE,
            Self::Hour => UDAT_REL_UNIT_HOUR,
            Self::Day => UDAT_REL_UNIT_DAY,
            Self::Week => UDAT_REL_UNIT_WEEK,
            Self::Month => UDAT_REL_UNIT_MONTH,
            Self::Year => UDAT_REL_UNIT_YEAR,
        }
    }
}

/// Something ICU opened, and how it is closed.
struct Opened<T> {
    at: NonNull<T>,
    close: unsafe fn(*mut T),
}

impl<T> Opened<T> {
    /// What `open` opens for the code of `language`, which it gets with a zero at its end.
    fn new(
        language: &str,
        open: impl FnOnce(PCSTR, *mut UErrorCode) -> *mut T,
        close: unsafe fn(*mut T),
    ) -> Option<Self> {
        let code = CString::new(language).ok()?;
        let mut status = UErrorCode(0);
        let at = NonNull::new(open(PCSTR(code.as_ptr().cast()), &mut status));
        if at.is_none() {
            log::warn!("ICU couldn't open {language}: {}", status.0);
        }
        Some(Self { at: at?, close })
    }
}

impl<T> Drop for Opened<T> {
    fn drop(&mut self) {
        // SAFETY: it was opened by the function this one belongs to, and nothing else closes it.
        unsafe { (self.close)(self.at.as_ptr()) }
    }
}

/// What ICU writes into the buffer it is given with its length, or `None` if it can't.
fn written(write: impl FnOnce(*mut u16, i32, *mut UErrorCode) -> i32) -> Option<String> {
    let mut buffer = [0; 128];
    let mut status = UErrorCode(0);
    write(buffer.as_mut_ptr(), buffer.len() as i32, &mut status);
    // Below zero are only remarks.
    let written = text(&buffer);
    (status.0 <= 0 && !written.is_empty()).then_some(written)
}

type Numbers = Opened<*mut c_void>;

/// How one language writes things. Opening it takes ICU a while, so it stays open.
struct Writer {
    short: Option<Numbers>,
    full: Option<Numbers>,
    ages: Option<Opened<URelativeDateTimeFormatter>>,
}

impl Writer {
    fn new(language: &str) -> Self {
        let numbers = |style: UNumberFormatStyle| {
            let open = |code, status| {
                // SAFETY: the code ends with a zero, and these styles take no pattern.
                unsafe { unum_open(style, ptr::null(), 0, code, ptr::null_mut(), status) }
            };
            Opened::new(language, open, |at| unsafe { unum_close(at) })
        };
        let full = numbers(UNUM_DECIMAL);
        if let Some(full) = &full {
            // SAFETY: it is open.
            unsafe { unum_setAttribute(full.at.as_ptr(), UNUM_MAX_FRACTION_DIGITS, 1) };
        }
        let ages = |code, status| {
            let (style, context) = (UDAT_STYLE_SHORT, UDISPCTX_CAPITALIZATION_NONE);
            // SAFETY: the code ends with a zero. Without numbers of ours it takes the language's.
            unsafe { ureldatefmt_open(code, ptr::null_mut(), style, context, status) }
        };
        Self {
            short: numbers(UNUM_DECIMAL_COMPACT_SHORT),
            full,
            ages: Opened::new(language, ages, |at| unsafe { ureldatefmt_close(at) }),
        }
    }
}

/// What `write` writes in the language of the app's texts.
fn with<T>(write: impl FnOnce(&Writer) -> T) -> T {
    thread_local! {
        static WRITERS: RefCell<HashMap<&'static str, Writer>> = RefCell::default();
    }
    let language = language::of_texts();
    WRITERS.with_borrow_mut(|writers| {
        write(
            writers
                .entry(language)
                .or_insert_with(|| Writer::new(language)),
        )
    })
}

fn number(numbers: Option<&Numbers>, number: f64) -> String {
    let write = |numbers: &Numbers| {
        let numbers = numbers.at.as_ptr().cast_const().cast();
        written(|buffer, size, status| {
            // SAFETY: the numbers are open, and the buffer's length goes along.
            unsafe { unum_formatDouble(numbers, number, buffer, size, ptr::null_mut(), status) }
        })
    };
    numbers
        .and_then(write)
        .unwrap_or_else(|| number.to_string())
}

/// `count` cut down to at most two or three digits, such as "1.2K".
pub fn short(count: u64) -> String {
    with(|writer| number(writer.short.as_ref(), count as f64))
}

/// `amount` in full, such as "1,240,000", with one digit after the comma unless that is a zero.
pub fn full(amount: f64) -> String {
    with(|writer| number(writer.full.as_ref(), amount))
}

/// That something was `amount` of `unit` ago, such as "2 hr. ago".
pub fn ago(amount: i64, unit: Unit) -> String {
    let ago = |ages: &Opened<URelativeDateTimeFormatter>| {
        written(|buffer, size, status| {
            let (offset, unit) = (-(amount as f64), unit.code());
            // SAFETY: as with a number.
            unsafe {
                ureldatefmt_formatNumeric(ages.at.as_ptr(), offset, unit, buffer, size, status)
            }
        })
    };
    with(|writer| writer.ages.as_ref().and_then(ago)).unwrap_or_default()
}

/// What the language of `code`, such as "tr" or "en-US", is called in the language of the app, with
/// its region if `whole`.
pub fn language_name(code: &str, whole: bool) -> Option<String> {
    let [code, app] = [code, language::of_texts()].map(CString::new);
    let (code, app) = (code.ok()?, app.ok()?);
    let ask = if whole {
        uloc_getDisplayName
    } else {
        uloc_getDisplayLanguage
    };
    written(|buffer, size, status| {
        let [code, app] = [&code, &app].map(|text| PCSTR(text.as_ptr().cast()));
        // SAFETY: the texts end with a zero, and the buffer's length goes along.
        unsafe { ask(code, app, buffer, size, status) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn languages_have_names() {
        let name = |code, whole| language_name(code, whole).unwrap();
        assert_eq!(name("tr", false), "Turkish");
        assert_eq!(name("pt-BR", false), "Portuguese");
        assert_eq!(name("pt-BR", true), "Portuguese (Brazil)");
        assert_eq!(name("deu", false), "German");
    }
}
