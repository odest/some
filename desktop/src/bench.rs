//! The tools that make a new file of one of the user's songs or videos: what is open in them, its
//! preview, and writing the new one. What is in a file and how one is written is in the core, see
//! [`some_core::media`]. The one that corrects a file itself has only its page's frame from here, and
//! the rest is in [`crate::details`].

use std::{
    cell::Cell,
    fs::File,
    mem,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

use gpui_base::input::{InputEvent, InputState};
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{
    Saving,
    media::{self, About, Details, Keep, Make, Media, Work},
    place,
};

use crate::{
    app::{Page, SomeApp, Tab},
    details::Desk,
    downloads::PartFile,
    feeds::away,
    film::Picture,
    language::texts,
    pictures::{decode, to_image},
    player::{self, Player, State, TrackKind, loudness, strip},
    tracks, words,
};

/// The shortest part that can be kept, in seconds.
const SHORTEST: f64 = 0.5;
/// How far a press moves an end that can be anywhere.
const NUDGE: f64 = 0.1;
/// The same with a key that goes farther.
pub const LEAP: f64 = 5.;
/// How close to the end of the part it counts as being there.
const AT_END: f64 = 0.05;
/// How many frames of a video its timeline has, and how high they are, in pixels.
pub const FRAMES: usize = 24;
const FRAME_HEIGHT: u32 = 144;
/// In how many parts a song's loudness is measured.
const LOUDNESS: usize = 600;

/// What can be made of a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    /// A part of a song or a video
    Cut,
    /// The sound of a video
    Sound,
    /// A video without its sound
    Silent,
    /// The same song, saying something else about itself
    Details,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Cut, Self::Sound, Self::Silent, Self::Details];

    pub fn id(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Sound => "sound",
            Self::Silent => "silent",
            Self::Details => "details",
        }
    }

    /// What its card and its page say.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cut => texts::media_cut(),
            Self::Sound => texts::media_sound(),
            Self::Silent => texts::media_silent(),
            Self::Details => texts::media_details(),
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Cut => texts::media_cut_summary(),
            Self::Sound => texts::media_sound_summary(),
            Self::Silent => texts::media_silent_summary(),
            Self::Details => texts::media_details_summary(),
        }
    }

    pub fn sign(self) -> (ShapeKind, &'static str) {
        match self {
            Self::Cut => (ShapeKind::Clover4Leaf, "content_cut"),
            Self::Sound => (ShapeKind::Cookie12Sided, "music_video"),
            Self::Silent => (ShapeKind::Pentagon, "volume_off"),
            Self::Details => (ShapeKind::Gem, "edit_note"),
        }
    }

    pub fn takes_songs(self) -> bool {
        matches!(self, Self::Cut | Self::Details)
    }

    pub fn takes_videos(self) -> bool {
        self != Self::Details
    }

    /// Whether what is at `path` looks as if it could be opened. What is in it decides in the end.
    pub fn takes(self, path: &Path) -> bool {
        const VIDEOS: [&str; 6] = ["mp4", "m4v", "mov", "3gp", "mkv", "webm"];
        const SONGS: [&str; 6] = ["mp3", "m4a", "m4b", "opus", "flac", "wav"];
        // Of these a new file can't be made, or they can't be corrected.
        const CORRECTED: [&str; 5] = ["ogg", "oga", "aac", "aif", "aiff"];
        const MADE: [&str; 1] = ["mka"];
        let ending = path.extension().and_then(|ending| ending.to_str());
        ending.is_some_and(|ending| {
            let ending = ending.to_ascii_lowercase();
            let is = |list: &[&str]| list.contains(&ending.as_str());
            match self {
                Self::Details => is(&SONGS) || is(&CORRECTED),
                Self::Cut => is(&SONGS) || is(&MADE) || is(&VIDEOS),
                Self::Sound | Self::Silent => is(&VIDEOS),
            }
        })
    }

    /// Why nothing can be made of a file with this in it, if nothing can.
    fn refuses(self, about: &About) -> Option<Trouble> {
        if self.takes_songs() {
            None
        } else if !about.pictures {
            Some(Trouble::Song)
        } else {
            about.sounds.is_empty().then_some(Trouble::Silent)
        }
    }
}

/// Why a file can't be opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// It is of a kind that can't be read.
    Unsupported,
    Damaged,
    /// It is a song where only videos can be opened.
    Song,
    /// It is a video without the sound that the tool is for.
    Silent,
    /// It is gone, or somebody else has it.
    Closed,
}

impl Trouble {
    pub fn words(self) -> &'static str {
        match self {
            Self::Unsupported => texts::media_unsupported(),
            Self::Damaged => texts::media_damaged(),
            Self::Song => texts::media_no_video(),
            Self::Silent => texts::media_no_sound(),
            Self::Closed => texts::media_closed(),
        }
    }
}

impl From<media::Error> for Trouble {
    fn from(error: media::Error) -> Self {
        match error {
            media::Error::Unsupported(_) => Self::Unsupported,
            media::Error::Broken(_) | media::Error::Nothing => Self::Damaged,
            _ => Self::Closed,
        }
    }
}

/// The part of a file that is kept, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    length: f64,
    /// Where it can start, or nothing if it can anywhere
    pub starts: Vec<f64>,
    pub from: f64,
    pub until: f64,
}

impl Span {
    /// All of a file that is `length` long.
    pub fn new(length: f64, starts: Vec<f64>) -> Self {
        Self {
            length,
            from: starts.first().copied().unwrap_or(0.),
            starts,
            until: length,
        }
    }

    /// How long it is, between its ends as they are shown.
    pub fn seconds(&self) -> f64 {
        tenths(self.until) - tenths(self.from)
    }

    /// Whether nothing would be cut off.
    pub fn is_whole(&self) -> bool {
        self.from <= self.starts.first().copied().unwrap_or(0.) && self.until >= self.length
    }

    /// Where it can start, up to the last place that leaves enough of it.
    fn fitting(&self) -> &[f64] {
        let latest = self.until - SHORTEST;
        let fit = self.starts.partition_point(|start| *start <= latest);
        &self.starts[..fit.max(1).min(self.starts.len())]
    }

    fn start_anywhere(&mut self, second: f64) {
        self.from = tenths(second).min(self.until - SHORTEST).max(0.);
    }

    /// Starts it as close to `second` as it can.
    pub fn start_near(&mut self, second: f64) {
        let away = |start: &f64| (start - second).abs();
        let nearest = self.fitting().iter().copied();
        match nearest.min_by(|a, b| away(a).total_cmp(&away(b))) {
            Some(start) => self.from = start,
            None => self.start_anywhere(second),
        }
    }

