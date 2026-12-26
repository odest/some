//! What lets two devices have the same library: what changed here since another one last asked, and
//! what comes of its changes.
//!
//! Each device numbers the changes it knows of, its own and those of others, and asks for those after
//! the last number it has. That it asks says that it has everything before, so what was taken out has to
//! be remembered no longer than until every paired device has asked.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Answer, LEFT, Library, List, forget_oldest, get, next_number, now, set};
use crate::nearby::Kind;

/// How many entries go at once. A thousand songs are about half a megabyte.
const PAGE: usize = 1000;

/// An entry as devices tell each other of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    list: String,
    id: String,
    added: i64,
    changed: i64,
    /// `None` if it was taken out
    data: Option<String>,
}

/// Some of what changed in a library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub library: String,
    /// Up to which number this is everything
    pub upto: i64,
    pub rows: Vec<Row>,
    /// Whether there is more after that
    pub more: bool,
}

/// A device that is to have the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paired {
    /// What [`crate::nearby`] knows it by
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// When everything was last the same, in milliseconds since 1970
    pub synced: Option<i64>,
}

/// What came of another device's changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merged {
    /// Whether something is different here now
    pub changed: bool,
    /// Whether the other device has something older than this one, which it is to be told
    pub behind: bool,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Computer => "computer",
            Self::Other => "other",
        }
    }

    fn named(name: &str) -> Self {
        match name {
            "phone" => Self::Phone,
            "computer" => Self::Computer,
            _ => Self::Other,
        }
    }
}

impl Row {
    /// Whether it can be what a device says it is. A file of another device isn't one here.
    fn is_sound(&self) -> bool {
        const LONGEST: usize = 1024;
        let is_short = !self.id.is_empty() && self.id.len().max(self.list.len()) <= LONGEST;
        is_short
            && self.data.as_ref().is_none_or(|data| {
                let data = serde_json::from_str::<serde_json::Value>(data);
                data.is_ok_and(|data| data.is_object() && data.get("file").is_none())
            })
    }
}

/// Forgets what was taken out and every paired device knows of, and what is left of playlists with
/// them.
fn forget_known(db: &Connection) -> Answer<()> {
    let known: Option<i64> =
        db.query_row("SELECT min(acknowledged) FROM paired", [], |row| row.get(0))?;
    let known = known.unwrap_or(i64::MAX);
    db.execute(
        "DELETE FROM kept WHERE list IN (
             SELECT id FROM kept WHERE list IN (?1, ?2) AND data IS NULL AND number <= ?3)",
        params![
            List::SongPlaylists.name(),
            List::VideoPlaylists.name(),
            known
        ],
    )?;
    db.execute(
        "DELETE FROM kept WHERE data IS NULL AND number <= ?",
        [known],
    )?;
    Ok(())
}

impl Library {
    /// Says which device this is, by what others know it by. If the library comes from another one, as
    /// from a backup, the devices that one was paired with don't know this one.
    pub(crate) fn belong_to(&self, device: Option<&str>) {
        self.with(|db| {
            let before: Option<String> = get(db, "device")?;
            if before.as_deref() == device {
                return Ok(());
            }
            if before.is_some() {
                db.execute("DELETE FROM paired", [])?;
                db.execute("DELETE FROM about WHERE name IN ('device', 'syncs')", [])?;
                set(db, "id", &Uuid::new_v4().to_string())?;
                forget_known(db)?;
            }
            match device {
                Some(device) => set(db, "device", &device),
                None => Ok(()),
            }
        });
    }

    /// Whether it is to be the same on the paired devices.
    pub(crate) fn syncs(&self) -> bool {
        self.with(|db| Ok(get(db, "syncs")?.unwrap_or(false)))
    }

    pub(crate) fn set_syncs(&self, syncs: bool) {
        self.with(|db| set(db, "syncs", &syncs));
    }

    /// Those that were paired, the first one first.
    pub(crate) fn paired(&self) -> Vec<Paired> {
        self.with(|db| {
            let paired = "SELECT id, name, kind, synced FROM paired ORDER BY since, id";
            let mut paired = db.prepare_cached(paired)?;
            let paired = paired.query_map([], |row| {
                Ok(Paired {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: Kind::named(row.get_ref(2)?.as_str()?),
                    synced: row.get(3)?,
                })
            })?;
            paired.collect()
        })
    }

