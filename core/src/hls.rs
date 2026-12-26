//! YouTube's HLS lists. Its main list names every quality and sound track of a video. mpv would look
//! into each of them before the first frame, so it gets a list with one of each instead.

/// Saved videos have at most this many lines unless more are asked for. YouTube has no more in H.264,
/// which plays everywhere.
const SAVED: u32 = 1080;

/// A quality of a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quality {
    pub width: u32,
    pub height: u32,
    /// Frames per second
    pub rate: u32,
    /// At most this many bits per second, with sound
    pub bits: u64,
    codecs: String,
    /// Whether it is made for screens that are brighter than usual
    hdr: bool,
    /// Which group of sound tracks goes with it
    sounds: String,
    line: String,
    url: String,
}

impl Quality {
    /// What the quality is called by: the shorter side of the 16:9 picture it fits in, whether that
    /// lies or stands. So a wide 1920x960 is 1080, as on YouTube, and a vertical 1080x1920 is too.
    pub fn lines(&self) -> u32 {
        let shorter = self.width.min(self.height);
        let longer = self.width.max(self.height);
        shorter.max((longer * 9 + 7) / 16)
    }

    /// Its name, such as "1080p60". The rate is only worth naming above the usual 30.
    pub fn name(&self) -> String {
        let rate = if self.rate > 30 {
            self.rate.to_string()
        } else {
            String::new()
        };
        format!("{}p{rate}", self.lines())
    }

    /// Whether its pictures and its sound come together, as in some live streams.
    pub(crate) fn has_sound(&self) -> bool {
        self.sounds.is_empty() && self.codecs.contains("mp4a")
    }

    /// Whether it is in H.264, which every graphics card decodes.
    pub fn is_h264(&self) -> bool {
        self.codecs.starts_with("avc1")
    }
}

/// A sound track, of which a dubbed video has one per language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    /// Its language, such as "en-US", or `None` when the video has a single track.
    pub language: Option<String>,
    /// The language's name in that language, such as "Deutsch"
    pub name: String,
    /// Whether it is the video's own sound rather than a dub.
    pub original: bool,
    group: String,
    url: String,
}

/// Subtitles in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subtitles {
    pub language: String,
    /// The language's name in that language
    pub name: String,
    pub url: String,
}

/// Everything a main list offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tracks {
    /// The best first, one for each name
    pub qualities: Vec<Quality>,
    /// The original first
    pub sounds: Vec<Sound>,
    pub subtitles: Vec<Subtitles>,
    /// Every sound track of every group, to find the one that goes with a quality.
    all_sounds: Vec<Sound>,
    /// What can be saved, the best first, one for each number of lines
    pub to_save: Vec<Quality>,
    /// Which of them is
    pub(crate) saved: Option<Quality>,
}

/// A part of a stream, which is a file of its own.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    /// When it starts, in seconds from the start of the stream
    pub start: f64,
    pub seconds: f64,
    pub url: String,
}

/// The parts the list of a quality or a sound track names.
pub(crate) fn parts(list: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let (mut start, mut seconds) = (0., 0.);
    for line in list.lines() {
        if line.starts_with("#EXT-X-MAP:") {
            // What the parts after it can't be read without is a part, too, but takes no time.
            parts.extend(attribute(line, "URI").map(|url| Part {
                start,
                seconds: 0.,
                url: url.to_owned(),
            }));
        } else if let Some(info) = line.strip_prefix("#EXTINF:") {
            let length = info.split(',').next().unwrap_or_default();
            seconds = length.trim().parse().unwrap_or(0.);
        } else if !line.starts_with('#') && !line.is_empty() {
            let url = line.to_owned();
            parts.push(Part {
                start,
                seconds,
                url,
            });
            start += seconds;
        }
    }
    parts
}

/// The value of `name` among the attributes of a line. Values may be in quotes, with commas inside.
fn attribute<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = line.split_once(':')?.1;
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => {
                let (value, next) = quoted.split_once('"')?;
                (value, next.strip_prefix(',').unwrap_or(next))
            }
            None => after.split_once(',').unwrap_or((after, "")),
        };
        if key == name {
            return Some(value);
        }
        rest = next;
    }
    None
}

