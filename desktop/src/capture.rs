//! Saves pictures of screens, to check the design at sizes and in states without clicking there.
//! Each argument is one picture: its file, the window's size, the theme, what to show, and how
//! far down.
//!
//! `some home.png,1280x840,dark,home+music,0 player.png,420x800,light,music-player,0`
//!
//! What starts with `real` asks YouTube: `found.png,1280x840,dark,real+find:big_buck_bunny+wait:5000,0`.
//! What it keeps goes to the folder `SOME_STORE`, if there is one, and `SOME_MEDIA` is a folder of
//! music and videos to show as those of the computer. It plays too: `video.png,1280x840,dark,real+play:aqz-KE-bpKQ+wait:5000+seek:300+wait:3000,0`

use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui_kit::*;
use some_core::{
    Saving, Store,
    library::Library,
    music::{Artist, Collection, Song},
    nearby::{self, End, Fate, Stage},
    sync::Step,
    youtube::{self, Channel, Playlist, Video},
};

use crate::{
    actions::Action,
    app::{Dialog, Kept, Page, Panel, Section, SomeApp, Tab},
    bench::{Grip, Tool, Trouble},
    language::{self, Language, texts},
    media::{Items, Media},
    microphone::Failure,
    recognition::{Match, Recognition, Recognizing},
    sample,
    settings::Settings,
    source::{About, Query, Services},
    subscriptions::State,
    theme::Mode,
    transfers::{Picked, Saved},
    ui::{Item, Select, Selection},
};

struct Shot {
    output: PathBuf,
    size: Size<Pixels>,
    mode: Mode,
    show: String,
    scroll: Pixels,
}

impl Shot {
    fn parse(argument: &str) -> Option<Self> {
        let mut parts = argument.split(',');
        let output = parts.next()?.into();
        let (width, height) = parts.next()?.split_once('x')?;
        Some(Self {
            output,
            size: size(px(width.parse().ok()?), px(height.parse().ok()?)),
            mode: if parts.next()? == "light" {
                Mode::Light
            } else {
                Mode::Dark
            },
            show: parts.next()?.into(),
            scroll: px(parts.next()?.parse().ok()?),
        })
    }
}

/// What the window opens with. The user's own data stays out of the pictures.
pub fn services() -> Services {
    if std::env::args().len() > 1 {
        sample::services()
    } else {
        Services::new()
    }
}

/// Where the media of the computer are, for the pictures.
fn media() -> Vec<PathBuf> {
    std::env::var_os("SOME_MEDIA")
        .map(PathBuf::from)
        .into_iter()
        .collect()
}

/// Where the songs and videos saved for the pictures go.
fn saved(saving: Saving) -> Option<PathBuf> {
    let name = match saving {
        Saving::Sound => "Music",
        Saving::Video => "Videos",
    };
    Some(media().first()?.join(name))
}