    /// Has the device `id` have the same from now on. One that is paired already begins anew.
    pub(crate) fn pair(&self, id: &str, name: &str, kind: Kind) {
        self.with(|db| {
            db.execute(
                "INSERT OR REPLACE INTO paired (id, name, kind, since) VALUES (?, ?, ?, ?)",
                params![id, name, kind.name(), now()],
            )
        });
    }

    pub(crate) fn unpair(&self, id: &str) {
        self.with(|db| {
            db.execute("DELETE FROM paired WHERE id = ?", [id])?;
            forget_known(db)
        });
    }

    /// Notes what the device `id` is called by now.
    pub(crate) fn call(&self, id: &str, name: &str) {
        self.with(|db| db.execute("UPDATE paired SET name = ? WHERE id = ?", [name, id]));
    }

    /// Notes that the device `id` has the same now, and says when that is.
    pub(crate) fn synced(&self, id: &str) -> i64 {
        let now = now();
        self.with(|db| {
            let synced = "UPDATE paired SET synced = ? WHERE id = ?";
            db.execute(synced, params![now, id])
        });
        now
    }

    /// Which library the device `id` had the last time, and up to which number of that everything is
    /// here.
    pub(crate) fn seen(&self, id: &str) -> (Option<String>, i64) {
        self.with(|db| {
            let seen = "SELECT library, seen FROM paired WHERE id = ?";
            let seen = db.query_row(seen, [id], |row| Ok((row.get(0)?, row.get(1)?)));
            Ok(seen.optional()?.unwrap_or_default())
        })
    }

    /// What the device `id` doesn't know, which has everything up to the number `after` of `library`.
    /// If that is another one than this, it knows nothing.
    pub(crate) fn changes_for(&self, id: &str, library: Option<&str>, after: i64) -> Option<Page> {
        self.with(|db| {
            let own: String = get(db, "id")?.unwrap_or_default();
            let upto: i64 = get(db, "number")?.unwrap_or_default();
            let is_known = library == Some(&own) && (0..=upto).contains(&after);
            let after = if is_known { after } else { 0 };
            let acknowledged = "UPDATE paired SET acknowledged = ? WHERE id = ?";
            db.execute(acknowledged, params![after, id])?;
            forget_known(db)?;

            // What came from there is only sent back if all of it is asked for, as after a loss.
            let mut rows = db.prepare_cached(
                "SELECT list, id, added, changed, data, number FROM kept
                 WHERE number > ?1 AND NOT here AND (?1 = 0 OR source IS NOT ?2)
                 ORDER BY number LIMIT ?3",
            )?;
            let rows = rows.query_map(params![after, id, PAGE as i64 + 1], |row| {
                let entry = Row {
                    list: row.get(0)?,
                    id: row.get(1)?,
                    added: row.get(2)?,
                    changed: row.get(3)?,
                    data: row.get(4)?,
                };
                Ok((entry, row.get::<_, i64>(5)?))
            })?;
            let mut rows = rows.collect::<Answer<Vec<_>>>()?;
            let more = rows.len() > PAGE;
            rows.truncate(PAGE);
            let last = rows.last().map(|(_, number)| *number);
            Ok(Some(Page {
                library: own,
                upto: last.filter(|_| more).unwrap_or(upto),
                rows: rows.into_iter().map(|(row, _)| row).collect(),
                more,
            }))
        })
    }

