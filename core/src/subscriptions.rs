//! The channels someone subscribed to, as Google Takeout writes them down.

use std::collections::HashSet;
use std::io::{Read, Seek};

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::{Error, Result};

/// A channel the user follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
}

/// The largest list read. A thousand channels take about 100 KB.
const LARGEST: u64 = 16 * 1024 * 1024;

/// The channels in `file`: a `subscriptions.csv`, or the zip of a Google Takeout that has one.
/// The zip can be large, so only the list is read from it.
pub fn read_subscriptions(mut file: impl Read + Seek) -> Result<Vec<Subscription>> {
    let mut start = Vec::new();
    file.by_ref().take(2).read_to_end(&mut start)?;
    file.rewind()?;
    let channels = if start == b"PK" {
        zipped(file)?
    } else {
        let mut text = Vec::new();
        file.take(LARGEST).read_to_end(&mut text)?;
        listed(&String::from_utf8_lossy(&text))
    };
    if channels.is_empty() {
        return Err(Error::unreadable("no subscriptions in the file"));
    }
    Ok(channels)
}

/// The channels in the first list of the zip that has any. Its name differs by language.
fn zipped(file: impl Read + Seek) -> Result<Vec<Subscription>> {
    let unreadable = |error: zip::result::ZipError| Error::unreadable(error.to_string());
    let mut archive = ZipArchive::new(file).map_err(unreadable)?;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(unreadable)?;
        let is_list = |name: &str| name.to_lowercase().ends_with(".csv");
        if !entry.name().is_ok_and(|name| is_list(&name)) {
            continue;
        }
        let mut text = Vec::new();
        if let Err(error) = entry.take(LARGEST).read_to_end(&mut text) {
            log::warn!("couldn't unpack a list: {error}");
            continue;
        }
        let channels = listed(&String::from_utf8_lossy(&text));
        if !channels.is_empty() {
            return Ok(channels);
        }
    }
    Ok(Vec::new())
}

/// The channels of a list with an ID, an address, and a name in each line. The first line names the
/// columns, in the language of the account.
fn listed(text: &str) -> Vec<Subscription> {
    let mut known = HashSet::new();
    let channel = |line: &str| {
        let mut columns = line.splitn(3, ',');
        let (_, address, name) = (columns.next()?, columns.next()?, columns.next()?);
        let (_, id) = address.split_once("youtube.com/channel/")?;
        Some(Subscription {
            id: id.split(['/', '?', '"']).next()?.to_owned(),
            name: unquoted(name.trim()),
        })
    };
    text.lines()
        .filter_map(channel)
        .filter(|channel| !channel.id.is_empty() && known.insert(channel.id.clone()))
        .collect()
}

/// `field` without the quotes some programs put around those with a comma.
fn unquoted(field: &str) -> String {
    let inner = field
        .strip_prefix('"')
        .and_then(|field| field.strip_suffix('"'));
    inner.map_or_else(|| field.to_owned(), |inner| inner.replace("\"\"", "\""))
}

/// `channels` as Google Takeout writes `subscriptions.csv`, which Some, NewPipe, and LibreTube read.
/// Like Takeout's, the names aren't quoted.
pub fn write_subscriptions(channels: &[Subscription]) -> String {
    let mut list = "Channel Id,Channel Url,Channel Title\n".to_owned();
    for Subscription { id, name } in channels {
        let name = name.replace(['\r', '\n'], " ");
        list += &format!("{id},http://www.youtube.com/channel/{id},{name}\n");
    }
    list
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    const LIST: &str = "Kanal Kimliği,Kanal URL'si,Kanal Başlığı\r
UC1JTQBa5QxZCpXrFSkMxmPw,http://www.youtube.com/channel/UC1JTQBa5QxZCpXrFSkMxmPw,Raycevick\r
UCFl7yKfcRcFmIUbKeCA-SJQ,http://www.youtube.com/channel/UCFl7yKfcRcFmIUbKeCA-SJQ,\"One, two\"\r
UC1JTQBa5QxZCpXrFSkMxmPw,http://www.youtube.com/channel/UC1JTQBa5QxZCpXrFSkMxmPw,Raycevick\r
\r
";

    #[test]
    fn a_takeouts_list_is_read() {
        let channels = read_subscriptions(Cursor::new(LIST)).unwrap();
        let names: Vec<&str> = channels
            .iter()
            .map(|channel| channel.name.as_str())
            .collect();
        assert_eq!(names, ["Raycevick", "One, two"]);
        assert_eq!(channels[0].id, "UC1JTQBa5QxZCpXrFSkMxmPw");
        // And what is written is read the same way.
        let written = write_subscriptions(&channels);
        assert_eq!(read_subscriptions(Cursor::new(written)).unwrap(), channels);
    }

    #[test]
    fn the_list_is_found_in_a_takeouts_zip() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let packed = [
            ("Takeout/YouTube/geçmiş/izleme geçmişi.html", "<html>"),
            (
                "Takeout/YouTube/yorumlar/yorumlar.csv",
                "Yorum,Kanal\n1,2\n",
            ),
            ("Takeout/YouTube/abonelikler/abonelikler.csv", LIST),
        ];
        for (name, text) in packed {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        // From its start again.
        let zip = Cursor::new(zip.finish().unwrap().into_inner());
        assert_eq!(read_subscriptions(zip).unwrap().len(), 2);
    }

    #[test]
    fn other_files_are_refused() {
        for file in [&b"a,b,c\n1,2,3\n"[..], b"", b"PK not a zip"] {
            assert!(read_subscriptions(Cursor::new(file)).is_err());
        }
    }
}