impl Tracks {
    /// Reads YouTube's main list.
    pub fn read(list: &str) -> Self {
        let mut tracks = Self::default();
        let mut lines = list.lines();
        while let Some(line) = lines.next() {
            if line.starts_with("#EXT-X-MEDIA:") {
                tracks.read_media(line);
            } else if line.starts_with("#EXT-X-STREAM-INF:") {
                let url = lines
                    .by_ref()
                    .find(|line| !line.starts_with('#') && !line.is_empty());
                tracks
                    .qualities
                    .extend(url.and_then(|url| quality(line, url)));
            }
        }

        // Of the ones with the same name, the sharpest: YouTube serves some in two codecs and with
        // two sounds. H.264 wins a tie, being easier on the machine.
        tracks.qualities.sort_by_key(|quality| {
            std::cmp::Reverse((
                quality.lines(),
                quality.rate,
                quality.bits,
                quality.is_h264(),
            ))
        });
        tracks.to_save = tracks.qualities.clone();
        tracks.to_save.retain(|quality| !quality.has_sound());
        // What plays in most places wins here. The ones that are left are in order already.
        tracks.to_save.sort_by_key(|quality| {
            std::cmp::Reverse((quality.lines(), quality.is_h264(), !quality.hdr))
        });
        tracks.to_save.dedup_by_key(|quality| quality.lines());
        tracks.save_at_most(SAVED);
        tracks.qualities.dedup_by_key(|quality| quality.name());

        let best = tracks
            .all_sounds
            .iter()
            .map(|sound| sound.group.clone())
            .max()
            .unwrap_or_default();
        tracks.sounds = tracks
            .all_sounds
            .iter()
            .filter(|sound| sound.group == best)
            .cloned()
            .collect();
        tracks.sounds.sort_by_key(|sound| !sound.original);
        tracks
    }

    fn read_media(&mut self, line: &str) {
        let read = |name| attribute(line, name).map(str::to_owned);
        let (Some(url), Some(name)) = (read("URI"), read("NAME")) else {
            return;
        };
        match attribute(line, "TYPE") {
            Some("AUDIO") => {
                // "Deutsch - dubbed", "American English - original"
                let (name, kind) = name
                    .rsplit_once(" - ")
                    .map_or((name.as_str(), ""), |(name, kind)| (name, kind));
                self.all_sounds.push(Sound {
                    language: read("LANGUAGE"),
                    name: name.to_owned(),
                    original: kind == "original" || attribute(line, "DEFAULT") == Some("YES"),
                    group: read("GROUP-ID").unwrap_or_default(),
                    url,
                });
            }
            Some("SUBTITLES") => {
                self.subtitles
                    .extend(read("LANGUAGE").map(|language| Subtitles {
                        language,
                        name,
                        url,
                    }));
            }
            _ => {}
        }
    }

    /// The sharpest quality of at most `lines`, or the least sharp one if all are above it.
    pub fn at_most(&self, lines: u32) -> Option<&Quality> {
        at_most(&self.qualities, lines)
    }

    /// Has the video saved in the sharpest quality of at most `lines`, or the least sharp one if all
    /// are above it.
    pub fn save_at_most(&mut self, lines: u32) {
        self.saved = at_most(&self.to_save, lines).cloned();
    }

    /// How many bytes the video has in `quality` with the sound that goes with it, if YouTube says so
    pub fn size(&self, quality: &Quality) -> Option<u64> {
        let sound = self.sound_of(quality, None);
        let sound = sound.map_or(Some(0), |sound| size(&sound.url));
        Some(size(&quality.url)? + sound?)
    }

    /// A list for the player with `quality` and `sound` alone, or the video's own sound.
    pub fn list(&self, quality: &Quality, sound: Option<&Sound>) -> String {
        let sound = self.sound_of(quality, sound);
        let media = sound.map(|sound| {
            format!(
                "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"{}\",NAME=\"{}\",DEFAULT=YES,AUTOSELECT=YES,URI=\"{}\"\n",
                sound.group, sound.name, sound.url
            )
        });
        // The list must not name subtitles it doesn't have.
        let line = without(&quality.line, "SUBTITLES");
        format!(
            "#EXTM3U\n#EXT-X-INDEPENDENT-SEGMENTS\n{}{line}\n{}\n",
            media.unwrap_or_default(),
            quality.url
        )
    }

    /// The address of `sound` alone, or of the video's own, at its best.
    pub fn sound_url<'a>(&'a self, sound: Option<&'a Sound>) -> Option<&'a str> {
        sound
            .or(self.sounds.first())
            .map(|sound| sound.url.as_str())
    }

    /// The addresses of the pictures of `quality` and of the sound that goes with them.
    pub fn urls(&self, quality: &Quality, sound: Option<&Sound>) -> (String, Option<String>) {
        (
            quality.url.clone(),
            self.sound_of(quality, sound).map(|sound| sound.url.clone()),
        )
    }

    /// The track of `sound`'s language in the group `quality` goes with.
    fn sound_of<'a>(&'a self, quality: &Quality, sound: Option<&Sound>) -> Option<&'a Sound> {
        let language = sound
            .or(self.sounds.first())
            .and_then(|sound| sound.language.as_deref());
        let mut group = self
            .all_sounds
            .iter()
            .filter(|sound| sound.group == quality.sounds);
        group
            .clone()
            .find(|sound| sound.language.as_deref() == language)
            .or_else(|| group.next())
    }
}

