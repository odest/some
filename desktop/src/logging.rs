//! Writes what goes wrong to a file on this computer, and to the standard error output for whoever
//! starts the app from a terminal. Nothing of it is sent anywhere.

use std::{
    borrow::Cow,
    fs::{self, File},
    io::{self, Write},
    panic,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use log::{Level, LevelFilter, Log, Metadata, Record};
use windows::Win32::System::SystemInformation::GetLocalTime;

/// How large the file gets, in bytes, before it makes way for a new one. One old one is kept.
const LARGEST: u64 = 1024 * 1024;

struct Logger {
    file: Option<Mutex<LogFile>>,
    /// The user's folder, whose name often is theirs
    home: Option<String>,
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        // What the app itself says, and what goes wrong in what it is made of.
        metadata.target().starts_with("some") || metadata.level() == Level::Error
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let said = record.args().to_string();
        let said = fit_to_keep(&said, self.home.as_deref());
        let line = format!(
            "{} {:5} {}: {said}\n",
            now(),
            record.level(),
            record.target()
        );
        // There may be nobody to read it, which is no reason to stop.
        let _ = io::stderr().write_all(line.as_bytes());
        if let Some(file) = &self.file {
            let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = file.write(&line);
        }
    }

    fn flush(&self) {}
}

/// The time here, such as "2026-01-31 18:05:09.120".
fn now() -> String {
    // SAFETY: it only fills in what it returns.
    let now = unsafe { GetLocalTime() };
    format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, now.wMilliseconds
    )
}

/// `said` on one line and without what is nobody's business, since the file may be shown to others:
/// addresses end after their host, as YouTube's say where the user is, and `home` is left out.
fn fit_to_keep(said: &str, home: Option<&str>) -> String {
    let said = match home {
        Some(home) => Cow::Owned(said.replace(home, "~")),
        None => Cow::Borrowed(said),
    };
    let mut fit = String::with_capacity(said.len());
    let mut rest = &*said;
    while let Some(at) = rest.find("://") {
        let (before, address) = rest.split_at(at + 3);
        fit.push_str(before);
        let ends = |letter: char| letter.is_whitespace() || "\"'<>)]}".contains(letter);
        let (address, after) = address.split_at(address.find(ends).unwrap_or(address.len()));
        let host = address.find(['/', '?', '#']).unwrap_or(address.len());
        fit.push_str(&address[..host]);
        if host < address.len() {
            fit.push_str("/…");
        }
        rest = after;
    }
    fit.push_str(rest);
    // Others have a say in some of it, and could otherwise make up lines.
    fit.replace(char::is_control, " ")
}

struct LogFile {
    path: PathBuf,
    /// `None` only while it is replaced
    file: Option<File>,
    size: u64,
    largest: u64,
}

impl LogFile {
    /// Goes on with the file at `path`.
    fn open(path: PathBuf, largest: u64) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let file = append(&path)?;
        Ok(Self {
            size: file.metadata()?.len(),
            file: Some(file),
            path,
            largest,
        })
    }

    /// Writes `line` at once, so that it is there even if the app ends right after.
    fn write(&mut self, line: &str) -> io::Result<()> {
        let length = line.len() as u64;
        if self.file.is_none() || self.size > 0 && self.size + length > self.largest {
            self.file = None;
            if fs::rename(&self.path, self.path.with_extension("old.log")).is_err() {
                // Better to lose what is old than to grow on and on.
                fs::write(&self.path, "")?;
            }
            self.file = Some(append(&self.path)?);
            self.size = 0;
        }
        if let Some(file) = &mut self.file {
            file.write_all(line.as_bytes())?;
            self.size += length;
        }
        Ok(())
    }
}

fn append(path: &Path) -> io::Result<File> {
    File::options().create(true).append(true).open(path)
}

/// Starts writing to `file`, or only to the terminal without one.
pub fn init(file: Option<PathBuf>) {
    let file = file.map(|path| LogFile::open(path, LARGEST));
    let (file, failed) = match file.transpose() {
        Ok(file) => (file, None),
        Err(error) => (None, Some(error)),
    };
    let home = dirs::home_dir().map(|home| home.to_string_lossy().into_owned());
    let logger = Logger {
        file: file.map(Mutex::new),
        home: home.filter(|home| !home.is_empty()),
    };
    // Fails only if there is one already.
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        return;
    }
    log::set_max_level(LevelFilter::Info);
    log::info!("Some {} starts", env!("CARGO_PKG_VERSION"));
    if let Some(error) = failed {
        log::warn!("there is no file for the log: {error}");
    }
    // Without a terminal nobody would hear why the app has ended.
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        log::error!("{panic}");
        before(panic);
    }));
}

/// Where the log is: in the folder that stays on this computer.
pub fn file() -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("Some")
            .join("logs")
            .join("some.log"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_makes_way_for_a_new_one() {
        let folder = std::env::temp_dir().join(format!("some-logs-{}", std::process::id()));
        let path = folder.join("logs").join("some.log");
        let read = |name: &str| fs::read_to_string(path.with_file_name(name)).unwrap();
        let mut file = LogFile::open(path.clone(), 10).unwrap();
        file.write("one\n").unwrap();
        file.write("two\n").unwrap();
        drop(file);

        // The next run goes on with it.
        let mut file = LogFile::open(path.clone(), 10).unwrap();
        assert_eq!(read("some.log"), "one\ntwo\n");
        file.write("three\n").unwrap();
        assert_eq!(
            (&*read("some.old.log"), &*read("some.log")),
            ("one\ntwo\n", "three\n")
        );
        file.write("more than there is room for\n").unwrap();
        file.write("four\n").unwrap();
        assert_eq!(read("some.old.log"), "more than there is room for\n");
        assert_eq!(read("some.log"), "four\n");
        drop(file);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_private_stays_out() {
        let fit = |said| fit_to_keep(said, Some(r"C:\Users\example"));
        assert_eq!(
            fit("no (https://a.example/ip/192.0.2.1/x?key=1) and http://b.example: gone"),
            "no (https://a.example/…) and http://b.example: gone"
        );
        assert_eq!(
            fit(r"couldn't write C:\Users\example\Music\a.mp3"),
            r"couldn't write ~\Music\a.mp3"
        );
        assert_eq!(fit("one\r\ntwo"), "one  two");
    }
}