/// Takes the pictures the arguments ask for and quits. Does nothing without arguments.
pub fn run(app: &Entity<SomeApp>, window: &mut Window, cx: &mut App) {
    if std::env::args().nth(1).as_deref() == Some("time") {
        return time(app, window, cx);
    }
    let shots: Vec<Shot> = std::env::args()
        .skip(1)
        .map(|argument| Shot::parse(&argument).unwrap_or_else(|| panic!("can't read {argument}")))
        .collect();
    if shots.is_empty() {
        return;
    }
    cx.set_reduce_motion(true);
    let app = app.clone();
    window
        .spawn(cx, async move |cx| {
            let mut failed = false;
            for shot in shots {
                let _ = cx.update(|window, cx| {
                    window.resize(shot.size);
                    app.update(cx, |app, cx| {
                        // What YouTube itself answers, or made-up content.
                        let services = if shot.show.starts_with("real") {
                            // Nothing of the user's own is read or written.
                            let folder = std::env::var_os("SOME_STORE").map(PathBuf::from);
                            let store = |name: &str| {
                                let folder = folder.as_ref().map(|folder| folder.join(name));
                                folder.map_or_else(Store::default, Store::new)
                            };
                            let library =
                                folder.as_ref().map(|folder| folder.join("data/library.db"));
                            let library =
                                library.map_or_else(Library::passing, |file| Library::open(&file));
                            Services {
                                folders: std::env::var_os("SOME_MEDIA").map(|_| media as _),
                                saved: std::env::var_os("SOME_MEDIA").map(|_| saved as _),
                                ..Services::keeping(store("data"), store("cache"), library)
                            }
                        } else {
                            sample::services()
                        };
                        language::speak(Settings::new(&services.store).language);
                        *app = SomeApp::new(services, window, cx);
                        app.settings.theme = shot.mode;
                        if !shot.show.starts_with("real") {
                            app.speak(Language::Known("en"), window, cx);
                            sample::subscribe(app, cx);
                            sample::keep(app);
                        }
                    });
                });
                for state in shot.show.split('+') {
                    if let Some(time) = state.strip_prefix("wait:") {
                        let time: usize = time.parse().expect("milliseconds");
                        draw(time / 16, cx).await;
                        continue;
                    }
                    let presses = [
                        ("hover:", None),
                        ("click:", Some(MouseButton::Left)),
                        ("right-click:", Some(MouseButton::Right)),
                    ];
                    let mut presses = presses.into_iter();
                    if let Some((at, button)) =
                        presses.find_map(|(name, button)| Some((state.strip_prefix(name)?, button)))
                    {
                        let (x, y) = at.split_once('/').expect("a place, as 640/360");
                        let place = |at: &str| px(at.parse().expect("a number"));
                        let at = point(place(x), place(y));
                        let _ = cx.update(|window, cx| press(at, button, window, cx));
                        continue;
                    }
                    if state == "close-window" {
                        // As the user does, which ends the app.
                        let _ = cx.update(|window, _| window.remove_window());
                        return;
                    }
                    let _ = cx.update(|window, cx| {
                        app.update(cx, |app, cx| {
                            show(app, state, window, cx);
                            cx.notify();
                        });
                    });
                }
                draw(3, cx).await;
                let _ = cx.update(|_, cx| app.read(cx).scroll_all(shot.scroll));
                // Images decode and colours settle meanwhile.
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                draw(3, cx).await;
                let saved = cx.update(|window, _| -> Result<()> {
                    let image = window.render_to_image()?;
                    let drawn = window.viewport_size();
                    if drawn != shot.size {
                        eprintln!("{}: the window is {drawn:?}", shot.output.display());
                    }
                    Ok(image.save(&shot.output)?)
                });
                if !matches!(saved, Ok(Ok(()))) {
                    eprintln!("{}: {saved:?}", shot.output.display());
                    failed = true;
                }
            }
            std::process::exit(failed as i32);
        })
        .detach();
}

/// Prints how long the first frame of each screen takes, and those while it scrolls: `some time home+music results`.
fn time(app: &Entity<SomeApp>, window: &mut Window, cx: &mut App) {
    const FRAMES: usize = 60;
    let app = app.clone();
    window
        .spawn(cx, async move |cx| {
            for state in std::env::args().skip(2) {
                let _ = cx.update(|window, cx| {
                    window.resize(size(px(1536.), px(824.)));
                    app.update(cx, |app, cx| {
                        *app = SomeApp::new(sample::services(), window, cx);
                        sample::subscribe(app, cx);
                        sample::keep(app);
                        for state in state.split('+') {
                            show(app, state, window, cx);
                        }
                    });
                });
                let first = cx
                    .update(|window, cx| {
                        let start = std::time::Instant::now();
                        window.draw(cx).clear(cx);
                        start.elapsed().as_secs_f32() * 1000.
                    })
                    .unwrap_or_default();
                draw(10, cx).await;
                let mut frames = Vec::new();
                for frame in 0..FRAMES {
                    cx.background_executor()
                        .timer(Duration::from_millis(2))
                        .await;
                    let _ = cx.update(|window, cx| {
                        app.update(cx, |app, cx| {
                            app.scroll_all(px(20. * frame as f32));
                            cx.notify();
                        });
                        let start = std::time::Instant::now();
                        window.draw(cx).clear(cx);
                        frames.push(start.elapsed().as_secs_f32() * 1000.);
                    });
                }
                frames.sort_by(f32::total_cmp);
                println!(
                    "{state}: first {first:.0} ms, median {:.1} ms, slowest {:.1} ms",
                    frames[FRAMES / 2],
                    frames[FRAMES - 1]
                );
            }
            std::process::exit(0);
        })
        .detach();
}

