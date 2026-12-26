//! What the user keeps: likes, videos for later, playlists of their own, the albums and playlists they
//! saved, the channels they follow, and where they left videos.
//!
//! It is one SQLite database, laid out the same in both apps, so that two devices can have the same.
//! Every entry says when it was last changed: of two that differ, the later one counts. Calls wait for
//! the disk.

mod merge;

use std::{
    borrow::Cow,
    fs, io,
    path::Path,
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, ErrorCode, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
pub use uuid::Uuid;

use crate::Subscription;
use crate::music::{Collection, Song};
use crate::youtube::{Playlist, Video};

pub(crate) use merge::Page;
pub use merge::Paired;

/// How many places videos were left at are kept. Those left longest ago go first.
const MOST_LEFT: usize = 200;
/// How long another process may have the database to itself
const PATIENCE: Duration = Duration::from_secs(5);

/// The layout of the database. A newer app may have changed it.
const LAYOUT: i64 = 1;
const TABLES: &str = "
    -- What is in the lists. What was taken out has no data.
    CREATE TABLE kept (
        list TEXT NOT NULL,
        id TEXT NOT NULL,
        -- In milliseconds since 1970. A list is in the order of the first.
        added INTEGER NOT NULL,
        changed INTEGER NOT NULL,
        data TEXT,
        -- Whether it is a file of this device, which means nothing to others
        here INTEGER NOT NULL,
        -- Counts the changes on this device, whoever made them
        number INTEGER NOT NULL,
        -- The device it came from as it is
        source TEXT,
        PRIMARY KEY (list, id)
    ) WITHOUT ROWID;
    CREATE INDEX kept_by_number ON kept (number);
    -- The devices that are to have the same
    CREATE TABLE paired (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        kind TEXT NOT NULL,
        since INTEGER NOT NULL,
        -- When everything was last the same, in milliseconds since 1970
        synced INTEGER,
        -- Which database it had then, and up to which number of that this one has everything
        library TEXT,
        seen INTEGER NOT NULL DEFAULT 0,
        -- Up to which number of this one it has everything
        acknowledged INTEGER NOT NULL DEFAULT 0
    ) WITHOUT ROWID;
    CREATE TABLE about (name TEXT PRIMARY KEY, value) WITHOUT ROWID;
    INSERT INTO about VALUES ('number', 0);
";

/// Which list something is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    LikedSongs,
    LikedVideos,
    WatchLater,
    /// Albums and playlists of songs
    SavedMusic,
    /// Playlists of videos
    SavedVideos,
    Subscriptions,
    /// The user's own playlists of songs
    SongPlaylists,
    /// The same of videos
    VideoPlaylists,
    /// What is in the user's own playlist with this ID
    Playlist(Uuid),
}

/// What the places videos were left at are kept as
const LEFT: &str = "left";

impl List {
    fn name(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Self::LikedSongs => "liked-songs",
            Self::LikedVideos => "liked-videos",
            Self::WatchLater => "watch-later",
            Self::SavedMusic => "saved-music",
            Self::SavedVideos => "saved-videos",
            Self::Subscriptions => "subscriptions",
            Self::SongPlaylists => "song-playlists",
            Self::VideoPlaylists => "video-playlists",
            Self::Playlist(id) => return Cow::Owned(id.to_string()),
        })
    }

    /// The user's own playlists of videos or of songs.
    pub fn playlists(videos: bool) -> Self {
        if videos {
            Self::VideoPlaylists
        } else {
            Self::SongPlaylists
        }
    }
}

/// Something that can be in a list.
pub trait Item: Clone + Serialize + DeserializeOwned {
    /// Tells it apart from the others in its list.
    fn id(&self) -> Cow<'_, str>;

    /// Whether it is a file on this device.
    fn is_here(&self) -> bool {
        false
    }

    /// Itself without what changes by the day.
    fn lasting(&self) -> Self {
        self.clone()
    }
}

impl Item for Song {
    fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.id)
    }

    fn is_here(&self) -> bool {
        self.file.is_some()
    }
}

impl Item for Video {
    fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.id)
    }

    fn is_here(&self) -> bool {
        self.file.is_some()
    }

    fn lasting(&self) -> Self {
        Self {
            avatar: None,
            views: None,
            published: None,
            remark: None,
            ..self.clone()
        }
    }
}

impl Item for Collection {
    fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.id)
    }
}