    /// Starts it so that what is at `second` is in it.
    pub fn start_with(&mut self, second: f64) {
        // What is shown of a time is rounded, and is typed so.
        let before = |start: &&f64| **start <= second + NUDGE / 2.;
        match (self.fitting().iter().rfind(before), self.starts.first()) {
            (Some(start), _) | (None, Some(start)) => self.from = *start,
            (None, None) => self.start_anywhere(second),
        }
    }

    pub fn end_at(&mut self, second: f64) {
        let second = if second > self.length - AT_END {
            self.length
        } else {
            tenths(second)
        };
        self.until = second.max(self.from + SHORTEST).min(self.length);
    }

    /// Moves its start by `seconds`, and at least to the next place where it can be.
    pub fn move_start(&mut self, seconds: f64) {
        let (from, to) = (self.from, self.from + seconds);
        if self.starts.is_empty() {
            return self.start_anywhere(to);
        }
        let mut places = self.fitting().iter().copied();
        let next = if seconds > 0. {
            places.find(|start| *start > from && *start >= to.min(self.until - SHORTEST))
        } else {
            places.rfind(|start| *start < from && *start <= to.max(self.starts[0]))
        };
        // The last one, where there is none so far.
        let last = || (seconds > 0.).then(|| self.fitting().last().copied())?;
        self.from = next.or_else(last).unwrap_or(from).max(self.starts[0]);
    }

    pub fn move_end(&mut self, seconds: f64) {
        self.end_at(self.until + seconds);
    }
}

fn tenths(second: f64) -> f64 {
    (second * 10.).round() / 10.
}

/// The seconds that somebody typed, such as "1:02.4", "62.4", or "62,4".
pub fn read_time(text: &str) -> Option<f64> {
    let parts = text.trim().split(':').rev();
    let mut whole = 0.;
    for (index, part) in parts.enumerate() {
        let part = part.replace(',', ".");
        let is_time = index < 3 && part.chars().all(|it| it.is_ascii_digit() || it == '.');
        let part: f64 = part.parse().ok().filter(|_| is_time)?;
        whole += part * 60_f64.powi(index as i32);
    }
    Some(whole)
}

/// What the timeline is drawn with, as far as it is there.
pub enum Look {
    Frames(Vec<Arc<RenderImage>>),
    Loudness(Rc<[f32]>),
}

/// A part of a [`Look`] that is ready.
enum Seen {
    Frame(Arc<RenderImage>),
    Loudness(Vec<f32>),
}

/// What plays of the open file.
#[derive(Default)]
pub struct Preview {
    player: Option<Player>,
    changes: Option<Task<()>>,
    /// The frame it is at
    pub frame: Option<Picture>,
    /// How many times as wide as high the video is, once that is known
    pub aspect: Option<f64>,
    /// Where it is, in seconds
    pub at: f64,
    pub playing: bool,
    /// Where it stops by itself
    stops: Option<f64>,
    failed: bool,
    /// Whether the sound is the one that is picked
    tuned: bool,
    /// How large it was asked to be drawn, in the screen's pixels
    shown: Cell<(u32, u32)>,
}

impl Preview {
    /// Whether the first frame is still to come.
    pub fn is_loading(&self) -> bool {
        self.frame.is_none() && !self.failed
    }

    /// Asks for frames of this size. Called while it is drawn.
    pub fn draw_in(&self, size: (u32, u32)) {
        if size.0 > 0
            && size.1 > 0
            && self.shown.replace(size) != size
            && let Some(player) = &self.player
        {
            player.show(Some(size));
        }
    }

    fn seek(&mut self, second: f64) {
        self.at = second;
        if let Some(player) = &self.player {
            player.seek(second);
        }
    }

    fn pause(&mut self) {
        self.playing = false;
        if let Some(player) = &self.player {
            player.pause(true);
        }
    }
}

/// A new file that is being written.
pub struct Making {
    /// From 0 to 1
    pub progress: f32,
    stop: Arc<AtomicBool>,
}

/// A new file that is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub seconds: f64,
    is_song: bool,
}

/// Why there is no new file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    Full,
    Other,
}

impl From<media::Error> for Failure {
    fn from(error: media::Error) -> Self {
        match error {
            media::Error::Full => Self::Full,
            _ => Self::Other,
        }
    }
}

impl Failure {
    pub fn words(self) -> &'static str {
        match self {
            Self::Full => texts::storage_full(),
            Self::Other => texts::media_save_failed(),
        }
    }
}

/// What was found out about a file.
struct Found {
    path: PathBuf,
    name: String,
    media: Media,
    details: Details,
    has_cover: bool,
}

/// The song or the video that something is made of.
pub struct Job {
    pub tool: Tool,
    pub path: PathBuf,
    /// As the file is called
    pub name: String,
    media: Arc<Media>,
    pub about: About,
    /// What a song says about itself
    pub details: Details,
    pub has_cover: bool,
    pub span: Span,
    /// Which of the sounds of a video is taken, by its place among them
    pub sound: usize,
    pub look: Look,
    pub preview: Preview,
    pub making: Option<Making>,
    pub made: Option<Made>,
    pub failure: Option<Failure>,
    /// Set once it is closed, which ends what is still looked for in it, and tells it from others
    gone: Arc<AtomicBool>,
}

impl Job {
    fn new(tool: Tool, found: Found) -> Self {
        let about = found.media.about();
        let span = Span::new(about.seconds, found.media.starts());
        Self {
            tool,
            path: found.path,
            name: found.name,
            details: found.details,
            has_cover: found.has_cover,
            look: match about.pictures {
                true => Look::Frames(Vec::new()),
                false => Look::Loudness(Rc::default()),
            },
            preview: Preview {
                at: span.from,
                ..Preview::default()
            },
            span,
            sound: 0,
            about,
            media: Arc::new(found.media),
            making: None,
            made: None,
            failure: None,
            gone: Arc::default(),
        }
    }

    /// What a song is called: by itself, or else by its file.
    pub fn title(&self) -> &str {
        let stem = Path::new(&self.name).file_stem().and_then(|it| it.to_str());
        let title = self.details.title.as_deref();
        title.or(stem).unwrap_or(&self.name)
    }

    /// Whether something would be lost with it.
    fn is_begun(&self) -> bool {
        self.making.is_some() || !self.span.is_whole() || self.sound != 0
    }

    /// Whether there is something to make.
    pub fn can_make(&self) -> bool {
        self.making.is_none() && (self.tool != Tool::Cut || !self.span.is_whole())
    }

    /// What the sounds of a video are called.
    pub fn sounds(&self) -> Vec<String> {
        let sounds = self.about.sounds.iter().map(|sound| tracks::About {
            language: sound.language.clone(),
            title: sound.name.clone(),
            channels: Some(sound.channels.into()),
            original: false,
        });
        tracks::names(&sounds.collect::<Vec<_>>())
    }

