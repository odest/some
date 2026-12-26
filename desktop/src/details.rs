//! The tool that corrects what a song says about itself, in the file itself: its title and the like,
//! and its cover. How these are read and written is in the core, see [`some_core::media`].

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_base::input::{InputEvent, InputState};
use gpui_kit::{prelude::*, *};
use some_core::media::{self, Cover, Details};

use crate::{
    app::{Dialog, SomeApp},
    bench::{Failure, Tool, Trouble},
    downloads::PartFile,
    feeds::away,
    language::texts,
    local::{self, form, picture},
    pictures,
    system::replace_file,
};

/// What can be corrected, besides the cover.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Year,
    Track,
}

impl Field {
    pub const ALL: [Self; 6] = [
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::AlbumArtist,
        Self::Year,
        Self::Track,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Title => "song-title",
            Self::Artist => "song-artist",
            Self::Album => "song-album",
            Self::AlbumArtist => "song-album-artist",
            Self::Year => "song-year",
            Self::Track => "song-track",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Title => texts::media_details_title(),
            Self::Artist => texts::artist(),
            Self::Album => texts::media_details_album(),
            Self::AlbumArtist => texts::media_details_album_artist(),
            Self::Year => texts::media_details_year(),
            Self::Track => texts::media_details_track(),
        }
    }

    /// What `details` have for it, as it is typed.
    fn of(self, details: &Details) -> String {
        let text = match self {
            Self::Title => &details.title,
            Self::Artist => &details.artist,
            Self::Album => &details.album,
            Self::AlbumArtist => &details.album_artist,
            Self::Year => return details.year.map_or_else(String::new, |it| it.to_string()),
            Self::Track => return details.track.map_or_else(String::new, |it| it.to_string()),
        };
        text.clone().unwrap_or_default()
    }

    /// Whether `text` can be typed there.
    fn takes(self, text: &str) -> bool {
        const DIGITS: usize = 4;
        let is_number = matches!(self, Self::Year | Self::Track);
        !is_number || text.len() <= DIGITS && text.bytes().all(|it| it.is_ascii_digit())
    }
}

/// What becomes of the cover once it is saved.
#[derive(Clone)]
enum Change {
    Keep,
    Remove,
    Replace(Arc<[u8]>),
}

/// The song that is corrected.
pub struct Sheet {
    path: PathBuf,
    /// As the file is called
    pub name: String,
    /// What the file says
    details: Details,
    /// Whether the file has a cover
    has_cover: bool,
    change: Change,
    /// The cover as it will be
    pub cover: Option<Arc<RenderImage>>,
    pub saving: bool,
    pub failure: Option<Failure>,
    /// Tells it from others
    mark: Arc<()>,
}

impl Sheet {
    /// Whether it will have a cover.
    pub fn is_covered(&self) -> bool {
        match self.change {
            Change::Keep => self.has_cover,
            Change::Remove => false,
            Change::Replace(_) => true,
        }
    }
}

/// Where a song is corrected.
pub struct Desk {
    pub sheet: Option<Sheet>,
    /// As in [`Field::ALL`]
    pub fields: [Entity<InputState>; 6],
    /// Whether the fields have to be filled from the file
    refills: bool,
    choosing: Option<Task<()>>,
    /// What is opened once the user has said that the changes can go
    next: Option<PathBuf>,
}