impl Item for Playlist {
    fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.id)
    }
}

impl Item for Subscription {
    fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.id)
    }
}

impl Item for Left {
    fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.key)
    }
}

/// A playlist of the user's own. What is in it is in [`List::Playlist`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnPlaylist {
    pub id: Uuid,
    pub name: String,
}

impl Item for OwnPlaylist {
    fn id(&self) -> Cow<'_, str> {
        Cow::Owned(self.id.to_string())
    }
}

/// Where a video was left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Left {
    /// `youtube:` and the ID of the video, or `local:` and the name and the size of the file
    pub key: String,
    pub seconds: f64,
}

/// How many times something was changed since the app was started, for [`Library::changed_after`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// What is in the lists, by this device
    pub here: u64,
    /// Anything, by another one
    pub there: u64,
    /// The places videos were left at, by this device
    pub left: u64,
}

#[derive(Default)]
struct Counted {
    changes: Changes,
    closed: bool,
}

struct Inner {
    db: Mutex<Connection>,
    counted: Mutex<Counted>,
    changed: Condvar,
    /// Is called after each change
    listener: OnceLock<Box<dyn Fn(Changes) + Send + Sync>>,
}

/// What the user keeps on this device. Copies are the same library.
#[derive(Clone)]
pub struct Library(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// In milliseconds since 1970.
fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

type Answer<T> = rusqlite::Result<T>;

/// Opens the database in `file`, and lays it out if it is new.
fn open(file: &Path) -> Answer<Connection> {
    let mut db = Connection::open(file)?;
    db.busy_timeout(PATIENCE)?;
    lay_out(&mut db)?;
    Ok(db)
}

fn lay_out(db: &mut Connection) -> Answer<()> {
    // Another process could be doing the same.
    let change = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let layout: i64 = change.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if layout == 0 {
        change.execute_batch(TABLES)?;
        set(&change, "id", &Uuid::new_v4().to_string())?;
        change.pragma_update(None, "user_version", LAYOUT)?;
    } else if layout > LAYOUT {
        log::error!("the library is from a newer version of the app");
        return Err(rusqlite::Error::InvalidQuery);
    }
    change.commit()
}

/// Whether what is in the file is no database, or a broken one.
fn is_unreadable(error: &rusqlite::Error) -> bool {
    let code = error.sqlite_error_code();
    matches!(
        code,
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

fn get<T: rusqlite::types::FromSql>(db: &Connection, name: &str) -> Answer<Option<T>> {
    let value = "SELECT value FROM about WHERE name = ?";
    db.query_row(value, [name], |row| row.get(0)).optional()
}

fn set(db: &Connection, name: &str, value: &dyn rusqlite::ToSql) -> Answer<()> {
    db.execute(
        "INSERT INTO about VALUES (?1, ?2) ON CONFLICT DO UPDATE SET value = ?2",
        params![name, value],
    )?;
    Ok(())
}

/// The number of the next change. None is given twice, also after its entry is gone.
fn next_number(db: &Connection) -> Answer<i64> {
    let next = "UPDATE about SET value = value + 1 WHERE name = 'number' RETURNING value";
    db.query_row(next, [], |row| row.get(0))
}

/// Whether what is taken out has to leave a mark, for other devices to know.
fn leaves_marks(db: &Connection) -> Answer<bool> {
    db.query_row("SELECT EXISTS (SELECT 1 FROM paired)", [], |row| row.get(0))
}

fn written(item: &impl Serialize) -> String {
    serde_json::to_string(item).expect("what is kept can be written")
}

/// When something is added to `list` now: after all that is in it, whatever the clock says.
fn after_all(db: &Connection, list: &str) -> Answer<i64> {
    let last = "SELECT max(added) FROM kept WHERE list = ?";
    let last: Option<i64> = db
        .prepare_cached(last)?
        .query_row([list], |row| row.get(0))?;
    Ok(now().max(last.unwrap_or(0) + 1))
}

/// Puts `items` in `list` after the others. One that is there already keeps its place. Says how many
/// are new.
fn put<T: Item>(db: &Connection, list: &str, items: &[T]) -> Answer<usize> {
    let mut added = after_all(db, list)?;
    let mut put = db.prepare_cached(
        "INSERT INTO kept (list, id, added, changed, data, here, number)
         VALUES (?1, ?2, ?3, ?3, ?4, ?5, ?6)
         ON CONFLICT DO UPDATE SET added = excluded.added,
             changed = max(excluded.changed, changed + 1),
             data = excluded.data, here = excluded.here, number = excluded.number, source = NULL
         WHERE data IS NULL",
    )?;
    let mut count = 0;
    for item in items {
        let data = written(&item.lasting());
        let number = next_number(db)?;
        let is_new = put.execute(params![
            list,
            item.id(),
            added,
            data,
            item.is_here(),
            number
        ])?;
        count += is_new;
        added += is_new as i64;
    }
    Ok(count)
}

/// Takes the entry `id` out of `list`, and says whether it was there.
fn take(db: &Connection, list: &str, id: &str) -> Answer<bool> {
    let gone = if leaves_marks(db)? {
        let mark = "UPDATE kept SET data = NULL, changed = max(?3, changed + 1), number = ?4,
             source = NULL WHERE list = ?1 AND id = ?2 AND data IS NOT NULL AND NOT here";
        db.prepare_cached(mark)?
            .execute(params![list, id, now(), next_number(db)?])?
            + db.prepare_cached("DELETE FROM kept WHERE list = ? AND id = ? AND here")?
                .execute([list, id])?
    } else {
        db.prepare_cached("DELETE FROM kept WHERE list = ? AND id = ?")?
            .execute([list, id])?
    };
    Ok(gone > 0)
}

/// Has the entry of `item` in `list`, if there is one, say what `item` does, and says whether it said
/// something else.
fn update<T: Item>(db: &Connection, list: &str, item: &T) -> Answer<bool> {
    let update = "UPDATE kept SET data = ?3, changed = max(?4, changed + 1), number = ?5,
         source = NULL WHERE list = ?1 AND id = ?2 AND data IS NOT NULL AND data IS NOT ?3";
    let data = written(&item.lasting());
    let changed = db.prepare_cached(update)?.execute(params![
        list,
        item.id(),
        data,
        now(),
        next_number(db)?
    ])?;
    Ok(changed > 0)
}

/// What is in `list`, in the order it was added.
fn items<T: Item>(db: &Connection, list: &str) -> Answer<Vec<T>> {
    let items = "SELECT data FROM kept WHERE list = ? AND data IS NOT NULL ORDER BY added, id";
    let mut items = db.prepare_cached(items)?;
    let mut rows = items.query([list])?;
    let mut read = Vec::new();
    while let Some(row) = rows.next()? {
        match serde_json::from_str(row.get_ref(0)?.as_str()?) {
            Ok(item) => read.push(item),
            Err(error) => log::error!("couldn't understand something in {list}: {error}"),
        }
    }
    Ok(read)
}

impl Library {
    /// The library in `file`. If that can't be used, the user still has one until the app is closed.
    pub fn open(file: &Path) -> Self {
        if let Some(folder) = file.parent()
            && let Err(error) = fs::create_dir_all(folder)
        {
            log::error!("couldn't make {}: {error}", folder.display());
        }
        let opened = open(file).or_else(|error| {
            if !is_unreadable(&error) {
                return Err(error);
            }
            log::error!("couldn't understand {}: {error}", file.display());
            // It stays, for whoever wants to save it.
            let kept = fs::rename(file, file.with_extension("unreadable.db"));
            kept.map_err(|error: io::Error| {
                rusqlite::Error::ToSqlConversionFailure(Box::new(error))
            })?;
            open(file)
        });
        match opened {
            Ok(db) => Self::of(db),
            Err(error) => {
                log::error!("couldn't open {}: {error}", file.display());
                Self::passing()
            }
        }
    }

    /// One that is gone with the app.
    pub fn passing() -> Self {
        let db = Connection::open_in_memory().and_then(|mut db| lay_out(&mut db).map(|()| db));
        Self::of(db.expect("a database in the memory needs nothing"))
    }

    fn of(db: Connection) -> Self {
        Self(Arc::new(Inner {
            db: Mutex::new(db),
            counted: Mutex::default(),
            changed: Condvar::new(),
            listener: OnceLock::new(),
        }))
    }

    /// Reads or changes the database, all of it or nothing. What fails is only logged, as nobody who
    /// calls could do anything about it.
    fn with<T: Default>(&self, work: impl FnOnce(&Transaction) -> Answer<T>) -> T {
        let mut db = lock(&self.0.db);
        let done = db.transaction().and_then(|change| {
            let answer = work(&change)?;
            change.commit()?;
            Ok(answer)
        });
        done.unwrap_or_else(|error| {
            log::error!("the library can't be used: {error}");
            T::default()
        })
    }

    /// Lets who waits know of a change that `count` counts.
    fn tell(&self, count: impl FnOnce(&mut Changes)) {
        let changes = {
            let mut counted = lock(&self.0.counted);
            count(&mut counted.changes);
            counted.changes
        };
        self.0.changed.notify_all();
        if let Some(listener) = self.0.listener.get() {
            listener(changes);
        }
    }

    /// Changes the lists, and tells of it if `work` says that something is different.
    fn change(&self, work: impl FnOnce(&Transaction) -> Answer<bool>) {
        if self.with(work) {
            self.tell(|changes| changes.here += 1);
        }
    }

    /// Has `listener` called after each change, on the thread that made it. There is only one.
    pub(crate) fn listen(&self, listener: impl Fn(Changes) + Send + Sync + 'static) {
        _ = self.0.listener.set(Box::new(listener));
    }

    pub fn changes(&self) -> Changes {
        lock(&self.0.counted).changes
    }

    /// Waits until something was changed since `seen`. `None` once this is [closed](Self::close).
    pub fn changed_after(&self, seen: Changes) -> Option<Changes> {
        let counted = lock(&self.0.counted);
        let same = |counted: &mut Counted| counted.changes == seen && !counted.closed;
        let counted = self.0.changed.wait_while(counted, same);
        let counted = counted.unwrap_or_else(PoisonError::into_inner);
        (!counted.closed).then_some(counted.changes)
    }

    /// Ends the waiting of [`Self::changed_after`].
    pub fn close(&self) {
        lock(&self.0.counted).closed = true;
        self.0.changed.notify_all();
    }

    // The lists

    /// What is in `list`, in the order it was added.
    pub fn items<T: Item>(&self, list: List) -> Vec<T> {
        self.with(|db| items(db, &list.name()))
    }

    /// Puts `items` in `list` after the others. One that is there already keeps its place.
    pub fn put<T: Item>(&self, list: List, items: &[T]) {
        self.change(|db| Ok(put(db, &list.name(), items)? > 0));
    }

    /// Takes the entries with these `ids` out of each of `lists`.
    pub fn take<I: AsRef<str>>(&self, lists: &[List], ids: &[I]) {
        self.change(|db| {
            let mut gone = false;
            for list in lists {
                for id in ids {
                    gone |= take(db, &list.name(), id.as_ref())?;
                }
            }
            Ok(gone)
        });
    }

    /// Takes everything out of `list`.
    pub fn clear(&self, list: List) {
        let ids: Vec<String> = self.with(|db| {
            let ids = "SELECT id FROM kept WHERE list = ? AND data IS NOT NULL";
            let mut ids = db.prepare_cached(ids)?;
            ids.query_map([list.name()], |row| row.get(0))?.collect()
        });
        self.take(&[list], &ids);
    }

    /// Has the entries of `items` in each of `lists`, as far as there are any, say what these do.
    pub fn update<T: Item>(&self, lists: &[List], items: &[T]) {
        self.change(|db| {
            let mut changed = false;
            for list in lists {
                for item in items {
                    changed |= update(db, &list.name(), item)?;
                }
            }
            Ok(changed)
        });
    }

    /// Makes `playlist`, which is to be of videos or of songs.
    pub fn make_playlist(&self, videos: bool, playlist: &OwnPlaylist) {
        self.put(List::playlists(videos), std::slice::from_ref(playlist));
    }

    /// Calls the playlist with its ID what `playlist` is called.
    pub fn rename_playlist(&self, videos: bool, playlist: &OwnPlaylist) {
        self.update(&[List::playlists(videos)], std::slice::from_ref(playlist));
    }

    pub fn delete_playlist(&self, videos: bool, id: Uuid) {
        self.change(|db| {
            let gone = take(db, &List::playlists(videos).name(), &id.to_string())?;
            if !leaves_marks(db)? {
                db.execute(
                    "DELETE FROM kept WHERE list = ?",
                    [List::Playlist(id).name()],
                )?;
            }
            Ok(gone)
        });
    }

    // Where videos were left

    /// Where the video `key` was left, in seconds, unless it is to start over.
    pub fn left(&self, key: &str) -> Option<f64> {
        let left = self.with(|db| {
            let left = "SELECT data FROM kept WHERE list = ? AND id = ? AND data IS NOT NULL";
            let mut left = db.prepare_cached(left)?;
            left.query_row([LEFT, key], |row| row.get::<_, String>(0))
                .optional()
        });
        Some(serde_json::from_str::<Left>(&left?).ok()?.seconds)
    }

    /// The places of all videos that are to go on.
    pub fn all_left(&self) -> Vec<Left> {
        self.with(|db| items(db, LEFT))
    }

    /// Keeps where the video `key` was left, or forgets it, for it to start over.
    pub fn leave(&self, key: &str, seconds: Option<f64>) {
        let changed = self.with(|db| {
            let Some(seconds) = seconds else {
                return take(db, LEFT, key);
            };
            let left = Left {
                key: key.to_owned(),
                seconds,
            };
            let leave = "INSERT INTO kept (list, id, added, changed, data, here, number)
                 VALUES (?1, ?2, ?3, ?3, ?4, FALSE, ?5)
                 ON CONFLICT DO UPDATE SET added = excluded.added,
                     changed = max(excluded.changed, changed + 1),
                     data = excluded.data, number = excluded.number, source = NULL";
            let number = next_number(db)?;
            db.prepare_cached(leave)?.execute(params![
                LEFT,
                key,
                after_all(db, LEFT)?,
                written(&left),
                number
            ])?;
            forget_oldest(db)?;
            Ok(true)
        });
        if changed {
            self.tell(|changes| changes.left += 1);
        }
    }
}

/// Forgets the places of the videos that were left longest ago. Other devices do the same by
/// themselves.
fn forget_oldest(db: &Connection) -> Answer<()> {
    let forget = "DELETE FROM kept WHERE list = ?1 AND id IN (
         SELECT id FROM kept WHERE list = ?1 AND data IS NOT NULL
         ORDER BY added DESC, id LIMIT -1 OFFSET ?2)";
    db.prepare_cached(forget)?
        .execute(params![LEFT, MOST_LEFT as i64])?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::File;

    pub fn song(id: &str) -> Song {
        Song {
            id: id.into(),
            title: format!("Song {id}"),
            artists: Vec::new(),
            album: None,
            cover: None,
            seconds: Some(200),
            file: None,
        }
    }

    pub fn songs(ids: &[&str]) -> Vec<Song> {
        ids.iter().map(|id| song(id)).collect()
    }

    pub fn ids(library: &Library, list: List) -> Vec<String> {
        let songs: Vec<Song> = library.items(list);
        songs.into_iter().map(|song| song.id).collect()
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("some-library-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(folder))
        }

        fn file(&self) -> PathBuf {
            self.0.join("library.db")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_list_is_the_same_the_next_time() {
        let folder = Folder::new("again");
        let list = OwnPlaylist {
            id: Uuid::new_v4(),
            name: "List".into(),
        };
        {
            let library = Library::open(&folder.file());
            library.put(List::LikedSongs, &songs(&["c", "a"]));
            library.put(List::LikedSongs, &songs(&["a", "b", "b"]));
            library.make_playlist(false, &list);
        }
        let library = Library::open(&folder.file());
        assert_eq!(ids(&library, List::LikedSongs), ["c", "a", "b"]);
        assert_eq!(library.items::<OwnPlaylist>(List::SongPlaylists), [list]);
        assert!(
            library
                .items::<OwnPlaylist>(List::VideoPlaylists)
                .is_empty()
        );
    }

    #[test]
    fn what_is_put_back_comes_last() {
        let library = Library::passing();
        library.put(List::LikedSongs, &songs(&["a", "b", "c"]));
        library.take(&[List::LikedSongs, List::WatchLater], &["a", "d"]);
        assert_eq!(ids(&library, List::LikedSongs), ["b", "c"]);
        library.put(List::LikedSongs, &songs(&["a"]));
        assert_eq!(ids(&library, List::LikedSongs), ["b", "c", "a"]);
        library.clear(List::LikedSongs);
        assert!(ids(&library, List::LikedSongs).is_empty());
        // Nobody else is to know, so nothing stays behind.
        let count: i64 =
            library.with(|db| db.query_row("SELECT count(*) FROM kept", [], |row| row.get(0)));
        assert_eq!(count, 0);
    }

    #[test]
    fn only_real_changes_are_told_of() {
        let library = Library::passing();
        let here = || library.changes().here;
        library.put(List::LikedSongs, &songs(&["a"]));
        assert_eq!(here(), 1);
        library.put(List::LikedSongs, &songs(&["a"]));
        library.take(&[List::LikedSongs], &["b"]);
        library.update(&[List::LikedSongs], &songs(&["a", "b"]));
        assert_eq!(here(), 1);
        let newer = Song {
            title: "Other".into(),
            ..song("a")
        };
        library.update(
            &[List::LikedSongs, List::SavedMusic],
            std::slice::from_ref(&newer),
        );
        assert_eq!(here(), 2);
        assert_eq!(library.items::<Song>(List::LikedSongs), [newer]);

        let waiting = library.clone();
        let seen = library.changes();
        let waits = std::thread::spawn(move || waiting.changed_after(seen));
        library.leave("youtube:a", Some(20.));
        let changes = waits.join().unwrap().unwrap();
        assert_eq!((changes.here, changes.left), (2, 1));
        library.close();
        assert_eq!(library.changed_after(changes), None);
    }

    #[test]
    fn a_playlist_goes_with_what_is_in_it() {
        let library = Library::passing();
        let list = OwnPlaylist {
            id: Uuid::new_v4(),
            name: "List".into(),
        };
        library.make_playlist(false, &list);
        library.put(List::Playlist(list.id), &songs(&["a", "b"]));
        let renamed = OwnPlaylist {
            name: "Other".into(),
            ..list
        };
        library.rename_playlist(false, &renamed);
        assert_eq!(
            library.items::<OwnPlaylist>(List::SongPlaylists),
            std::slice::from_ref(&renamed)
        );
        library.delete_playlist(false, renamed.id);
        assert!(library.items::<OwnPlaylist>(List::SongPlaylists).is_empty());
        assert!(ids(&library, List::Playlist(renamed.id)).is_empty());
    }

    #[test]
    fn a_video_goes_on_where_it_was_left() {
        let library = Library::passing();
        library.leave("youtube:a", Some(20.5));
        library.leave("youtube:a", Some(30.5));
        assert_eq!(library.left("youtube:a"), Some(30.5));
        library.leave("youtube:a", None);
        assert_eq!(library.left("youtube:a"), None);
        for index in 0..MOST_LEFT + 3 {
            library.leave(&format!("youtube:{index}"), Some(index as f64));
        }
        library.leave("youtube:last", Some(9.));
        let count: i64 =
            library.with(|db| db.query_row("SELECT count(*) FROM kept", [], |row| row.get(0)));
        assert_eq!(count, MOST_LEFT as i64);
        assert_eq!(library.left("youtube:0"), None);
        assert_eq!(library.left("youtube:last"), Some(9.));
    }

    #[test]
    fn what_changes_by_the_day_isnt_kept() {
        let library = Library::passing();
        let video = Video {
            id: "a".into(),
            views: Some(3),
            avatar: Some("picture".into()),
            seconds: Some(9),
            file: Some(File {
                path: "a.mp4".into(),
                size: 1,
                added: 1,
            }),
            ..Video::default()
        };
        library.put(List::WatchLater, std::slice::from_ref(&video));
        let kept = Video {
            views: None,
            avatar: None,
            ..video
        };
        assert_eq!(library.items::<Video>(List::WatchLater), [kept]);
    }

    #[test]
    fn a_broken_library_is_put_aside() {
        let folder = Folder::new("broken");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(
            folder.file(),
            "not a database, but long enough for one".repeat(40),
        )
        .unwrap();
        let library = Library::open(&folder.file());
        library.put(List::LikedSongs, &songs(&["a"]));
        drop(library);
        assert!(folder.0.join("library.unreadable.db").exists());
        let library = Library::open(&folder.file());
        assert_eq!(ids(&library, List::LikedSongs), ["a"]);

        // One of a newer version isn't touched.
        library.with(|db| db.pragma_update(None, "user_version", LAYOUT + 1));
        drop(library);
        let library = Library::open(&folder.file());
        assert!(ids(&library, List::LikedSongs).is_empty());
        library.put(List::LikedSongs, &songs(&["b"]));
        let db = Connection::open(folder.file()).unwrap();
        let count: i64 = db
            .query_row("SELECT count(*) FROM kept", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}