    /// What to make, and what to call it.
    fn make(&self) -> (Make, String) {
        let stem = Path::new(&self.name).file_stem().unwrap_or_default();
        let stem = stem.to_string_lossy();
        let (keep, part, name) = match self.tool {
            Tool::Cut => {
                let part = self.span.from..self.span.until;
                (Keep::All, Some(part), texts::media_cut_name(&stem))
            }
            // It has another ending than the video.
            Tool::Sound => (Keep::Sound(self.sound), None, stem.into_owned()),
            Tool::Silent => (Keep::Silent, None, texts::media_silent_name(&stem)),
            Tool::Details => unreachable!("it makes no new file"),
        };
        (Make { keep, part }, name)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.gone.store(true, Relaxed);
    }
}

/// What the pointer has hold of on the timeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grip {
    Start,
    End,
    /// Where it plays
    Place,
}

impl Grip {
    pub const ALL: [Self; 3] = [Self::Start, Self::End, Self::Place];

    pub fn name(self) -> &'static str {
        match self {
            Self::Start => texts::media_start(),
            Self::End => texts::media_end(),
            Self::Place => texts::player_position(),
        }
    }
}

pub struct Bench {
    pub tool: Tool,
    pub job: Option<Job>,
    /// Why the last file couldn't be opened
    pub trouble: Option<Trouble>,
    /// Opens a file
    pub opening: Option<Task<()>>,
    picking: Option<Task<()>>,
    /// Where the part starts and ends, as it is typed
    pub times: [Entity<InputState>; 2],
    /// Whether the times are written anew, though one of them is typed in
    rewrites: bool,
    pub grip: Option<Grip>,
    /// How far from what it holds the pointer is, in seconds
    hold: f64,
    /// Whether it plays on once the pointer lets go
    resumes: bool,
    /// What has the keyboard while the ends and the place are moved with it, as in [`Grip::ALL`]
    pub focus: [FocusHandle; 3],
    pub desk: Desk,
}

impl Bench {
    pub fn new(window: &mut Window, cx: &mut Context<SomeApp>) -> Self {
        let times = [Grip::Start, Grip::End].map(|grip| {
            let input = cx.new(|cx| InputState::new(window, cx));
            cx.subscribe(&input, move |app, _, event, cx| match event {
                InputEvent::Change => app.type_time(grip, cx),
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    app.bench.rewrites = true;
                    cx.notify();
                }
                InputEvent::Focus => {}
            })
            .detach();
            input
        });
        Self {
            tool: Tool::Cut,
            job: None,
            trouble: None,
            opening: None,
            picking: None,
            times,
            rewrites: false,
            grip: None,
            hold: 0.,
            resumes: false,
            focus: Grip::ALL.map(|_| cx.focus_handle().tab_stop(true)),
            desk: Desk::new(window, cx),
        }
    }

    /// Whether a file is open in the tool.
    fn is_busy(&self) -> bool {
        match self.tool {
            Tool::Details => self.desk.sheet.is_some(),
            _ => self.job.is_some(),
        }
    }

    /// The open file, if it is still the one that `gone` belongs to.
    fn job_of(&mut self, gone: &Arc<AtomicBool>) -> Option<&mut Job> {
        self.job.as_mut().filter(|job| Arc::ptr_eq(&job.gone, gone))
    }
}

/// Finds out what is in the file at `path`.
fn look(path: PathBuf, tool: Tool) -> Result<Found, Trouble> {
    if path.is_dir() {
        return Err(Trouble::Unsupported);
    }
    let read = || {
        let mut file = File::open(&path)?;
        let media = Media::read(&mut file)?;
        let is_song = !media.about().pictures;
        // A song that says nothing of itself can be cut as well.
        let details = is_song.then(|| Details::read(&mut file).ok()).flatten();
        let has_cover = is_song && media::cover(&mut file).is_ok_and(|cover| cover.is_some());
        Ok((media, details.unwrap_or_default(), has_cover))
    };
    let (media, details, has_cover) = read().map_err(|error: media::Error| {
        log::warn!("couldn't open a file: {error}");
        Trouble::from(error)
    })?;
    if let Some(trouble) = tool.refuses(&media.about()) {
        return Err(trouble);
    }
    let name = path.file_name().unwrap_or_default();
    Ok(Found {
        name: name.to_string_lossy().into_owned(),
        path,
        media,
        details,
        has_cover,
    })
}

/// Writes what `make` says of the file at `path`, and puts it beside that as `name`, or into the
/// folder `elsewhere` if nothing can be written there.
fn write(
    path: &Path,
    media: &Media,
    make: &Make,
    name: &str,
    elsewhere: impl FnOnce() -> Option<PathBuf>,
    work: &Work,
) -> media::Result<PathBuf> {
    let mut file = File::open(path)?;
    let folder = path.parent().unwrap_or(Path::new("."));
    let part = PartFile::bound_for(folder)?;
    let mut out = File::create(part.path())?;
    media.make(&mut file, make, &mut out, work)?;
    drop(out);
    let ending = media.ending(make.keep);
    let placed = place(part.path(), folder, name, ending).or_else(|error| {
        let folder = elsewhere().ok_or(error)?;
        place(part.path(), &folder, name, ending)
    });
    Ok(placed?)
}