fn at_most(qualities: &[Quality], lines: u32) -> Option<&Quality> {
    let fits = |quality: &&Quality| quality.lines() <= lines;
    qualities.iter().find(fits).or(qualities.last())
}

/// How many bytes the file has whose parts the list at `url` names, which stands in the address.
fn size(url: &str) -> Option<u64> {
    let (_, size) = url.split_once("clen%3D")?;
    let end = size.find(|letter: char| !letter.is_ascii_digit());
    size[..end.unwrap_or(size.len())].parse().ok()
}

fn quality(line: &str, url: &str) -> Option<Quality> {
    let (width, height) = attribute(line, "RESOLUTION")?.split_once('x')?;
    Some(Quality {
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        rate: attribute(line, "FRAME-RATE")
            .and_then(|rate| rate.parse::<f32>().ok())
            .unwrap_or(0.)
            .round() as u32,
        bits: attribute(line, "BANDWIDTH")?.parse().ok()?,
        codecs: attribute(line, "CODECS").unwrap_or_default().to_owned(),
        hdr: attribute(line, "VIDEO-RANGE").is_some_and(|range| range != "SDR"),
        sounds: attribute(line, "AUDIO").unwrap_or_default().to_owned(),
        line: line.to_owned(),
        url: url.to_owned(),
    })
}

