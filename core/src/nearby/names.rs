//! Makes what other devices call themselves and their files fit to be shown and saved, and says what
//! a file is by its name.

use localsend::util::filename::{Rules, sanitize};

/// The longest name of a file, in bytes. File systems take 255, and a number may follow.
const LONGEST: usize = 240;
/// The longest name of a device, in letters
const LONGEST_DEVICE: usize = 60;

/// Whether `letter` only changes how those around it are shown. With them a name can look like
/// another one: "exe.jpg" can end in "gpj.exe".
fn is_trick(letter: char) -> bool {
    matches!(letter, '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// `name`, which another device gave its file, as a name that can't lead out of a folder and that
/// this system takes.
pub fn file_name(name: &str) -> String {
    let name: String = name.chars().filter(|letter| !is_trick(*letter)).collect();
    let name = sanitize(&shortened(&name), Rules::current());
    // Android's gallery and players leave out every folder that has one.
    if name.eq_ignore_ascii_case(".nomedia") {
        return format!("_{name}");
    }
    name
}

/// As [`file_name`] for a file in a folder, which is named with where it is in there. What this gives
/// has `/` between the folders and can't lead out of where it is put either.
pub fn file_path(name: &str) -> String {
    let parts = name.split(['/', '\\']);
    let parts = parts.filter(|part| !matches!(part.trim(), "" | "." | ".."));
    let parts: Vec<String> = parts.map(file_name).collect();
    match parts.is_empty() {
        true => file_name(""),
        false => parts.join("/"),
    }
}

/// What a file with `text` is called: how its first line begins.
pub fn text_file(text: &str) -> String {
    const LETTERS: usize = 40;
    let line = text.trim_start().lines().next().unwrap_or_default();
    let begins: String = line.chars().take(LETTERS).collect();
    file_name(&format!("{}.txt", begins.trim()))
}

/// `name` cut before its ending, which says what it is, if it is too long.
fn shortened(name: &str) -> String {
    if name.len() <= LONGEST {
        return name.to_owned();
    }
    let ending = match name.rfind('.') {
        Some(dot) if name.len() - dot <= 16 => &name[dot..],
        _ => "",
    };
    let mut end = LONGEST - ending.len();
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned() + ending
}

/// What a device says of itself, in one line that isn't too long, if anything is left of it.
pub fn said(text: &str) -> Option<String> {
    let text = text
        .chars()
        .filter(|letter| !is_trick(*letter))
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .take(LONGEST_DEVICE)
        .collect::<String>();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The media type of the file `name`, by its ending. LocalSend shows a picture for it, and puts
/// pictures and videos into the gallery of a phone.
pub fn media_type(name: &str) -> &'static str {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "3gp" => "video/3gpp",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "htm" | "html" => "text/html",
        "md" => "text/markdown",
        "json" => "application/json",
        "zip" => "application/zip",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stays_in_its_folder() {
        for name in ["../../up", "..\\..\\up", "/etc/up", "C:\\up", "a/../../up"] {
            let name = file_name(name);
            assert!(!name.contains(['/', '\\', ':']), "{name}");
        }
        for name in ["..", ".", "", " ", "\u{202e}"] {
            assert!(["untitled", "_"].contains(&file_name(name).as_str()));
        }
        assert_eq!(file_name("line\nbreak\0.txt"), "line_break_.txt");
        assert_eq!(file_name(".nomedia"), "_.nomedia");
        #[cfg(windows)]
        assert_eq!(file_name("con.txt"), "_.txt");
    }

    #[test]
    fn a_text_is_called_what_it_begins_with() {
        assert_eq!(text_file("\n Milk, eggs\nand bread"), "Milk, eggs.txt");
        assert_eq!(text_file(&"ø".repeat(90)), "ø".repeat(40) + ".txt");
        assert_eq!(text_file("https://a/b"), "https___a_b.txt");
    }

    #[test]
    fn a_folder_stays_where_it_is_put() {
        assert_eq!(file_path("Folder/inner/a.txt"), "Folder/inner/a.txt");
        assert_eq!(file_path("Folder\\inner\\a.txt"), "Folder/inner/a.txt");
        assert_eq!(file_path("a.txt"), "a.txt");
        for name in ["../../up", "/up", "./up", "..\\up", "//up/", " .. /up"] {
            assert_eq!(file_path(name), "up", "{name}");
        }
        for name in ["", "/", "..", "../.."] {
            assert_eq!(file_path(name), "untitled", "{name}");
        }
        assert_eq!(file_path("folder/.nomedia"), "folder/_.nomedia");
        #[cfg(windows)]
        assert_eq!(file_path("C:\\con\\up"), "C_/_/up");
        assert_eq!(file_path("a\u{202e}/\u{202e}/b"), "a/untitled/b");
    }

    #[test]
    fn a_name_that_can_stay_does() {
        for name in [
            "README",
            "archive.tar.gz",
            ".profile",
            "čřž ñåø.mp3",
            "写真 (1).jpeg",
            "🎵 #1 & 100% 'a'.m4a",
        ] {
            assert_eq!(file_name(name), name);
        }
    }

    #[test]
    fn a_name_cant_pretend_to_end_in_something_else() {
        assert_eq!(file_name("picture\u{202e}gpj.exe"), "picturegpj.exe");
    }

    #[test]
    fn a_long_name_keeps_its_ending() {
        let name = file_name(&("ø".repeat(200) + ".mp4"));
        assert!(name.len() <= LONGEST && name.ends_with("ø.mp4"), "{name}");
        let name = file_name(&"a".repeat(400));
        assert_eq!(name.len(), LONGEST);
    }

    #[test]
    fn a_device_is_named_in_one_line() {
        assert_eq!(said("  A phone\n "), Some("A phone".into()));
        assert_eq!(said("\u{202e} \n"), None);
        let long = said(&"ø".repeat(500)).unwrap();
        assert_eq!(long.chars().count(), LONGEST_DEVICE);
    }
}