impl SomeApp {
    /// Opens the page of `tool`. What was begun there and not saved is still there, but not a file that
    /// was only opened.
    pub fn open_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        let job = self.bench.job.as_ref();
        let stays = job.is_some_and(|job| job.tool == tool && job.made.is_none() && job.is_begun());
        if tool == Tool::Details {
            self.tidy_details(cx);
        } else if !stays {
            self.close_media(cx);
        }
        self.bench.opening = None;
        self.bench.tool = tool;
        self.bench.trouble = None;
        self.go_to_root(Tab::Tools);
        self.open(Page::Bench(tool));
    }

    /// Whether the page of such a tool is on screen.
    pub fn shows_bench(&self) -> bool {
        !self.player_open && matches!(self.pages.last(), Some(Page::Bench(_)))
    }

    /// Whether the keys belong to what is open in the tool.
    pub fn cuts(&self) -> bool {
        self.shows_bench() && self.bench.tool != Tool::Details && self.bench.job.is_some()
    }

    /// Whether the user picks a file for a tool among those on this computer.
    pub fn chooses_media(&self) -> bool {
        self.shows_bench() && !self.bench.is_busy()
    }

    /// Closes the file that is open in the tool, for another one to be chosen from the list. Changes to a
    /// song don't go without a question.
    pub fn put_media_away(&mut self, cx: &mut Context<Self>) {
        self.bench.trouble = None;
        if self.bench.tool == Tool::Details {
            self.put_details_away(cx);
        } else {
            self.close_media(cx);
        }
        cx.notify();
    }

    fn close_media(&mut self, cx: &mut Context<Self>) {
        self.bench.opening = None;
        self.bench.grip = None;
        let Some(mut job) = self.bench.job.take() else {
            return;
        };
        if let Look::Frames(frames) = &mut job.look {
            for frame in frames.drain(..) {
                cx.drop_image(frame, None);
            }
        }
    }

    /// Lets the user pick a file for the tool.
    pub fn pick_media(&mut self, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(texts::media_choose().into()),
        });
        self.bench.picking = Some(cx.spawn(async move |app, cx| {
            if let Ok(Ok(Some(files))) = files.await
                && let Some(file) = files.into_iter().next()
            {
                let _ = app.update(cx, |app, cx| app.open_media(file, cx));
            }
        }));
    }

    pub fn drop_media(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        match paths.paths().first() {
            Some(path) if self.takes_cover(path) => self.take_cover(path.clone(), cx),
            Some(path) => self.open_media(path.clone(), cx),
            None => {}
        }
    }

    /// Opens the file at `path` in the tool, in place of the one before.
    pub fn open_media(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let tool = self.bench.tool;
        if tool == Tool::Details {
            return self.open_details(path, cx);
        }
        self.bench.trouble = None;
        self.bench.opening = Some(cx.spawn(async move |app, cx| {
            let found = away(cx, move || look(path, tool)).await;
            let _ = app.update(cx, |app, cx| {
                app.bench.opening = None;
                match found {
                    Ok(found) => {
                        app.close_media(cx);
                        app.bench.job = Some(Job::new(tool, found));
                        app.bench.rewrites = true;
                        app.look_inside(cx);
                    }
                    // What is open stays.
                    Err(trouble) if app.bench.job.is_some() => app.say(trouble.words(), cx),
                    Err(trouble) => app.bench.trouble = Some(trouble),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Finds out what the timeline shows: frames of a video, or how loud a song is.
    fn look_inside(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.bench.job.as_ref().filter(|_| self.services.plays) else {
            return;
        };
        let (path, seconds, gone) = (job.path.clone(), job.about.seconds, job.gone.clone());
        let is_video = job.about.pictures;
        let (sender, parts) = async_channel::unbounded();
        let mark = gone.clone();
        blocking::unblock(move || {
            let looked = if is_video {
                let time = |index| seconds * (index as f64 + 0.5) / FRAMES as f64;
                let times: Vec<f64> = (0..FRAMES).map(time).collect();
                strip(&path, &times, FRAME_HEIGHT, &gone, |frame| {
                    if let Some(frame) = decode(&frame) {
                        let frame = Seen::Frame(Arc::new(to_image(frame)));
                        _ = sender.try_send(frame);
                    }
                })
            } else {
                let parts = loudness(&path, LOUDNESS, &gone);
                parts.map(|parts| _ = sender.try_send(Seen::Loudness(parts)))
            };
            if let Err(error) = looked {
                // It can be cut without that too.
                log::warn!("couldn't look into a file: {error}");
            }
        })
        .detach();
        cx.spawn(async move |app, cx| {
            while let Ok(seen) = parts.recv().await {
                let taken = app.update(cx, |app, cx| {
                    let job = app.bench.job_of(&mark)?;
                    match (&mut job.look, seen) {
                        (Look::Frames(frames), Seen::Frame(frame)) => frames.push(frame),
                        (look, Seen::Loudness(parts)) => *look = Look::Loudness(parts.into()),
                        _ => {}
                    }
                    cx.notify();
                    Some(())
                });
                if !matches!(taken, Ok(Some(()))) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Plays what is open while it is on screen, and shows how far that is. Called in every frame.
    pub fn follow_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_details(window, cx);
        let shows = self.shows_bench() && self.bench.tool != Tool::Details;
        let Some(job) = &mut self.bench.job else {
            return;
        };
        if !shows {
            if job.preview.player.is_some() || job.preview.playing {
                // The frame shows until there is another one, once the page is back.
                job.preview = Preview {
                    at: job.preview.at,
                    frame: job.preview.frame.take(),
                    aspect: job.preview.aspect,
                    ..Preview::default()
                };
            }
            return;
        }
        if job.preview.player.is_none() && self.services.plays && !job.preview.failed {
            self.open_preview(cx);
        }
        self.follow_preview();
        // One of the two is heard, the one that was started last.
        if self.playing && self.player.is_some() {
            self.rest_preview();
        }
        self.write_times(window, cx);
        if self
            .bench
            .job
            .as_ref()
            .is_some_and(|job| job.preview.playing)
        {
            window.request_animation_frame();
        }
    }

    fn open_preview(&mut self, cx: &mut Context<Self>) {
        let Some(job) = &mut self.bench.job else {
            return;
        };
        let player = match (job.about.pictures, self.adapter.clone()) {
            (false, _) => Player::sound(),
            (true, Some(adapter)) => Player::video(adapter),
            (true, None) => {
                job.preview.failed = true;
                return;
            }
        };
        player.open(player::Media {
            source: job.path.to_string_lossy().into_owned(),
            start: Some(job.preview.at),
            paused: true,
            speed: 1.,
            ..Default::default()
        });
        let changes = player.changes.clone();
        job.preview.player = Some(player);
        job.preview.shown = Cell::default();
        job.preview.changes = Some(cx.spawn(async move |app, cx| {
            while changes.recv().await.is_ok() {
                if app.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
    }

    /// Takes over what the player has to tell.
    fn follow_preview(&mut self) {
        let Some(job) = &mut self.bench.job else {
            return;
        };
        let preview = &mut job.preview;
        let Some(player) = &preview.player else {
            return;
        };
        if let Some(frame) = player.frame() {
            preview.frame = Some(frame);
        }
        let status = player.status();
        preview.aspect = status.aspect.or(preview.aspect);
        match status.state {
            State::Idle => return,
            State::Failed => {
                preview.failed = true;
                preview.playing = false;
                return;
            }
            _ => preview.at = status.position,
        }
        if !preview.tuned && !status.tracks.is_empty() {
            preview.tuned = true;
            let sounds = status.tracks.iter();
            let mut sounds = sounds.filter(|track| track.kind == TrackKind::Audio);
            match job.tool {
                Tool::Cut | Tool::Details => {}
                Tool::Sound => {
                    if let Some(sound) = sounds.nth(job.sound) {
                        player.pick(TrackKind::Audio, Some(sound.id));
                    }
                }
                Tool::Silent => player.pick(TrackKind::Audio, None),
            }
        }
        let ends = preview.stops.filter(|stop| status.position >= *stop);
        if preview.playing && (ends.is_some() || status.state == State::Ended) {
            preview.pause();
            if let Some(end) = ends {
                preview.seek(end);
            }
        }
    }

    /// Takes the sound at `index` of the open video.
    pub fn pick_media_sound(&mut self, index: usize) {
        if let Some(job) = self.bench.job.as_mut().filter(|job| job.making.is_none()) {
            job.sound = index;
            job.preview.tuned = false;
            (job.made, job.failure) = (None, None);
        }
    }

    /// Plays the part from where it is, or from its start once it has ended, or pauses it.
    pub fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        let Some(job) = &mut self.bench.job else {
            return;
        };
        let (preview, span) = (&mut job.preview, &job.span);
        if preview.playing {
            return preview.pause();
        }
        let ended = (preview.at - span.until).abs() <= AT_END;
        if ended || preview.at >= job.about.seconds - AT_END {
            preview.seek(span.from);
        }
        // What lies after the part can be heard too.
        preview.stops = Some(span.until).filter(|until| preview.at < *until);
        preview.playing = true;
        if let Some(player) = &preview.player {
            player.pause(false);
        }
        if self.playing && self.player.is_some() {
            self.toggle_play(cx);
        }
    }

    /// Makes way for the music or a video.
    pub fn rest_preview(&mut self) {
        if let Some(job) = self.bench.job.as_mut().filter(|job| job.preview.playing) {
            job.preview.pause();
        }
    }

    /// Goes to `second` of what is open.
    pub fn seek_preview(&mut self, second: f64) {
        let Some(job) = &mut self.bench.job else {
            return;
        };
        let second = second.clamp(0., job.about.seconds.max(0.));
        job.preview.stops = Some(job.span.until).filter(|until| second < *until);
        job.preview.seek(second);
    }

    /// Goes `seconds` on, or back.
    pub fn step_preview(&mut self, seconds: f64) {
        if let Some(job) = &self.bench.job {
            self.seek_preview(job.preview.at + seconds);
        }
    }

    /// Goes to the start of the part, or to its end.
    pub fn go_to_grip(&mut self, grip: Grip) {
        let Some(job) = &self.bench.job else {
            return;
        };
        self.seek_preview(match grip {
            Grip::Start => job.span.from,
            Grip::End => job.span.until,
            Grip::Place => job.preview.at,
        });
    }

    /// Changes the part, and shows the end that was moved.
    fn change_span(&mut self, grip: Grip, change: impl FnOnce(&mut Span)) {
        let job = self.bench.job.as_mut();
        let Some(job) = job.filter(|job| job.making.is_none() && job.tool == Tool::Cut) else {
            return;
        };
        let before = job.span.clone();
        change(&mut job.span);
        if job.span != before {
            job.made = None;
            job.failure = None;
        }
        self.go_to_grip(grip);
    }

    /// Moves an end of the part, or the place it plays at, by `seconds`.
    pub fn move_grip(&mut self, grip: Grip, seconds: f64) {
        if grip == Grip::Place {
            return self.step_preview(seconds);
        }
        self.rest_preview();
        self.bench.rewrites = true;
        self.change_span(grip, |span| match grip {
            Grip::Start => span.move_start(seconds),
            _ => span.move_end(seconds),
        });
    }

    /// Moves an end of the part a little earlier or later.
    pub fn nudge(&mut self, grip: Grip, later: bool) {
        self.move_grip(grip, if later { NUDGE } else { -NUDGE });
    }

    /// Starts or ends the part where it plays.
    pub fn cut_here(&mut self, grip: Grip) {
        let Some(at) = self.bench.job.as_ref().map(|job| job.preview.at) else {
            return;
        };
        self.bench.rewrites = true;
        let playing = self
            .bench
            .job
            .as_ref()
            .is_some_and(|job| job.preview.playing);
        if grip == Grip::Start && playing {
            // It is heard on, rather than from there again.
            let job = self.bench.job.as_mut();
            let Some(job) = job.filter(|job| job.making.is_none()) else {
                return;
            };
            job.span.start_with(at);
            (job.made, job.failure) = (None, None);
            return;
        }
        self.rest_preview();
        self.change_span(grip, |span| match grip {
            Grip::Start => span.start_with(at),
            _ => span.end_at(at),
        });
    }

    /// Takes hold of `grip` with the pointer at `second`, until [`Self::let_go`].
    pub fn grab(&mut self, grip: Grip, second: f64) {
        // An end stays under the pointer as it was, rather than jumping to it.
        self.bench.hold = match (grip, &self.bench.job) {
            (Grip::Start, Some(job)) => job.span.from - second,
            (Grip::End, Some(job)) => job.span.until - second,
            _ => 0.,
        };
        self.bench.resumes = grip == Grip::Place
            && self
                .bench
                .job
                .as_ref()
                .is_some_and(|job| job.preview.playing);
        self.rest_preview();
        self.bench.grip = Some(grip);
        if grip == Grip::Place {
            self.seek_preview(second);
        } else {
            self.go_to_grip(grip);
        }
    }

    /// Follows the pointer to `second` with what it has hold of.
    pub fn drag_to(&mut self, second: f64) {
        let Some(grip) = self.bench.grip else {
            return;
        };
        let second = second + self.bench.hold;
        if grip == Grip::Place {
            return self.seek_preview(second);
        }
        self.bench.rewrites = true;
        self.change_span(grip, |span| match grip {
            Grip::Start => span.start_near(second),
            _ => span.end_at(second),
        });
    }

    pub fn let_go(&mut self, cx: &mut Context<Self>) {
        self.bench.grip = None;
        if mem::take(&mut self.bench.resumes) {
            self.toggle_preview(cx);
        }
    }

    /// Moves an end of the part to the time that is typed.
    fn type_time(&mut self, grip: Grip, cx: &mut Context<Self>) {
        let [start, end] = &self.bench.times;
        let typed = if grip == Grip::Start { start } else { end };
        let typed = typed.read(cx).value();
        let Some(job) = &self.bench.job else {
            return;
        };
        let now = if grip == Grip::Start {
            job.span.from
        } else {
            job.span.until
        };
        // It was written there by the app.
        if *typed == words::exact(now) {
            return;
        }
        if let Some(second) = read_time(&typed) {
            self.rest_preview();
            self.change_span(grip, |span| match grip {
                Grip::Start => span.start_with(second),
                _ => span.end_at(second),
            });
            cx.notify();
        }
    }

    /// Writes where the part starts and ends into its fields, unless somebody types there.
    fn write_times(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rewrites = mem::take(&mut self.bench.rewrites);
        let Some(job) = &self.bench.job else {
            return;
        };
        let seconds = [job.span.from, job.span.until];
        for (input, second) in self.bench.times.iter().zip(seconds) {
            let state = input.read(cx);
            let time = words::exact(second);
            let typed_in = state.focus_handle(cx).is_focused(window) && !rewrites;
            if !typed_in && *state.value() != time {
                input.update(cx, |input, cx| input.set_value(time, window, cx));
            }
        }
    }

    /// Writes the new file, or what was corrected.
    pub fn make(&mut self, cx: &mut Context<Self>) {
        if self.bench.tool == Tool::Details {
            return self.save_details(cx);
        }
        let elsewhere = self.services.saved;
        let Some(job) = self.bench.job.as_mut().filter(|job| job.can_make()) else {
            return;
        };
        let (stop, gone) = (Arc::new(AtomicBool::new(false)), job.gone.clone());
        let (sender, steps) = async_channel::unbounded();
        job.making = Some(Making {
            progress: 0.,
            stop: stop.clone(),
        });
        job.made = None;
        job.failure = None;
        let (make, name) = job.make();
        let seconds = make.part.as_ref().map(|part| part.end - part.start);
        let seconds = seconds.unwrap_or(job.about.seconds);
        let is_song = !job.about.pictures || job.tool == Tool::Sound;
        let saving = if is_song {
            Saving::Sound
        } else {
            Saving::Video
        };
        let (path, media) = (job.path.clone(), job.media.clone());
        let mark = gone.clone();
        cx.spawn(async move |app, cx| {
            while let Ok(progress) = steps.recv().await {
                let _ = app.update(cx, |app, cx| {
                    let making = app.bench.job_of(&mark).and_then(|job| job.making.as_mut());
                    if let Some(making) = making {
                        making.progress = progress;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |app, cx| {
            let result = away(cx, move || {
                let shown = Cell::new(0);
                let progress = |progress: f32| {
                    // Drawing every hundredth is enough.
                    let percent = (progress * 100.) as u32;
                    if shown.replace(percent) != percent {
                        _ = sender.try_send(progress);
                    }
                };
                let work = Work {
                    stop: &stop,
                    progress: &progress,
                };
                let elsewhere = || elsewhere?(saving);
                let path = write(&path, &media, &make, &name, elsewhere, &work)?;
                let name = path.file_name().unwrap_or_default();
                Ok(Made {
                    name: name.to_string_lossy().into_owned(),
                    size: path.metadata()?.len(),
                    seconds,
                    is_song,
                    path,
                })
            })
            .await;
            let _ = app.update(cx, |app, cx| app.finish_media(&gone, result, cx));
        })
        .detach();
    }

    fn finish_media(
        &mut self,
        gone: &Arc<AtomicBool>,
        result: media::Result<Made>,
        cx: &mut Context<Self>,
    ) {
        let (made, failure) = match result {
            Ok(made) => (Some(made), None),
            Err(media::Error::Stopped) => (None, None),
            Err(error) => {
                log::warn!("couldn't make a file: {error}");
                (None, Some(Failure::from(error)))
            }
        };
        if made.is_some() && self.device.is_known() {
            self.look_through_device(cx);
        }
        let shows = self.shows_bench();
        let job = self.bench.job_of(gone);
        let is_seen = shows && job.is_some();
        let message = match (&made, failure) {
            (Some(made), _) => Some(texts::media_saved_as(&made.name)),
            (_, failure) => failure.map(|failure| failure.words().into()),
        };
        if let Some(job) = job {
            job.making = None;
            job.made = made;
            job.failure = failure;
        }
        if let Some(message) = message.filter(|_| !is_seen) {
            self.say(message, cx);
        }
        cx.notify();
    }

    /// Ends the writing of the new file, of which nothing stays.
    pub fn stop_making(&mut self) {
        let making = self.bench.job.as_ref().and_then(|job| job.making.as_ref());
        if let Some(making) = making {
            making.stop.store(true, Relaxed);
        }
    }

    /// Plays the file that was made.
    pub fn play_made(&mut self, cx: &mut Context<Self>) {
        let Some(job) = &self.bench.job else {
            return;
        };
        let Some(made) = &job.made else {
            return;
        };
        let id = made.path.to_string_lossy().into_owned();
        let file = some_core::File {
            path: made.path.clone(),
            size: made.size,
            added: words::now(),
        };
        let seconds = Some(made.seconds.round() as u64);
        if !made.is_song {
            let video = some_core::youtube::Video {
                id,
                title: made.name.clone(),
                seconds,
                file: Some(file),
                ..Default::default()
            };
            return self.play_video(video, cx);
        }
        let artist = job.details.artist.clone();
        let song = some_core::music::Song {
            id,
            title: job.title().to_owned(),
            artists: artist
                .map(|name| some_core::music::Link { id: None, name })
                .into_iter()
                .collect(),
            album: job.details.album.clone(),
            cover: job.has_cover.then(|| crate::local::picture(&made.path)),
            seconds,
            file: Some(file),
        };
        self.play_song(song, cx);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{sample, theme};
    use core::prelude::v1::test;

    pub fn open(cx: &mut TestAppContext) -> (Entity<SomeApp>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme::init(theme::Mode::Dark, cx);
            cx.set_reduce_motion(true);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        cx.simulate_resize(size(px(1280.), px(840.)));
        cx.run_until_parked();
        (app, cx)
    }

    /// A folder with a copy of a file of the core's tests, which is gone with it.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn with(file: &str, name: &str) -> (Self, PathBuf) {
            static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let number = NUMBER.fetch_add(1, Relaxed);
            let folder = format!("some-bench-{}-{number}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            std::fs::create_dir_all(&folder).unwrap();
            let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/data");
            let path = folder.join(name);
            std::fs::copy(data.join(file), &path).unwrap();
            (Self(folder), path)
        }

        pub fn names(&self) -> Vec<String> {
            let files = std::fs::read_dir(&self.0).unwrap().flatten();
            let mut names: Vec<String> = files
                .map(|file| file.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Opens `path` in `tool`.
    pub fn open_in(tool: Tool, path: &Path, app: &Entity<SomeApp>, cx: &mut VisualTestContext) {
        app.update(cx, |app, cx| {
            app.open_tool(tool, cx);
            app.open_media(path.to_owned(), cx);
        });
        cx.run_until_parked();
    }

    fn span(app: &Entity<SomeApp>, cx: &mut VisualTestContext) -> (f64, f64) {
        app.read_with(cx, |app, _| {
            let span = &app.bench.job.as_ref().expect("an open file").span;
            (span.from, span.until)
        })
    }

    /// Drags the middle of `grip` to `to`, from 0 to 1 along the timeline.
    fn drag(cx: &mut VisualTestContext, grip: &'static str, to: f32) {
        let held = cx.debug_bounds(grip).expect("something to hold").center();
        let track = cx.debug_bounds("timeline-track").expect("a timeline");
        let to = point(track.left() + track.size.width * to, held.y);
        let left = Some(MouseButton::Left);
        cx.simulate_mouse_move(held, None, Modifiers::default());
        cx.simulate_mouse_down(held, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move((held + to) / 2., left, Modifiers::default());
        cx.simulate_mouse_move(to, left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
    }

    #[test]
    fn times_are_read_as_people_type_them() {
        assert_eq!(read_time("62.4"), Some(62.4));
        assert_eq!(read_time(" 62,4 "), Some(62.4));
        assert_eq!(read_time("1:02.4"), Some(62.4));
        assert_eq!(read_time("1:00:05"), Some(3605.));
        for wrong in ["", ":", "1:", "-3", "1e3", "a", "1:2:3:4", "NaN", "1.2.3"] {
            assert_eq!(read_time(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_song_starts_and_ends_anywhere() {
        let mut span = Span::new(60., Vec::new());
        assert!(span.is_whole());
        span.start_near(12.34);
        span.end_at(40.);
        assert_eq!((span.from, span.until), (12.3, 40.));
        assert!(!span.is_whole());
        span.move_start(NUDGE);
        assert_eq!(span.from, 12.4);
        // The two never pass each other.
        span.start_near(50.);
        assert_eq!(span.from, 40. - SHORTEST);
        span.end_at(1.);
        assert_eq!(span.until, 40.);
        span.move_end(100.);
        span.move_start(-100.);
        assert!(span.is_whole());
        // It is as long as its ends say.
        let span = Span::new(634.567, Vec::new());
        assert_eq!(words::exact(span.seconds()), words::exact(span.until));
    }

    #[test]
    fn a_video_starts_where_it_can() {
        let mut span = Span::new(20., vec![0., 5., 10., 15.]);
        // While it is dragged it jumps to the nearest place, and otherwise what is meant is in it.
        span.start_near(8.);
        assert_eq!(span.from, 10.);
        span.start_with(9.9);
        assert_eq!(span.from, 5.);
        span.start_with(9.96);
        assert_eq!(span.from, 10., "it is shown as 10.0");
        // A press goes to the next place, however far that is.
        span.move_start(NUDGE);
        assert_eq!(span.from, 15.);
        span.move_start(NUDGE);
        assert_eq!(span.from, 15.);
        span.move_start(-NUDGE);
        assert_eq!(span.from, 10.);
        span.move_start(-LEAP);
        assert_eq!(span.from, 5.);
        span.end_at(8.);
        span.move_start(LEAP);
        assert_eq!(span.from, 5., "there is nothing to go to before the end");
        span.move_start(-100.);
        assert_eq!(span.from, 0.);
    }

    #[test]
    fn a_video_that_starts_late_is_whole_from_there() {
        let mut span = Span::new(20., vec![0.5, 6.]);
        assert!(span.is_whole());
        span.start_with(0.);
        assert_eq!(span.from, 0.5);
        span.move_start(-NUDGE);
        assert_eq!(span.from, 0.5);
    }

    #[gpui_kit::test]
    fn a_part_of_a_video_is_cut_out_with_the_pointer(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("film.mp4", "Example.mp4");
        let (app, cx) = open(cx);
        open_in(Tool::Cut, &path, &app, cx);
        assert_eq!(span(&app, cx), (0., 4.));
        app.update(cx, |app, cx| app.make(cx));
        cx.run_until_parked();
        assert_eq!(folder.names().len(), 1, "there is nothing to cut off yet");

        // It has a place to start at every second.
        drag(cx, "grip-Start", 0.3);
        assert_eq!(span(&app, cx), (1., 4.));
        drag(cx, "grip-End", 0.8);
        let (from, until) = span(&app, cx);
        assert!(from == 1. && (until - 3.2).abs() < 0.11, "{until}");
        app.read_with(cx, |app, _| {
            let job = app.bench.job.as_ref().unwrap();
            assert_eq!(job.preview.at, until, "it shows where it ends");
            assert_eq!(
                app.bench.times[1].read_with(cx, |it, _| it.value()),
                words::exact(until)
            );
        });

        app.update(cx, |app, cx| app.make(cx));
        cx.run_until_parked();
        assert_eq!(folder.names(), ["Example (cut).mp4", "Example.mp4"]);
        let made = Media::read(&mut File::open(folder.0.join("Example (cut).mp4")).unwrap());
        let made = made.unwrap().about();
        assert!(
            made.pictures && (made.seconds - 2.2).abs() < 0.2,
            "{}",
            made.seconds
        );
        app.read_with(cx, |app, _| {
            let job = app.bench.job.as_ref().unwrap();
            assert_eq!(job.made.as_ref().unwrap().name, "Example (cut).mp4");
            assert!(job.making.is_none() && app.message.is_none());
        });
        // Another part can be cut out right away, and gets a name of its own.
        drag(cx, "grip-End", 0.6);
        app.read_with(cx, |app, _| {
            assert!(app.bench.job.as_ref().unwrap().made.is_none())
        });
        app.update(cx, |app, cx| app.make(cx));
        cx.run_until_parked();
        assert_eq!(folder.names().len(), 3);
    }

    #[gpui_kit::test]
    fn a_part_of_a_song_is_cut_out_with_the_keyboard(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("song.mp3", "Example.mp3");
        let (app, cx) = open(cx);
        open_in(Tool::Cut, &path, &app, cx);
        let (_, length) = span(&app, cx);
        cx.simulate_keystrokes("right i");
        assert_eq!(span(&app, cx), (1., length));
        cx.simulate_keystrokes("end left i home");
        let (from, _) = span(&app, cx);
        assert!((from - (length - 1.)).abs() < 0.11, "{from}");
        // The ends are moved on their own too, a little at a time.
        let start = app.read_with(cx, |app, _| app.bench.focus[Grip::Start as usize].clone());
        cx.update(|window, cx| window.focus(&start, cx));
        cx.simulate_keystrokes("home right right right");
        assert_eq!(span(&app, cx), (0.3, length));
        cx.simulate_keystrokes("ctrl-s");
        cx.run_until_parked();
        assert_eq!(folder.names(), ["Example (cut).mp3", "Example.mp3"]);
    }

    #[gpui_kit::test]
    fn a_time_is_typed(cx: &mut TestAppContext) {
        let (_folder, path) = Folder::with("song.mp3", "Example.mp3");
        let (app, cx) = open(cx);
        open_in(Tool::Cut, &path, &app, cx);
        let field = app.read_with(cx, |app, _| app.bench.times[0].clone());
        cx.update(|window, cx| {
            let focus = field.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        });
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("0:01");
        let value = |cx: &mut VisualTestContext| field.read_with(cx, |field, _| field.value());
        assert_eq!(span(&app, cx).0, 1.);
        assert_eq!(value(cx), "0:01", "it isn't changed under the user's hands");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(value(cx), "0:01.0");
        // What is no time changes nothing.
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("x");
        assert_eq!(span(&app, cx).0, 1.);
    }

    #[gpui_kit::test]
    fn what_cannot_be_opened_is_told(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("sound.aac", "Example.aac");
        let (app, cx) = open(cx);
        let trouble = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| app.bench.trouble);
        open_in(Tool::Cut, &path, &app, cx);
        assert_eq!(trouble(cx), Some(Trouble::Unsupported));
        open_in(Tool::Cut, &folder.0, &app, cx);
        assert_eq!(trouble(cx), Some(Trouble::Unsupported));
        open_in(Tool::Cut, &folder.0.join("gone.mp4"), &app, cx);
        assert_eq!(trouble(cx), Some(Trouble::Closed));
        // What is open already stays, and another file takes its place.
        let (_other, song) = Folder::with("song.opus", "Example.opus");
        open_in(Tool::Cut, &song, &app, cx);
        assert_eq!(trouble(cx), None);
        app.update(cx, |app, cx| app.open_media(path.clone(), cx));
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!(app.bench.job.as_ref().unwrap().path, song);
            assert!(app.message.is_some());
        });
    }

    #[gpui_kit::test]
    fn what_was_begun_is_still_there(cx: &mut TestAppContext) {
        let (_folder, path) = Folder::with("film.mkv", "Example.mkv");
        let (app, cx) = open(cx);
        open_in(Tool::Cut, &path, &app, cx);
        cx.simulate_keystrokes("right right i");
        let before = span(&app, cx);
        assert!(before.0 > 0.);
        app.update(cx, |app, cx| {
            app.go_to_root(Tab::Home);
            cx.notify();
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| app.open_tool(Tool::Cut, cx));
        cx.run_until_parked();
        assert_eq!(span(&app, cx), before);
    }

    #[gpui_kit::test]
    fn it_draws_at_every_size(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        for (tool, file, name) in [
            (Tool::Cut, "film.mp4", "Example.mp4"),
            (Tool::Cut, "song.flac", "Example.flac"),
            (Tool::Sound, "film.mkv", "Example.mkv"),
            (Tool::Silent, "film.mp4", "Example.mp4"),
        ] {
            let (_folder, path) = Folder::with(file, name);
            open_in(tool, &path, &app, cx);
            for (width, height) in [
                (400., 480.),
                (700., 900.),
                (1000., 600.),
                (1280., 840.),
                (2000., 1200.),
            ] {
                cx.simulate_resize(size(px(width), px(height)));
                cx.run_until_parked();
                let timeline = cx.debug_bounds("timeline").expect("a timeline");
                assert!(
                    timeline.right() <= px(width),
                    "{width}x{height}: {timeline:?}"
                );
                assert!(
                    timeline.size.width > px(300.),
                    "{width}x{height}: {timeline:?}"
                );
            }
        }
    }

    #[gpui_kit::test]
    fn the_sound_of_a_video_becomes_a_song(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("film.mkv", "Example.mkv");
        let (app, cx) = open(cx);
        open_in(Tool::Sound, &path, &app, cx);
        // The whole of it is taken, so its ends can't be moved.
        cx.simulate_keystrokes("right i ctrl-s");
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            let job = app.bench.job.as_ref().unwrap();
            assert!(job.span.is_whole());
            let made = job.made.as_ref().expect("a song");
            assert!(made.is_song);
            let about = Media::read(&mut File::open(&made.path).unwrap()).unwrap();
            assert!(!about.about().pictures && about.about().sounds.len() == 1);
            assert_eq!(made.path.file_stem(), path.file_stem());
        });
        // Another of its sounds is another song.
        let last = app.read_with(cx, |app, _| {
            app.bench.job.as_ref().unwrap().sounds().len() - 1
        });
        app.update(cx, |app, cx| {
            app.pick_media_sound(last);
            assert!(app.bench.job.as_ref().unwrap().made.is_none());
            app.make(cx);
        });
        cx.run_until_parked();
        assert_eq!(folder.names().len(), 3);
    }

    #[gpui_kit::test]
    fn a_video_is_made_silent(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("film.mp4", "Example.mp4");
        let (app, cx) = open(cx);
        open_in(Tool::Silent, &path, &app, cx);
        app.update(cx, |app, cx| app.make(cx));
        cx.run_until_parked();
        assert_eq!(folder.names(), ["Example (silent).mp4", "Example.mp4"]);
        let silent = folder.0.join("Example (silent).mp4");
        let about = Media::read(&mut File::open(&silent).unwrap())
            .unwrap()
            .about();
        assert!(about.pictures && about.sounds.is_empty());
        // There is nothing left to remove from that, or to take from a song.
        let trouble = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| app.bench.trouble);
        app.update(cx, |app, cx| app.close_media(cx));
        open_in(Tool::Silent, &silent, &app, cx);
        assert_eq!(trouble(cx), Some(Trouble::Silent));
        let (_other, song) = Folder::with("song.m4a", "Example.m4a");
        open_in(Tool::Sound, &song, &app, cx);
        assert_eq!(trouble(cx), Some(Trouble::Song));
        assert!(Tool::Cut.takes(&song) && !Tool::Sound.takes(&song) && Tool::Sound.takes(&path));
    }

    #[gpui_kit::test]
    fn a_file_that_was_only_opened_goes(cx: &mut TestAppContext) {
        let (_folder, path) = Folder::with("film.mkv", "Example.mkv");
        let (app, cx) = open(cx);
        let is_open = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| !app.chooses_media());
        for tool in [Tool::Cut, Tool::Sound, Tool::Silent] {
            open_in(tool, &path, &app, cx);
            assert!(is_open(cx));
            app.update(cx, |app, cx| app.open_tool(tool, cx));
            assert!(!is_open(cx));
        }
        // What was begun goes too, once it is put away.
        open_in(Tool::Cut, &path, &app, cx);
        cx.simulate_keystrokes("right right i");
        app.update(cx, |app, cx| app.put_media_away(cx));
        assert!(!is_open(cx));
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages.last(), Some(&Page::Bench(Tool::Cut)));
        });
    }

    #[gpui_kit::test]
    fn another_tool_starts_anew(cx: &mut TestAppContext) {
        let (_folder, path) = Folder::with("film.mp4", "Example.mp4");
        let (app, cx) = open(cx);
        open_in(Tool::Cut, &path, &app, cx);
        app.update(cx, |app, cx| app.open_tool(Tool::Silent, cx));
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert!(app.bench.job.is_none());
            assert_eq!(app.pages.last(), Some(&Page::Bench(Tool::Silent)));
        });
    }
}