    /// Takes over what the device `id` has that is newer than what is here.
    pub(crate) fn merge(&self, id: &str, page: &Page) -> Merged {
        let merged = self.with(|db| {
            let mut merged = Merged::default();
            let ours = "SELECT changed, data, here FROM kept WHERE list = ? AND id = ?";
            let mut ours = db.prepare_cached(ours)?;
            let mut take_over = db.prepare_cached(
                "INSERT INTO kept (list, id, added, changed, data, here, number, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, FALSE, ?6, ?7)
                 ON CONFLICT DO UPDATE SET added = excluded.added, changed = excluded.changed,
                     data = excluded.data, number = excluded.number, source = excluded.source",
            )?;
            let mut tell = db.prepare_cached(
                "UPDATE kept SET number = ?3, source = NULL WHERE list = ?1 AND id = ?2",
            )?;
            for row in page.rows.iter().filter(|row| row.is_sound()) {
                let ours = ours.query_row([&row.list, &row.id], |row| {
                    let version: (i64, Option<String>) = (row.get(0)?, row.get(1)?);
                    Ok((version, row.get::<_, bool>(2)?))
                });
                let theirs = (row.changed, row.data.clone());
                match ours.optional()? {
                    Some((_, true)) => {}
                    Some((ours, _)) if ours == theirs => {}
                    // Both devices come to the same, also if it was changed at the same moment.
                    Some((ours, _)) if ours > theirs => {
                        tell.execute(params![row.list, row.id, next_number(db)?])?;
                        merged.behind = true;
                    }
                    ours => {
                        take_over.execute(params![
                            row.list,
                            row.id,
                            row.added,
                            row.changed,
                            row.data,
                            next_number(db)?,
                            id
                        ])?;
                        let was_there = ours.is_some_and(|((_, data), _)| data.is_some());
                        merged.changed |= was_there || row.data.is_some();
                    }
                }
            }
            if page.rows.iter().any(|row| row.list == LEFT) {
                forget_oldest(db)?;
            }
            let seen = "UPDATE paired SET library = ?, seen = ? WHERE id = ?";
            db.execute(seen, params![page.library, page.upto, id])?;
            Ok(merged)
        });
        if merged.changed {
            self.tell(|changes| changes.there += 1);
        }
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::super::{OwnPlaylist, tests::*};
    use super::*;
    use crate::{File, music::Song};

    /// A library that is paired with those called `others`.
    fn paired(others: &[&str]) -> Library {
        let library = Library::passing();
        for other in others {
            library.pair(other, other, Kind::Phone);
        }
        library
    }

    /// Has the first of `devices` ask the second for everything it doesn't have, and says how much
    /// that was.
    fn pull(devices: [(&Library, &str); 2]) -> usize {
        let [(to, to_name), (from, from_name)] = devices;
        let mut count = 0;
        loop {
            let (library, seen) = to.seen(from_name);
            let page = from.changes_for(to_name, library.as_deref(), seen);
            let page = page.unwrap();
            count += page.rows.len();
            to.merge(from_name, &page);
            if !page.more {
                return count;
            }
        }
    }

    fn sync(one: (&Library, &str), other: (&Library, &str)) -> usize {
        pull([one, other]) + pull([other, one])
    }

    fn marks(library: &Library) -> i64 {
        let marks = "SELECT count(*) FROM kept WHERE data IS NULL";
        library.with(|db| db.query_row(marks, [], |row| row.get(0)))
    }

    /// Lets the clock go on, as the last change counts.
    fn later() {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    #[test]
    fn both_have_everything_and_changes_go_both_ways() {
        let (a, b) = (paired(&["b"]), paired(&["a"]));
        let (one, other) = ((&a, "a"), (&b, "b"));
        a.put(List::LikedSongs, &songs(&["1", "2"]));
        later();
        b.put(List::LikedSongs, &songs(&["3", "2"]));
        sync(one, other);
        let all = ids(&a, List::LikedSongs);
        assert_eq!(all, ids(&b, List::LikedSongs));
        assert_eq!(all, ["1", "3", "2"], "the one added later counts");

        b.take(&[List::LikedSongs], &["1"]);
        a.put(List::LikedSongs, &songs(&["4"]));
        assert_eq!(sync(one, other), 2);
        assert_eq!(ids(&a, List::LikedSongs), ["3", "2", "4"]);
        assert_eq!(ids(&b, List::LikedSongs), ["3", "2", "4"]);
        assert_eq!(sync(one, other), 0);
        // Once the other one has asked again, nothing has to be remembered.
        assert_eq!((marks(&a), marks(&b)), (0, 0));
        assert_eq!(sync(one, other), 0);
    }

    #[test]
    fn the_last_change_counts() {
        let (a, b) = (paired(&["b"]), paired(&["a"]));
        let (one, other) = ((&a, "a"), (&b, "b"));
        a.put(List::LikedSongs, &songs(&["1"]));
        sync(one, other);
        a.take(&[List::LikedSongs], &["1"]);
        later();
        b.take(&[List::LikedSongs], &["1"]);
        later();
        b.put(List::LikedSongs, &songs(&["1"]));
        sync(one, other);
        assert_eq!(ids(&a, List::LikedSongs), ["1"]);
        assert_eq!(ids(&b, List::LikedSongs), ["1"]);

        // A change after one from a clock that is ahead still counts.
        a.with(|db| {
            db.execute(
                "UPDATE kept SET changed = changed + 1000000, number = 90, source = NULL",
                [],
            )
        });
        a.with(|db| set(db, "number", &90));
        sync(one, other);
        b.take(&[List::LikedSongs], &["1"]);
        sync(one, other);
        assert!(ids(&a, List::LikedSongs).is_empty());
    }

    #[test]
    fn a_playlist_goes_on_the_other_device_too() {
        let (a, b) = (paired(&["b"]), paired(&["a"]));
        let (one, other) = ((&a, "a"), (&b, "b"));
        let list = OwnPlaylist {
            id: Uuid::new_v4(),
            name: "List".into(),
        };
        a.make_playlist(false, &list);
        a.put(List::Playlist(list.id), &songs(&["1", "2"]));
        sync(one, other);
        let renamed = OwnPlaylist {
            name: "Other".into(),
            ..list
        };
        b.rename_playlist(false, &renamed);
        sync(one, other);
        assert_eq!(
            a.items::<OwnPlaylist>(List::SongPlaylists),
            std::slice::from_ref(&renamed)
        );
        assert_eq!(ids(&b, List::Playlist(renamed.id)), ["1", "2"]);

        b.delete_playlist(false, renamed.id);
        for _ in 0..3 {
            sync(one, other);
        }
        for library in [&a, &b] {
            let left: i64 =
                library.with(|db| db.query_row("SELECT count(*) FROM kept", [], |row| row.get(0)));
            assert_eq!(left, 0);
        }
    }

    #[test]
    fn files_stay_where_they_are() {
        let (a, b) = (paired(&["b"]), paired(&["a"]));
        let mut file = song("C:\\song.mp3");
        file.file = Some(File {
            path: "C:\\song.mp3".into(),
            size: 1,
            added: 1,
        });
        a.put(List::LikedSongs, &[file.clone(), song("1")]);
        sync((&a, "a"), (&b, "b"));
        assert_eq!(ids(&a, List::LikedSongs).len(), 2);
        assert_eq!(ids(&b, List::LikedSongs), ["1"]);
        a.take(&[List::LikedSongs], &[&file.id]);
        assert_eq!(marks(&a), 0);

        // Nor does another device get to name one here.
        let mut page = a.changes_for("b", None, 0).unwrap();
        page.rows[0].id = "2".into();
        page.rows[0].data = Some(serde_json::to_string(&file).unwrap());
        assert_eq!(b.merge("a", &page), Merged::default());
        assert_eq!(ids(&b, List::LikedSongs), ["1"]);
    }

    #[test]
    fn three_devices_come_to_the_same() {
        let (a, b, c) = (
            paired(&["b", "c"]),
            paired(&["a", "c"]),
            paired(&["a", "b"]),
        );
        let (a, b, c) = ((&a, "a"), (&b, "b"), (&c, "c"));
        a.0.put(List::LikedSongs, &songs(&["1", "2"]));
        sync(a, b);
        sync(b, c);
        assert_eq!(ids(c.0, List::LikedSongs), ["1", "2"]);
        // One that isn't there doesn't bring back what is gone, however late it comes.
        b.0.take(&[List::LikedSongs], &["1"]);
        for _ in 0..3 {
            sync(a, b);
        }
        assert_eq!(marks(a.0), 1, "the third one doesn't know");
        for _ in 0..3 {
            sync(a, c);
            sync(b, c);
            sync(a, b);
        }
        for (library, _) in [a, b, c] {
            assert_eq!(ids(library, List::LikedSongs), ["2"]);
            assert_eq!(marks(library), 0);
        }
    }

    #[test]
    fn a_large_library_goes_in_parts() {
        let (a, b) = (paired(&["b"]), paired(&["a"]));
        let many: Vec<Song> = (0..2 * PAGE + 1)
            .map(|index| song(&index.to_string()))
            .collect();
        a.put(List::LikedSongs, &many);
        let page = a.changes_for("b", None, 0).unwrap();
        assert!(page.more);
        assert_eq!(page.rows.len(), PAGE);
        assert_eq!(pull([(&b, "b"), (&a, "a")]), many.len());
        assert_eq!(b.items::<Song>(List::LikedSongs), many);
    }

    #[test]
    fn a_library_of_another_device_begins_anew() {
        let (a, b) = (paired(&["b"]), paired(&["a"]));
        a.belong_to(Some("a"));
        a.set_syncs(true);
        a.put(List::LikedSongs, &songs(&["1"]));
        sync((&a, "a"), (&b, "b"));
        let (known, _) = b.seen("a");
        a.belong_to(Some("a"));
        assert_eq!(a.paired().len(), 1);
        a.belong_to(Some("other"));
        assert!(a.paired().is_empty() && !a.syncs());
        assert_eq!(ids(&a, List::LikedSongs), ["1"]);
        assert_ne!(Some(a.changes_for("b", None, 0).unwrap().library), known);
    }
}
