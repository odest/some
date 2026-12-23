use std::path::PathBuf;
use std::time::SystemTime;
use std::{fs, io};

/// Files kept to not fetch them again, such as pictures. The ones used longest ago go first.
pub struct FileCache {
    folder: PathBuf,
    /// How many bytes are kept
    limit: u64,
}

impl FileCache {
    pub fn new(folder: PathBuf, limit: u64) -> Self {
        Self { folder, limit }
    }

    fn path(&self, key: &str) -> PathBuf {
        // FNV-1a, whose results stay the same in every version of the app.
        let hash = key.bytes().fold(
            0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128,
            |hash, byte| {
                (hash ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
            },
        );
        self.folder.join(format!("{hash:032x}"))
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let path = self.path(key);
        let bytes = fs::read(&path).ok()?;
        // Its time says when it was last used. Failing to set it only makes it go sooner.
        if let Ok(file) = fs::File::options().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    /// Keeps `bytes`. A full disk only means they are fetched again.
    pub fn put(&self, key: &str, bytes: &[u8]) {
        let path = self.path(key);
        let write = || -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            // Under another name first, so that a half written file is never read.
            let writer = (std::process::id(), std::thread::current().id());
            let part = path.with_extension(format!("{writer:?}"));
            fs::write(&part, bytes)?;
            fs::rename(part, &path)
        };
        if let Err(error) = write() {
            log::warn!("couldn't keep {}: {error}", path.display());
        }
    }

    /// Deletes what was used longest ago until the rest is within the limit.
    pub fn trim(&self) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let about = entry.metadata().ok().filter(fs::Metadata::is_file)?;
                Some((about.modified().ok()?, about.len(), entry.path()))
            })
            .collect();
        files.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
        let mut kept = 0;
        for (_, size, path) in files {
            kept += size;
            if kept > self.limit {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn what_was_used_last_is_kept() {
        let folder = std::env::temp_dir().join(format!("some-cache-{}", std::process::id()));
        let cache = FileCache::new(folder.clone(), 10);
        assert_eq!(cache.get("a"), None);
        for (key, age) in [("a", 30), ("b", 20), ("c", 10)] {
            cache.put(key, b"12345");
            let file = fs::File::options()
                .write(true)
                .open(cache.path(key))
                .unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
        }
        assert_eq!(cache.get("a").as_deref(), Some(&b"12345"[..]));
        cache.trim();
        assert_eq!(
            (
                cache.get("a").is_some(),
                cache.get("b"),
                cache.get("c").is_some()
            ),
            (true, None, true)
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
