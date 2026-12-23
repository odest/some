use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::{fs, io, thread};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Keeps what the user has between runs, each thing in a file of its own. Writing happens on
/// another thread, in the order it was asked for. Copies share the folder and that thread.
#[derive(Clone, Default)]
pub struct Store(Option<Kept>);

#[derive(Clone)]
struct Kept {
    folder: PathBuf,
    writer: Sender<Job>,
}

enum Job {
    Write(PathBuf, Vec<u8>),
    /// Says when everything before it is written.
    Flush(Sender<()>),
}

impl Store {
    /// Keeps things in `folder`. The default store keeps nothing.
    pub fn new(folder: PathBuf) -> Self {
        let (writer, jobs) = channel();
        thread::spawn(move || {
            for job in jobs {
                match job {
                    Job::Write(path, bytes) => {
                        if let Err(error) = replace(&path, &bytes) {
                            log::error!("couldn't write {}: {error}", path.display());
                        }
                    }
                    Job::Flush(done) => {
                        let _ = done.send(());
                    }
                }
            }
        });
        Self(Some(Kept { folder, writer }))
    }

    /// What was kept as `name`, or the default if nothing was.
    pub fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let Some(kept) = &self.0 else {
            return T::default();
        };
        let path = kept.path(name);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return T::default(),
            Err(error) => {
                log::error!("couldn't read {}: {error}", path.display());
                return T::default();
            }
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            log::error!("couldn't understand {}: {error}", path.display());
            // The next write would replace it, and with it what a newer version may have kept.
            let _ = fs::rename(&path, path.with_extension("unreadable.json"));
            T::default()
        })
    }

    /// Keeps `value` as `name`.
    pub fn write<T: Serialize>(&self, name: &str, value: &T) {
        let Some(kept) = &self.0 else { return };
        match serde_json::to_vec(value) {
            Ok(bytes) => {
                let _ = kept.writer.send(Job::Write(kept.path(name), bytes));
            }
            Err(error) => log::error!("couldn't keep {name}: {error}"),
        }
    }

    /// Waits until everything is written, before the app closes.
    pub fn flush(&self) {
        let Some(kept) = &self.0 else { return };
        let (done, written) = channel();
        if kept.writer.send(Job::Flush(done)).is_ok() {
            let _ = written.recv();
        }
    }
}

impl Kept {
    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.json"))
    }
}

/// Writes a file whole or not at all, even if the power goes in the middle.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let part = path.with_extension("part");
    let mut file = fs::File::create(&part)?;
    io::Write::write_all(&mut file, bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(part, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let folder = std::env::temp_dir().join(format!("some-store-{}", std::process::id()));
        let store = Store::new(folder.clone());
        assert!(store.read::<Vec<String>>("searches").is_empty());
        store.write("searches", &["one"]);
        store.write("searches", &["one", "two"]);
        store.flush();
        let again = Store::new(folder.clone());
        assert_eq!(again.read::<Vec<String>>("searches"), ["one", "two"]);

        // What can't be read stays, for whoever wants to save it.
        fs::write(folder.join("searches.json"), "{").unwrap();
        assert!(again.read::<Vec<String>>("searches").is_empty());
        assert_eq!(
            fs::read_to_string(folder.join("searches.unreadable.json")).unwrap(),
            "{"
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_default_store_keeps_nothing() {
        let store = Store::default();
        store.write("searches", &["one"]);
        store.flush();
        assert!(store.read::<Vec<String>>("searches").is_empty());
    }
}