/// `line` without the attribute `name`, whose value is in quotes.
fn without(line: &str, name: &str) -> String {
    let Some(start) = line.find(&format!(",{name}=\"")) else {
        return line.to_owned();
    };
    let value = start + name.len() + 3;
    let end = line[value..]
        .find('"')
        .map_or(line.len(), |at| value + at + 1);
    format!("{}{}", &line[..start], &line[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Tracks {
        let path = format!("{}/tests/data/{name}.m3u8", env!("CARGO_MANIFEST_DIR"));
        Tracks::read(&std::fs::read_to_string(path).unwrap())
    }

    #[test]
    fn a_video_has_each_quality_once_the_best_first() {
        let tracks = read("master");
        let names: Vec<String> = tracks.qualities.iter().map(Quality::name).collect();
        assert_eq!(
            names,
            [
                "2160p60", "1440p60", "1080p60", "720p60", "480p", "360p", "240p", "144p"
            ]
        );
        assert_eq!(tracks.at_most(1080).unwrap().name(), "1080p60");
        assert_eq!(tracks.at_most(100).unwrap().name(), "144p");
        assert_eq!(tracks.sounds.len(), 1);
    }

    #[test]
    fn what_is_saved_plays_in_most_places() {
        let mut tracks = read("master");
        let names: Vec<String> = tracks.to_save.iter().map(Quality::name).collect();
        assert_eq!(
            names,
            [
                "2160p60", "1440p60", "1080p60", "720p60", "480p", "360p", "240p", "144p"
            ]
        );
        for quality in &tracks.to_save {
            assert_eq!(quality.is_h264(), quality.lines() <= 1080);
        }
        assert_eq!(tracks.saved.as_ref().unwrap().name(), "1080p60");
        for (lines, name) in [(2160, "2160p60"), (500, "480p"), (100, "144p")] {
            tracks.save_at_most(lines);
            assert_eq!(tracks.saved.as_ref().unwrap().name(), name);
        }

        // The brighter one has more bits, but looks pale on most screens.
        let line = |bits, range| {
            format!(
                "#EXT-X-STREAM-INF:BANDWIDTH={bits},CODECS=\"vp09\",RESOLUTION=3840x2160,VIDEO-RANGE={range}\n{range}\n"
            )
        };
        let tracks = Tracks::read(&(line(9, "PQ") + &line(5, "SDR")));
        assert_eq!((tracks.to_save.len(), tracks.to_save[0].bits), (1, 5));
    }

    #[test]
    fn a_quality_says_how_large_it_is() {
        let list = |pictures: &str| {
            Tracks::read(&format!(
                "#EXT-X-MEDIA:URI=\"https://a/sgoap/clen%3D50%3Bdur%3D9/b\",TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Default\"\n\
                 #EXT-X-STREAM-INF:BANDWIDTH=1,RESOLUTION=640x360,AUDIO=\"234\"\n{pictures}\n"
            ))
        };
        let tracks = list("https://a/sgovp/clen%3D1200%3Bdur%3D9/b");
        assert_eq!(tracks.size(&tracks.to_save[0]), Some(1250));
        let tracks = list("https://a/b");
        assert_eq!(tracks.size(&tracks.to_save[0]), None);
    }

    #[test]
    fn a_wide_quality_is_named_by_its_width() {
        let name = |width, height| {
            let line = format!(
                "#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"avc1\",RESOLUTION={width}x{height},FRAME-RATE=30"
            );
            quality(&line, "https://a").unwrap().name()
        };
        // Twice as wide as high
        assert_eq!(name(3840, 1920), "2160p");
        assert_eq!(name(1920, 960), "1080p");
        assert_eq!(name(854, 428), "480p");
        assert_eq!(name(426, 214), "240p");
        // As wide as in the cinema
        assert_eq!(name(2560, 1066), "1440p");
        // Standing, and taller than 16:9
        assert_eq!(name(1080, 1920), "1080p");
        assert_eq!(name(886, 1920), "1080p");
        // Less wide than 16:9
        assert_eq!(name(1440, 1080), "1080p");
        assert_eq!(name(1080, 1080), "1080p");
    }

    #[test]
    fn the_original_sound_of_a_dubbed_video_comes_first() {
        let tracks = read("master_dub");
        let original = &tracks.sounds[0];
        assert_eq!(
            (original.name.as_str(), original.language.as_deref()),
            ("American English", Some("en-US"))
        );
        assert!(original.original);
        assert_eq!(
            tracks.sounds.iter().filter(|sound| sound.original).count(),
            1
        );
        let turkish = tracks
            .sounds
            .iter()
            .find(|sound| sound.language.as_deref() == Some("tr"))
            .unwrap();
        assert_eq!(turkish.name, "Türkçe");
        assert!(
            tracks
                .subtitles
                .iter()
                .any(|subtitles| subtitles.name == "Türkçe")
        );
    }

    #[test]
    fn the_players_list_has_one_quality_and_one_sound() {
        let tracks = read("master_dub");
        let turkish = tracks
            .sounds
            .iter()
            .find(|sound| sound.language.as_deref() == Some("tr"))
            .unwrap();
        for quality in &tracks.qualities {
            for sound in [None, Some(turkish)] {
                let list = tracks.list(quality, sound);
                assert_eq!(list.matches("#EXT-X-MEDIA:").count(), 1);
                assert_eq!(list.matches("#EXT-X-STREAM-INF:").count(), 1);
                assert!(!list.contains("SUBTITLES"));
                let media = list
                    .lines()
                    .find(|line| line.starts_with("#EXT-X-MEDIA:"))
                    .unwrap();
                let stream = list
                    .lines()
                    .find(|line| line.starts_with("#EXT-X-STREAM-INF:"))
                    .unwrap();
                assert_eq!(attribute(media, "GROUP-ID"), attribute(stream, "AUDIO"));
                assert_eq!(
                    attribute(media, "NAME"),
                    Some(sound.map_or("American English", |_| "Türkçe"))
                );
            }
        }
    }

    #[test]
    fn a_live_stream_has_one_unnamed_sound() {
        let tracks = read("master_live");
        assert_eq!(tracks.qualities[0].name(), "1080p");
        assert_eq!(
            (tracks.sounds.len(), tracks.sounds[0].language.as_deref()),
            (1, None)
        );
        let list = tracks.list(tracks.at_most(720).unwrap(), None);
        assert!(list.contains("RESOLUTION=1280x720") && list.contains("GROUP-ID=\"234\""));
    }

    #[test]
    fn a_streams_parts_follow_each_other() {
        let list = "#EXTM3U\n#EXT-X-TARGETDURATION:7\n#EXTINF:4.5,\nhttps://a/0\n#EXTINF:6.25,\nhttps://a/1\n#EXT-X-ENDLIST\n";
        let part = |start, seconds, url: &str| Part {
            start,
            seconds,
            url: url.to_owned(),
        };
        assert_eq!(
            parts(list),
            [part(0., 4.5, "https://a/0"), part(4.5, 6.25, "https://a/1")]
        );
        // Pieces of an MP4 file come after its start.
        assert_eq!(
            parts("#EXTM3U\n#EXT-X-MAP:URI=\"https://a/start\"\n#EXTINF:4.5,\nhttps://a/0\n"),
            [
                part(0., 0., "https://a/start"),
                part(0., 4.5, "https://a/0")
            ]
        );
    }

    #[test]
    fn attributes_are_read_past_commas_in_quotes() {
        let line = "#EXT-X-STREAM-INF:BANDWIDTH=12,CODECS=\"avc1,mp4a\",AUDIO=\"234\",SUBTITLES=\"vtt\",CLOSED-CAPTIONS=NONE";
        assert_eq!(attribute(line, "AUDIO"), Some("234"));
        assert_eq!(attribute(line, "CLOSED-CAPTIONS"), Some("NONE"));
        assert_eq!(attribute(line, "NAME"), None);
        assert_eq!(
            without(line, "SUBTITLES"),
            "#EXT-X-STREAM-INF:BANDWIDTH=12,CODECS=\"avc1,mp4a\",AUDIO=\"234\",CLOSED-CAPTIONS=NONE"
        );
    }
}