/// Shows how recognizing a song looks in `state`.
fn rest(app: &mut SomeApp, state: Recognition) {
    app.ask(Dialog::Recognition);
    app.recognizing = Some(Recognizing::resting(state));
}

/// Opens a transfer of made-up files in `stage`, from here if it is `sending`.
fn show_transfer(app: &mut SomeApp, sending: bool, stage: Stage) {
    let transfer = sample::a_transfer(0, sending, stage);
    app.open(Page::Moving(transfer.id));
    app.transfers.state.transfers.push(transfer);
}

fn show(app: &mut SomeApp, state: &str, window: &mut Window, cx: &mut Context<SomeApp>) {
    let select =
        |select, list, items: Items| Selection::start(&Item::new(list, 1, &items).of(select));
    match state {
        "real" => {}
        "home" => app.tab = Tab::Home,
        "search" => app.tab = Tab::Search,
        "library" => app.tab = Tab::Library,
        "tools" => app.tab = Tab::Tools,
        "settings" => app.tab = Tab::Settings,
        "turkish" => app.speak(Language::Known("tr"), window, cx),
        "music" => app.section = Section::Music,
        "rail" => app.open_rail(true),
        "no-rail" => app.open_rail(false),
        "live" => app.remove_subscriptions(cx),
        "subscribe" => {
            let feed = |query| app.feeds.get(&query).about;
            if let Some(Page::Channel(channel)) = app.pages.last().cloned()
                && let Some(about) = feed(Query::Channel(channel.id, None))
                && let About::Channel(page) = about.as_ref()
            {
                app.subscribe(&page.channel, cx);
            }
        }
        "results" => app.search_for("example", window, cx),
        "searching" => {
            app.searching = true;
            app.searches = sample::searches();
        }
        "subscriptions" => app.open(Page::Subscriptions),
        "channel" => app.open(Page::Channel(sample::a_channel(1))),
        "channel-shorts" => app.pick("channel-tab", 1),
        "channel-playlists" => app.pick("channel-tab", 6),
        "collection" => app.open(Page::Collection(sample::a_collection(1))),
        "video-playlist" => app.open(Page::VideoPlaylist(sample::a_playlist(1))),
        "artist" => app.open(Page::Artist(sample::an_artist(1))),
        "playlists" => app.open(Page::Playlists),
        "saved" => app.open(Page::Saved),
        "liked-songs" => app.open(Page::Kept(Kept::LikedSongs)),
        "watch-later" => app.open(Page::Kept(Kept::WatchLater)),
        "own-playlist" => app.open(Page::Kept(sample::playlist(app, true, 0))),
        "own-songs" => app.open(Page::Kept(sample::playlist(app, false, 0))),
        "empty-playlist" => app.open(Page::Kept(sample::playlist(app, false, 2))),
        "albums" => app.pick("library-kind", 1),
        "artists" => app.pick("library-kind", 2),
        "folders" => app.pick("library-kind", 3),
        "video-grid" => app.toggle_grid(&crate::screens::library::DEVICE_VIDEOS),
        "select-songs" => {
            app.selection = select(Select::DeviceSongs, "device-song", sample::device_songs(18))
        }
        "select-videos" => {
            app.selection = select(
                Select::DeviceVideos,
                "device-video",
                sample::device_videos(18),
            )
        }
        "music-player" => app.play_all(&sample::songs(20), false, cx),
        "video-player" => app.play_video(sample::a_video(1), cx),
        "shorts-player" => app.play_short(&Item::new("short", 0, &sample::shorts(16)), cx),
        "paused" => app.toggle_play(cx),
        "queue" => app.queue_open = true,
        "play-song" => app.play_songs(&sample::songs(24), 2, None, cx),
        "open-player" => app.open_player(),
        "next" => app.skip(true, cx),
        "previous" => app.skip(false, cx),
        "shuffle" => app.shuffle_queue(cx),
        "repeat" => app.turn_repeat(cx),
        "deck" => {
            let queue = &app.deck.queue;
            eprintln!(
                "{:?} {}/{} {:?} {:?} of {:.0} s, playing: {}",
                app.playing_song(),
                queue.at() + 1,
                queue.len(),
                app.deck.phase,
                app.deck.status,
                app.deck.length(),
                app.playing,
            );
        }
        "options" => app.panel = Some(Panel::Options),
        "speed" => app.panel = Some(Panel::Speed),
        "quality" => app.panel = Some(Panel::Quality),
        "audio" => app.panel = Some(Panel::Audio),
        "subtitles" => app.panel = Some(Panel::Subtitles),
        "close-player" => app.close_player(),
        "live-edge" => app.go_live(cx),
        "status" => eprintln!(
            "{}: {:?} {:?} of {:.0} s, {:?}, at {:.1} Mbit/s, {} more",
            app.film.video.id,
            app.film.phase,
            app.film.status,
            app.film.length(),
            app.film.playing_quality().map(|quality| quality.name()),
            app.rate / 1e6,
            app.film.rest.len(),
        ),
        "chapters" => app.panel = Some(Panel::Chapters),
        "skipped" => {
            app.film.skipped = Some(some_core::sponsorblock::Skip {
                start: 10.,
                end: 20.,
                kind: some_core::sponsorblock::Kind::Sponsor,
            })
        }
        // In the window, which has the picture's size.
        "full" => (app.full, app.full_screen) = (true, true),
        // As the user does it, which gives the picture the screen's size.
        "full-screen" => app.full = true,
        "rest-pointer" => app.film.rest_pointer(),
        "fill" => app.fill_window(true, cx),
        "now" => {
            app.play_songs(&sample::songs(20), 0, Some(sample::a_collection(1)), cx);
            app.open_player();
        }
        "no-queue" => app.queue_open = false,
        "new-playlist" => {
            let dialog = Dialog::NewPlaylist { videos: false };
            app.ask_name(dialog, Items::default(), "".into(), window, cx);
        }
        "rename-playlist" => {
            let dialog = Dialog::RenamePlaylist(sample::playlist(app, false, 0));
            app.ask_name(dialog, Items::default(), "Example mix".into(), window, cx);
        }
        "add-to-playlist" => app.ask_about(Dialog::AddToPlaylist, sample::songs(2)),
        "unsubscribe" => app.ask_about(Dialog::Unsubscribe, sample::channels(1)),
        "like" => app.act(Action::Like, playing(app), cx),
        "later" => app.act(Action::Later, playing(app), cx),
        "save-music" => app.act(Action::AsMusic, playing(app), cx),
        "save-video" => app.act(Action::AsVideo, playing(app), cx),
        "ask-quality" => app.set(|settings| settings.asks_quality = true),
        "save-videos" => app.act(Action::AsVideo, sample::videos(4), cx),
        "downloads" => {
            app.show_downloads(&sample::songs(4));
            app.show_downloads(&sample::videos(4));
        }
        "refresh" => app.refresh(cx),
        "progress" => app.subscriptions.state = State::Loading(Some(0.42)),
        "remove-subscriptions" => app.ask(Dialog::RemoveSubscriptions),
        "recognize" => app.recognize(cx),
        "listening" => rest(app, Recognition::Listening),
        "identifying" => rest(app, Recognition::Identifying),
        "found" => {
            let found = Match::Found(Box::new(sample::a_song(0)));
            rest(app, Recognition::Found(sample::recognized(), found))
        }
        "unknown" => rest(app, Recognition::Unknown),
        "transfer" => {
            app.tab = Tab::Tools;
            app.open(Page::Transfer);
            app.transfers.name = "Example computer".into();
            let state = &mut app.transfers.state;
            state.visible = true;
            state.addresses = vec![[192, 0, 2, 20].into()];
            state.port = 53317;
        }
        "picked-files" => app.open(Page::PickedFiles),
        "add-files" => app.ask(Dialog::AddFiles),
        "write-text" => app.write_text(None, window, cx),
        "dragging" => {
            let paths = ExternalPaths([PathBuf::from("Example.png")].into_iter().collect());
            app.dragged = Some(Rc::new(paths));
        }
        "cut" => app.open_tool(Tool::Cut, cx),
        "take-sound" => app.open_tool(Tool::Sound, cx),
        "remove-sound" => app.open_tool(Tool::Silent, cx),
        "song-details" => app.open_tool(Tool::Details, cx),
        "remove-cover" => app.remove_cover(cx),
        "discard" => app.ask(Dialog::DiscardDetails),
        "update" => app.hear(Ok(Some(sample::an_update())), false, cx),
        "no-update" => app.hear(Ok(None), true, cx),
        "report" => app.ask(Dialog::Report),
        "play-preview" => app.toggle_preview(cx),
        "make" => app.make(cx),
        "stop-making" => app.stop_making(),
        "damaged" => app.bench.trouble = Some(Trouble::Damaged),
        "sync" => app.sync.state = sample::synced(),
        "sync-unpair" => {
            app.sync.state = sample::synced();
            app.ask_to_unpair(app.sync.state.devices[0].clone());
        }
        "sync-search" => app.sync.state = sample::adding(0, None),
        "sync-found" => app.sync.state = sample::adding(2, None),
        "sync-asking" => app.sync.state = sample::adding(2, Some(Step::Asking)),
        "sync-code" => app.sync.state = sample::adding(2, Some(Step::Compare("482 915".into()))),
        "sync-waiting" => app.sync.state = sample::adding(2, Some(Step::Waiting)),
        "sync-failed" => app.sync.state = sample::adding(2, Some(Step::Failed)),
        "sync-old" => app.sync.state = sample::adding(2, Some(Step::Old { here: false })),
        // Another device wants to be added.
        "sync-asked" => {
            let state = sample::adding(0, Some(Step::Compare("482 915".into())));
            app.sync.state = state;
            app.sync.state.adding = false;
            if let Some(pairing) = &mut app.sync.state.pairing {
                pairing.asked_there = true;
            }
        }
        "nearby-failed" => app.transfers.failed = true,
        "offline" => app.transfers.state.offline = true,
        "refreshing" => app.transfers.state.refreshing = true,
        "asking" => show_transfer(app, true, Stage::Asking),
        "sending" => show_transfer(app, true, Stage::Moving),
        "receiving" => show_transfer(app, false, Stage::Moving),
        "received" => {
            let done = Stage::Ended(End::Done);
            show_transfer(app, false, done);
            let saved = Saved {
                path: "C:/Example/file".into(),
                section: None,
            };
            let id = sample::a_transfer(0, false, done).id;
            app.transfers.save(id, 0, saved);
        }
        // Some of what was sent didn't arrive.
        "partly-sent" => {
            show_transfer(app, true, Stage::Ended(End::Done));
            let files = &mut app.transfers.state.transfers[0].files;
            files[1].fate = Fate::Failed(nearby::Failure::Untaken);
            files[2].fate = Fate::Unwanted;
        }
        "transfer-details" => app.toggle(crate::screens::transfer::DETAILS),
        "stop-transfer" => app.ask(Dialog::StopTransfer(0)),
        "why-failed" => app.ask(Dialog::WhyFailed(nearby::Failure::Untaken)),
        "open-received" => app.ask(Dialog::OpenReceived { id: 100, index: 0 }),
        // Two that go on without being looked at.
        "moving-along" => {
            let transfers = [Stage::Asking, Stage::Moving].into_iter().enumerate();
            let transfer = |(index, stage)| sample::a_transfer(index, true, stage);
            let state = &mut app.transfers.state;
            state.transfers.extend(transfers.map(transfer));
        }
        "no-room" => app.transfers.room = Some(1_200_000),
        "receiving-elsewhere" => {
            app.say_of_transfer(texts::transfer_receiving("Example phone"), 100, cx);
        }
        "no-microphone" => rest(app, Recognition::Unheard(Failure::Missing)),
        "forbidden" => rest(app, Recognition::Unheard(Failure::Forbidden)),
        _ => match state.split_once(':') {
            Some(("devices", count)) => {
                app.transfers.state.devices = sample::devices(count.parse().expect("a number"));
            }
            Some(("picked", count)) => {
                app.add_files(sample::picked(count.parse().expect("a number")));
            }
            Some(("offer", count)) => {
                let offer = sample::an_offer(count.parse().expect("a number"));
                app.transfers.state.offer = Some(offer);
            }
            // One that was taken back.
            Some(("offer-gone", count)) => {
                let offer = sample::an_offer(count.parse().expect("a number"));
                app.transfers.taken_back = Some(offer);
            }
            // A text to send, with _ for spaces.
            Some(("text", text)) => app.add_files(vec![Picked::text(text.replace('_', " "))]),
            // A text that came, the same.
            Some(("message", text)) => {
                let text = sample::a_text(&text.replace('_', " "));
                app.transfers.state.texts.push(text);
            }
            // How what was sent ended.
            Some(("ended", end)) => {
                let end = match end {
                    "done" => End::Done,
                    "refused" => End::Refused,
                    "busy" => End::Busy,
                    "unreachable" => End::Unreachable,
                    _ => End::Lost,
                };
                show_transfer(app, true, Stage::Ended(end));
            }
            // A file in the folder `SOME_MEDIA`, with _ for spaces, in the open tool.
            Some(("open-media", file)) => {
                let folder = media().into_iter().next().expect("SOME_MEDIA");
                app.open_media(folder.join(file.replace('_', " ")), cx);
            }
            // The part that is kept, as 12.5/40.
            Some(("part", part)) => {
                let (from, until) = part.split_once('/').expect("two times");
                for (grip, second) in [(Grip::End, until), (Grip::Start, from)] {
                    app.seek_preview(number(second));
                    app.cut_here(grip);
                }
            }
            // Holds an end of the part, as if it was dragged.
            Some(("hold", end)) => {
                let grip = if end == "start" {
                    Grip::Start
                } else {
                    Grip::End
                };
                app.grab(grip, 0.);
            }
            Some(("menu", menu)) => app.open_menu = Some(menu.to_owned().leak()),
            Some(("filter", filter)) => {
                let filter = filter.parse().expect("a filter's number");
                for group in crate::screens::search::FILTERS {
                    app.pick(group, filter);
                }
            }
            // What is asked of YouTube, with _ for spaces.
            Some(("find", words)) => app.search_for(words.replace('_', " "), window, cx),
            Some(("type", words)) => {
                app.searching = true;
                app.search.update(cx, |search, cx| {
                    search.set_value(words.replace('_', " "), window, cx)
                });
                app.suggest(cx);
            }
            Some(("play", id)) => app.play_video(a_video(id), cx),
            Some(("play-song", id)) => app.play_song(a_song(id), cx),
            Some(("play-list", id)) => app.play_list(&Media::Music(a_list(id)), false, cx),
            Some(("shuffle-list", id)) => app.play_list(&Media::Music(a_list(id)), true, cx),
            Some(("play-videos", id)) => app.play_list(&Media::Videos(videos(id)), false, cx),
            Some(("shuffle-videos", id)) => app.play_list(&Media::Videos(videos(id)), true, cx),
            Some(("open-channel", id)) => app.open(Page::Channel(Channel {
                id: id.into(),
                ..Channel::default()
            })),
            // Asks before it deletes the files of the songs and the videos that start like this.
            Some(("delete-files", words)) => {
                let words = words.replace('_', " ");
                let files = [&app.device.songs, &app.device.videos];
                let files = files.iter().flat_map(|files| files.iter());
                let files = files.filter(|file| file.title().starts_with(&words));
                app.ask_about(Dialog::DeleteFiles, Items::new(files.cloned().collect()));
            }
            // The path of a file of subscriptions, with / between its folders.
            Some(("import", file)) => app.read_subscriptions(file.into(), cx),
            Some(("open-list", id)) => app.open(Page::Collection(a_list(id))),
            Some(("open-artist", id)) => app.open(Page::Artist(Artist {
                id: id.into(),
                name: String::new(),
                details: None,
                picture: None,
            })),
            Some(("mood", place)) => app.pick("mood-filter", number(place)),
            // What the buttons on an artist's page play.
            Some(("play-artist", which)) => {
                let Some(Page::Artist(artist)) = app.pages.last() else {
                    return;
                };
                let feed = app.feeds.get(&Query::Artist(artist.id.clone()));
                if let Some(About::Artist(page)) = feed.about.as_deref() {
                    let watch = match which {
                        "mix" => &page.mix,
                        _ => &page.shuffle,
                    };
                    app.play_watch(watch.clone().expect("a button"), cx);
                }
            }
            Some(("open-playlist", id)) => app.open(Page::VideoPlaylist(videos(id))),
            // One of the lists of the open channel, by its place among all there are.
            Some(("list", place)) => {
                if let Some(Page::Channel(channel)) = app.pages.last() {
                    let tab = youtube::Tab::ALL[number::<usize>(place)];
                    app.channel_tabs.insert(channel.id.clone(), tab);
                }
            }
            Some(("next-list", id)) => {
                let list = Items::new(vec![Media::Music(a_list(id))]);
                app.enqueue(list, true, cx);
            }
            Some(("go-to-song", place)) => app.go_to_song(number(place), cx),
            Some(("seek-song", second)) => app.seek_song(number(second), cx),
            // Shorts, with / between their ids.
            Some(("play-shorts", ids)) => {
                let shorts = ids.split('/').map(|id| Media::Video(a_video(id)));
                app.play_short(&Item::new("short", 0, &Items::new(shorts.collect())), cx);
            }
            Some(("turn", step)) => app.turn_short(number(step), cx),
            Some(("seek", second)) => app.seek(number(second), cx),
            Some(("drag", percent)) => app.film.scrub = Some(number(percent)),
            Some(("set-speed", speed)) => app.pick_speed(number(speed)),
            Some(("set-quality", index)) => app.pick_quality(Some(number(index)), cx),
            Some(("set-sound", index)) => app.pick_sound(number(index), cx),
            Some(("set-subtitles", index)) => app.pick_subtitles(Some(number(index)), cx),
            Some(("scroll", distance)) => app.scroll_all(px(distance.parse().expect("a distance"))),
            _ => panic!("unknown screen {state}"),
        },
    }
}