impl Desk {
    pub fn new(window: &mut Window, cx: &mut Context<SomeApp>) -> Self {
        let fields = Field::ALL.map(|field| {
            let input =
                cx.new(|cx| InputState::new(window, cx).validate(move |text, _| field.takes(text)));
            cx.subscribe(&input, |app, _, event, cx| match event {
                InputEvent::Change => {
                    if let Some(sheet) = &mut app.bench.desk.sheet {
                        sheet.failure = None;
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => app.save_details(cx),
                InputEvent::Focus | InputEvent::Blur => {}
            })
            .detach();
            input
        });
        Self {
            sheet: None,
            fields,
            refills: false,
            choosing: None,
            next: None,
        }
    }

    /// What is typed.
    fn typed(&self, cx: &App) -> Details {
        let [title, artist, album, album_artist, year, track] = &self.fields;
        let text = |input: &Entity<InputState>| {
            let text = input.read(cx).value().trim().to_owned();
            (!text.is_empty()).then_some(text)
        };
        Details {
            title: text(title),
            artist: text(artist),
            album: text(album),
            album_artist: text(album_artist),
            year: text(year)
                .and_then(|year| year.parse().ok())
                .filter(|year| *year > 0),
            track: text(track)
                .and_then(|track| track.parse().ok())
                .filter(|track| *track > 0),
        }
    }

    /// Whether there is something to save.
    pub fn is_changed(&self, cx: &App) -> bool {
        self.sheet.as_ref().is_some_and(|sheet| {
            // Until they are filled, the fields say what the last one did.
            let is_typed = !self.refills && self.typed(cx) != sheet.details;
            is_typed || !matches!(sheet.change, Change::Keep)
        })
    }

    /// The open song, if it is still the one with this `mark`.
    fn sheet_of(&mut self, mark: &Arc<()>) -> Option<&mut Sheet> {
        self.sheet
            .as_mut()
            .filter(|sheet| Arc::ptr_eq(&sheet.mark, mark))
    }
}

/// What the file at `path` says.
fn read(path: PathBuf) -> Result<Sheet, Trouble> {
    if !Tool::Details.takes(&path) {
        return Err(Trouble::Unsupported);
    }
    let read = || {
        let mut file = File::open(&path)?;
        let details = Details::read(&mut file)?;
        let cover = media::cover(&mut file)?;
        Ok((details, cover))
    };
    let (details, cover) = read().map_err(|error: media::Error| {
        log::warn!("couldn't read what a song says: {error}");
        Trouble::from(error)
    })?;
    let name = path.file_name().unwrap_or_default();
    Ok(Sheet {
        name: name.to_string_lossy().into_owned(),
        path,
        details,
        has_cover: cover.is_some(),
        change: Change::Keep,
        cover: cover
            .and_then(|cover| pictures::shown_cover(&cover))
            .map(Arc::new),
        saving: false,
        failure: None,
        mark: Arc::default(),
    })
}

/// Makes the file at `path` say `details`. What it was stays until all of the new one is there.
fn write(path: &Path, details: &Details, change: &Change) -> media::Result<()> {
    let mut file = File::open(path)?;
    let part = PartFile::bound_for(path.parent().unwrap_or(Path::new(".")))?;
    let mut options = File::options();
    let options = options.read(true).write(true).create(true).truncate(true);
    let mut out = options.open(part.path())?;
    let cover = match change {
        Change::Keep => Cover::Keep,
        Change::Remove => Cover::Remove,
        Change::Replace(picture) => Cover::Replace(picture),
    };
    media::correct(&mut file, details, cover, &mut out)?;
    out.sync_all()?;
    drop((file, out));
    replace_file(path, part.path()).map_err(|error| media::Error::Io(error.into()))
}

impl SomeApp {
    /// Opens the song at `path` to correct it. Changes to another one don't go without a question.
    pub fn open_details(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let desk = &mut self.bench.desk;
        if desk.sheet.as_ref().is_some_and(|sheet| sheet.saving) {
            return;
        }
        if desk.is_changed(cx) {
            desk.next = Some(path);
            return self.ask(Dialog::DiscardDetails);
        }
        self.read_details(path, cx);
    }

    /// Closes the song. Changes to it don't go without a question.
    pub fn put_details_away(&mut self, cx: &mut Context<Self>) {
        let desk = &mut self.bench.desk;
        if desk.sheet.as_ref().is_some_and(|sheet| sheet.saving) {
            return;
        }
        if desk.is_changed(cx) {
            desk.next = None;
            return self.ask(Dialog::DiscardDetails);
        }
        self.close_details(cx);
    }

    /// Opens the song that waits for the changes to go, or closes the one they are in.
    pub fn discard_details(&mut self, cx: &mut Context<Self>) {
        match self.bench.desk.next.take() {
            Some(path) => self.read_details(path, cx),
            None => self.close_details(cx),
        }
    }

    fn read_details(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.bench.trouble = None;
        self.bench.opening = Some(cx.spawn(async move |app, cx| {
            let sheet = away(cx, move || read(path)).await;
            let _ = app.update(cx, |app, cx| {
                app.bench.opening = None;
                match sheet {
                    Ok(sheet) => app.lay_out(sheet, cx),
                    // What is open stays.
                    Err(trouble) if app.bench.desk.sheet.is_some() => {
                        app.say(trouble.words(), cx);
                    }
                    Err(trouble) => app.bench.trouble = Some(trouble),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn lay_out(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        self.close_details(cx);
        self.bench.desk.sheet = Some(sheet);
        self.bench.desk.refills = true;
    }

    fn close_details(&mut self, cx: &mut Context<Self>) {
        let sheet = self.bench.desk.sheet.take();
        if let Some(cover) = sheet.and_then(|sheet| sheet.cover) {
            cx.drop_image(cover, None);
        }
    }

    /// Closes the song unless something of it isn't saved.
    pub fn tidy_details(&mut self, cx: &mut Context<Self>) {
        let desk = &self.bench.desk;
        let is_saving = desk.sheet.as_ref().is_some_and(|sheet| sheet.saving);
        if !is_saving && !desk.is_changed(cx) {
            self.close_details(cx);
        }
    }

    /// Writes what the file says into the fields once it was read. Called in every frame.
    pub fn follow_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let desk = &mut self.bench.desk;
        let Some(sheet) = desk.sheet.as_ref().filter(|_| desk.refills) else {
            return;
        };
        desk.refills = false;
        for (field, input) in Field::ALL.into_iter().zip(&desk.fields) {
            let text = field.of(&sheet.details);
            if *input.read(cx).value() != text {
                input.update(cx, |input, cx| input.set_value(text, window, cx));
            }
        }
    }

    /// Lets the user pick a picture for the cover.
    pub fn pick_cover(&mut self, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(texts::media_cover_choose().into()),
        });
        self.bench.desk.choosing = Some(cx.spawn(async move |app, cx| {
            if let Ok(Ok(Some(files))) = files.await
                && let Some(file) = files.into_iter().next()
            {
                let _ = app.update(cx, |app, cx| app.take_cover(file, cx));
            }
        }));
    }

    /// Whether what is at `path` is meant for the cover of the open song.
    pub fn takes_cover(&self, path: &Path) -> bool {
        self.bench.tool == Tool::Details
            && self.bench.desk.sheet.is_some()
            && form(path) == Some(local::Form::Picture)
    }

    /// Makes the picture at `path` the cover of the open song.
    pub fn take_cover(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        /// The largest file that is read, in bytes. No picture is that large.
        const LARGEST: u64 = 64 * 1024 * 1024;
        let Some(sheet) = self.bench.desk.sheet.as_ref().filter(|sheet| !sheet.saving) else {
            return;
        };
        let mark = sheet.mark.clone();
        self.bench.desk.choosing = Some(cx.spawn(async move |app, cx| {
            let cover = away(cx, move || {
                let size = path.metadata().ok()?.len();
                let picture = fs::read(&path).ok().filter(|_| size <= LARGEST)?;
                pictures::as_cover(picture)
            })
            .await;
            let _ = app.update(cx, |app, cx| {
                let sheet = app.bench.desk.sheet_of(&mark);
                let Some(sheet) = sheet.filter(|sheet| !sheet.saving) else {
                    return;
                };
                let Some((file, shown)) = cover else {
                    return app.say(texts::media_cover_failed(), cx);
                };
                sheet.failure = None;
                sheet.change = Change::Replace(file.into());
                if let Some(old) = sheet.cover.replace(Arc::new(shown)) {
                    cx.drop_image(old, None);
                }
                cx.notify();
            });
        }));
    }

    /// Saves the cover of the open song, as it will be, as a picture where the user wants it.
    pub fn save_cover(&mut self, cx: &mut Context<Self>) {
        let sheet = self.bench.desk.sheet.as_ref();
        let Some(sheet) = sheet.filter(|sheet| sheet.is_covered()) else {
            return;
        };
        let (path, change) = (sheet.path.clone(), sheet.change.clone());
        self.bench.desk.choosing = Some(cx.spawn(async move |app, cx| {
            let song = path.clone();
            let cover = away(cx, move || match change {
                Change::Replace(picture) => Ok(Some(picture)),
                _ => media::cover(&mut File::open(song)?).map(|cover| cover.map(Arc::from)),
            });
            let saved = match cover.await {
                Ok(Some(cover)) => {
                    let name = path.with_extension(pictures::ending(&cover));
                    let name = name.file_name().unwrap_or_default().to_string_lossy();
                    let folder = path.parent().unwrap_or(Path::new("."));
                    let file = app.update(cx, |_, cx| cx.prompt_for_new_path(folder, Some(&name)));
                    let Ok(file) = file else {
                        return;
                    };
                    let Ok(Ok(Some(file))) = file.await else {
                        return;
                    };
                    away(cx, move || Ok(fs::write(file, &cover)?)).await
                }
                // Somebody took it away in the meantime.
                Ok(None) => return,
                Err(error) => Err(error),
            };
            let _ = app.update(cx, |app, cx| {
                app.say(
                    match saved {
                        Ok(()) => texts::media_cover_saved(),
                        Err(error) => {
                            log::warn!("couldn't save a cover: {error}");
                            Failure::from(error).words()
                        }
                    },
                    cx,
                );
                cx.notify();
            });
        }));
    }

    /// Takes the cover off the open song.
    pub fn remove_cover(&mut self, cx: &mut Context<Self>) {
        let sheet = self.bench.desk.sheet.as_mut();
        let Some(sheet) = sheet.filter(|sheet| !sheet.saving) else {
            return;
        };
        sheet.failure = None;
        sheet.change = if sheet.has_cover {
            Change::Remove
        } else {
            Change::Keep
        };
        if let Some(old) = sheet.cover.take() {
            cx.drop_image(old, None);
        }
    }

    /// Writes what was corrected into the file.
    pub fn save_details(&mut self, cx: &mut Context<Self>) {
        let desk = &mut self.bench.desk;
        if !desk.is_changed(cx) {
            return;
        }
        let details = desk.typed(cx);
        let Some(sheet) = desk.sheet.as_mut().filter(|sheet| !sheet.saving) else {
            return;
        };
        sheet.saving = true;
        sheet.failure = None;
        let (path, change, mark) = (sheet.path.clone(), sheet.change.clone(), sheet.mark.clone());
        cx.spawn(async move |app, cx| {
            let file = path.clone();
            let result = away(cx, move || {
                write(&file, &details, &change)?;
                Ok(read(file))
            })
            .await;
            let _ = app.update(cx, |app, cx| app.finish_details(&path, &mark, result, cx));
        })
        .detach();
        cx.notify();
    }

    fn finish_details(
        &mut self,
        path: &Path,
        mark: &Arc<()>,
        result: media::Result<Result<Sheet, Trouble>>,
        cx: &mut Context<Self>,
    ) {
        let written = match result {
            Ok(written) => written,
            Err(error) => {
                log::warn!("couldn't correct a song: {error}");
                let failure = Failure::from(error);
                let shows = self.shows_bench();
                let sheet = self.bench.desk.sheet_of(mark);
                let is_seen = shows && sheet.is_some();
                if let Some(sheet) = sheet {
                    sheet.saving = false;
                    sheet.failure = Some(failure);
                }
                if !is_seen {
                    self.say(failure.words(), cx);
                }
                return cx.notify();
            }
        };
        if self.bench.desk.sheet_of(mark).is_some() {
            match written {
                Ok(sheet) => self.lay_out(sheet, cx),
                // Somebody took it away in the meantime.
                Err(_) => self.close_details(cx),
            }
        }
        pictures::forget(&picture(path), cx);
        if let Some(controls) = &mut self.controls {
            controls.tell_anew();
        }
        if self.device.is_known() {
            self.look_through_device(cx);
        }
        self.say(texts::media_details_saved(), cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::tests::{Folder, open, open_in};
    use core::prelude::v1::test;
    use std::{io::Read, os::windows::fs::OpenOptionsExt};

    fn said(path: &Path) -> Details {
        Details::read(&mut File::open(path).unwrap()).unwrap()
    }

    fn cover_of(path: &Path) -> Option<Vec<u8>> {
        media::cover(&mut File::open(path).unwrap()).unwrap()
    }

    fn write_in(field: Field, text: &str, app: &Entity<SomeApp>, cx: &mut VisualTestContext) {
        let input = app.read_with(cx, |app, _| app.bench.desk.fields[field as usize].clone());
        cx.update(|window, cx| {
            let focus = input.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        });
        cx.simulate_keystrokes("ctrl-a backspace");
        cx.simulate_input(text);
        cx.run_until_parked();
    }

    fn is_changed(app: &Entity<SomeApp>, cx: &mut VisualTestContext) -> bool {
        app.read_with(cx, |app, cx| app.bench.desk.is_changed(cx))
    }

    /// A picture of one color, `width` and `height` pixels large.
    fn a_picture(folder: &Folder, name: &str, width: u32, height: u32) -> PathBuf {
        let path = folder.0.join(name);
        let pixels = image::RgbImage::from_pixel(width, height, image::Rgb([200, 40, 90]));
        pixels.save(&path).unwrap();
        path
    }

    #[gpui_kit::test]
    fn a_song_is_corrected_where_it_is(cx: &mut TestAppContext) {
        for (file, name) in [
            ("song.mp3", "Example.mp3"),
            ("song.m4a", "Example.m4a"),
            ("song.flac", "Example.flac"),
        ] {
            let (folder, path) = Folder::with(file, name);
            let (app, cx) = open(cx);
            let before = said(&path);
            let created = path.metadata().unwrap().created().unwrap();
            open_in(Tool::Details, &path, &app, cx);
            assert!(!is_changed(&app, cx));
            write_in(Field::Title, " Another Name ", &app, cx);
            write_in(Field::Year, "19x87", &app, cx);
            write_in(Field::Track, "0", &app, cx);
            assert!(is_changed(&app, cx));
            cx.simulate_keystrokes("ctrl-s");
            cx.run_until_parked();
            assert!(!is_changed(&app, cx), "{name}");
            let expected = Details {
                title: Some("Another Name".into()),
                year: Some(1987),
                track: None,
                ..before
            };
            assert_eq!(said(&path), expected, "{name}");
            assert_eq!(path.metadata().unwrap().created().unwrap(), created);
            assert_eq!(folder.names(), [name]);
            app.read_with(cx, |app, cx| {
                assert_eq!(app.message.as_deref(), Some(texts::media_details_saved()));
                // Without the spaces.
                assert_eq!(app.bench.desk.fields[0].read(cx).value(), "Another Name");
            });
        }
    }

    #[gpui_kit::test]
    fn a_cover_is_replaced_and_removed(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("song.mp3", "Example.mp3");
        let (app, cx) = open(cx);
        open_in(Tool::Details, &path, &app, cx);
        let picture = a_picture(&folder, "cover.png", 40, 30);
        app.update(cx, |app, cx| {
            assert!(app.takes_cover(&picture) && !app.takes_cover(&path));
            app.take_cover(picture.clone(), cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| app.save_details(cx));
        cx.run_until_parked();
        assert_eq!(cover_of(&path), Some(fs::read(&picture).unwrap()));
        // What isn't a picture changes nothing.
        let wrong = folder.0.join("wrong.png");
        fs::write(&wrong, "not a picture").unwrap();
        app.update(cx, |app, cx| app.take_cover(wrong, cx));
        cx.run_until_parked();
        assert!(!is_changed(&app, cx));
        app.update(cx, |app, cx| {
            assert_eq!(app.message.as_deref(), Some(texts::media_cover_failed()));
            assert!(app.bench.desk.sheet.as_ref().unwrap().is_covered());
            app.remove_cover(cx);
            app.save_details(cx);
        });
        cx.run_until_parked();
        assert_eq!(cover_of(&path), None);
        assert!(!is_changed(&app, cx));
    }

    #[gpui_kit::test]
    fn a_cover_is_saved_as_a_picture(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("song.mp3", "Example.mp3");
        let (app, cx) = open(cx);
        open_in(Tool::Details, &path, &app, cx);
        let save = |to: &Path, cx: &mut VisualTestContext| {
            app.update(cx, |app, cx| {
                app.message = None;
                app.save_cover(cx);
            });
            cx.run_until_parked();
            cx.simulate_new_path_selection(|beside| {
                assert_eq!(beside, folder.0);
                Some(to.to_owned())
            });
            cx.run_until_parked();
            app.read_with(cx, |app, _| app.message.clone())
        };
        // One that isn't in the song yet is the one that is seen.
        let picture = a_picture(&folder, "cover.png", 40, 30);
        app.update(cx, |app, cx| app.take_cover(picture.clone(), cx));
        cx.run_until_parked();
        let to = folder.0.join("saved.png");
        let said = save(&to, cx);
        assert_eq!(said.as_deref(), Some(texts::media_cover_saved()));
        assert_eq!(fs::read(&to).unwrap(), fs::read(&picture).unwrap());
        assert_eq!(pictures::ending(&fs::read(&to).unwrap()), "png");
        // Once it is in the song, it comes from there.
        app.update(cx, |app, cx| app.save_details(cx));
        cx.run_until_parked();
        let to = folder.0.join("again.png");
        save(&to, cx);
        assert_eq!(cover_of(&path), Some(fs::read(&to).unwrap()));
        let said = save(&folder.0.join("missing").join("cover.png"), cx);
        assert_eq!(said.as_deref(), Some(Failure::Other.words()));
        // There is nothing to save without one.
        app.update(cx, |app, cx| {
            app.remove_cover(cx);
            app.save_cover(cx);
        });
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_new_path());
    }

    #[gpui_kit::test]
    fn changes_do_not_go_without_a_question(cx: &mut TestAppContext) {
        let (_folder, one) = Folder::with("song.mp3", "One.mp3");
        let (_other, two) = Folder::with("song.m4a", "Two.m4a");
        let (app, cx) = open(cx);
        let name = |cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| {
                app.bench.desk.sheet.as_ref().map(|it| it.name.clone())
            })
        };
        open_in(Tool::Details, &one, &app, cx);
        write_in(Field::Album, "Another Album", &app, cx);
        // Another tool leaves them as they are.
        app.update(cx, |app, cx| app.open_tool(Tool::Cut, cx));
        open_in(Tool::Details, &two, &app, cx);
        assert_eq!(name(cx).as_deref(), Some("One.mp3"));
        app.update(cx, |app, cx| {
            assert_eq!(app.dialog, Some(Dialog::DiscardDetails));
            app.dialog = None;
            assert!(app.bench.desk.is_changed(cx));
            app.discard_details(cx);
        });
        cx.run_until_parked();
        assert_eq!(name(cx).as_deref(), Some("Two.m4a"));
        assert!(!is_changed(&app, cx));
        // Putting it away asks as well, even after another song was asked for in vain.
        write_in(Field::Album, "Another Album", &app, cx);
        app.update(cx, |app, cx| {
            app.open_details(one.clone(), cx);
            app.dialog = None;
            app.put_media_away(cx);
            assert_eq!(app.dialog.take(), Some(Dialog::DiscardDetails));
            assert!(app.bench.desk.is_changed(cx));
            app.discard_details(cx);
        });
        cx.run_until_parked();
        assert_eq!(name(cx), None);
        open_in(Tool::Details, &two, &app, cx);
        app.update(cx, |app, cx| app.put_media_away(cx));
        assert_eq!(name(cx), None);
        open_in(Tool::Details, &two, &app, cx);
        // With nothing to lose, the tool starts anew.
        app.update(cx, |app, cx| app.open_tool(Tool::Details, cx));
        assert_eq!(name(cx), None);
    }

    #[gpui_kit::test]
    fn a_song_stays_whole_if_it_cannot_be_written(cx: &mut TestAppContext) {
        const SHARED_TO_READ: u32 = 1;
        let (folder, path) = Folder::with("song.mp3", "Example.mp3");
        let before = fs::read(&path).unwrap();
        let (app, cx) = open(cx);
        open_in(Tool::Details, &path, &app, cx);
        write_in(Field::Title, "Another Name", &app, cx);
        let mut held = File::options();
        let held = held
            .read(true)
            .share_mode(SHARED_TO_READ)
            .open(&path)
            .unwrap();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        app.read_with(cx, |app, cx| {
            let sheet = app.bench.desk.sheet.as_ref().unwrap();
            assert_eq!(sheet.failure, Some(Failure::Other));
            assert!(app.bench.desk.is_changed(cx) && !sheet.saving);
        });
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(folder.names(), ["Example.mp3"]);
        drop(held);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(said(&path).title.as_deref(), Some("Another Name"));
    }

    #[test]
    fn a_song_that_plays_can_be_replaced() {
        let (folder, path) = Folder::with("song.mp3", "Example.mp3");
        let before = fs::read(&path).unwrap();
        // As mpv has it open.
        let mut playing = File::open(&path).unwrap();
        let details = Details {
            title: Some("Another Name".into()),
            ..said(&path)
        };
        write(&path, &details, &Change::Keep).unwrap();
        assert_eq!(said(&path), details);
        assert_eq!(folder.names(), ["Example.mp3"]);
        let mut heard = Vec::new();
        playing.read_to_end(&mut heard).unwrap();
        assert!(heard == before);
    }

    #[gpui_kit::test]
    fn only_songs_are_corrected(cx: &mut TestAppContext) {
        let (_folder, path) = Folder::with("film.mp4", "Example.mp4");
        let (app, cx) = open(cx);
        open_in(Tool::Details, &path, &app, cx);
        app.read_with(cx, |app, _| {
            assert_eq!(app.bench.trouble, Some(Trouble::Unsupported));
            assert!(app.chooses_media() && !app.cuts());
        });
        let takes = |name: &str| Tool::Details.takes(Path::new(name));
        assert!(takes("a.OGG") && takes("a.aiff") && takes("a.opus") && !takes("a.mka"));
    }

    #[gpui_kit::test]
    fn what_is_dropped_goes_where_it_belongs(cx: &mut TestAppContext) {
        let (folder, path) = Folder::with("song.mp3", "Example.mp3");
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| app.open_tool(Tool::Details, cx));
        let drop = |path: &Path, cx: &mut VisualTestContext| {
            cx.run_until_parked();
            let position = point(px(700.), px(400.));
            let paths = ExternalPaths([path.to_owned()].into_iter().collect());
            cx.simulate_event(FileDropEvent::Entered { position, paths });
            cx.simulate_event(FileDropEvent::Pending { position });
            cx.run_until_parked();
            assert!(app.read_with(cx, |app, _| app.dragged.is_some()));
            cx.simulate_event(FileDropEvent::Submit { position });
            cx.run_until_parked();
            assert!(app.read_with(cx, |app, _| app.dragged.is_none()));
        };
        drop(&path, cx);
        let picture = a_picture(&folder, "cover.png", 40, 40);
        assert!(app.read_with(cx, |app, _| app.takes_cover(&picture)));
        assert!(!is_changed(&app, cx));
        drop(&picture, cx);
        assert!(is_changed(&app, cx));
        // The song that is open stays when something else can't be.
        cx.simulate_keystrokes("ctrl-s");
        drop(&folder.0.join("missing.mp3"), cx);
        app.read_with(cx, |app, _| {
            assert_eq!(app.message.as_deref(), Some(Trouble::Closed.words()));
            assert_eq!(app.bench.desk.sheet.as_ref().unwrap().name, "Example.mp3");
        });
        assert!(cover_of(&path).is_some());
    }
}