fn number<T: std::str::FromStr>(words: &str) -> T {
    let number = words.parse().ok();
    number.unwrap_or_else(|| panic!("{words} isn't a number"))
}

/// Moves the pointer to `position`, and presses what is there if it is with a `button`.
fn press(position: Point<Pixels>, button: Option<MouseButton>, window: &mut Window, cx: &mut App) {
    let modifiers = Modifiers::default();
    let moved = MouseMoveEvent {
        position,
        pressed_button: None,
        modifiers,
    };
    window.dispatch_event(PlatformInput::MouseMove(moved), cx);
    let Some(button) = button else {
        return;
    };
    let down = MouseDownEvent {
        button,
        position,
        modifiers,
        click_count: 1,
        first_mouse: false,
    };
    let up = MouseUpEvent {
        button,
        position,
        modifiers,
        click_count: 1,
    };
    window.dispatch_event(PlatformInput::MouseDown(down), cx);
    window.dispatch_event(PlatformInput::MouseUp(up), cx);
}

/// The song or the video that plays.
fn playing(app: &SomeApp) -> Items {
    if app.has_film() {
        app.film.media_items()
    } else {
        app.deck.items()
    }
}

/// A video that is only known by its id, as from a link.
fn a_video(id: &str) -> Video {
    Video {
        id: id.into(),
        thumbnail: Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
        ..Video::default()
    }
}

/// A song and a list that are only known by their ids too.
fn a_song(id: &str) -> Song {
    Song {
        id: id.into(),
        title: id.into(),
        artists: Vec::new(),
        album: None,
        cover: Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
        seconds: None,
        file: None,
    }
}

fn a_list(id: &str) -> Collection {
    Collection {
        id: id.into(),
        title: id.into(),
        details: None,
        cover: None,
        artists: Vec::new(),
    }
}

fn videos(id: &str) -> Playlist {
    Playlist {
        id: id.into(),
        title: id.into(),
        ..Playlist::default()
    }
}

/// Draws `frames` frames itself, as a covered window is sent none.
async fn draw(frames: usize, cx: &mut AsyncWindowContext) {
    for _ in 0..frames {
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
        let _ = cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
}
