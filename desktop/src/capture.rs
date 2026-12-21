//! Saves pictures of screens, to check the design at sizes and in states without clicking there.
//! Each argument is one picture: its file, the window's size, the theme, what to show, and how
//! far down.
//!
//! `some home.png,1280x840,dark,home+music,0 player.png,420x800,light,music-player,0`

use std::{path::PathBuf, time::Duration};

use gpui_kit::*;

use crate::{
    app::{Dialog, Page, Player, Section, SomeApp, Tab},
    theme::Mode,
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

/// Takes the pictures the arguments ask for and quits. Does nothing without arguments.
pub fn run(app: &Entity<SomeApp>, window: &mut Window, cx: &mut App) {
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
                        *app = SomeApp::new(window, cx);
                        app.mode = shot.mode;
                        for state in shot.show.split('+') {
                            show(app, state);
                        }
                    });
                });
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

fn show(app: &mut SomeApp, state: &str) {
    match state {
        "home" => app.tab = Tab::Home,
        "search" => app.tab = Tab::Search,
        "library" => app.tab = Tab::Library,
        "settings" => app.tab = Tab::Settings,
        "rail" => app.open_rail(true),
        "no-rail" => app.open_rail(false),
        "music" => app.section = Section::Music,
        "subscriptions" => app.open(Page::Subscriptions),
        "channel" => app.open(Page::Channel(1)),
        "channel-shorts" => app.pick("channel-tab", 1),
        "channel-playlists" => app.pick("channel-tab", 4),
        "collection" => app.open(Page::Collection(1)),
        "video-playlist" => app.open(Page::VideoPlaylist(1)),
        "artist" => app.open(Page::Artist(1)),
        "playlists" => app.open(Page::Playlists),
        "music-player" => app.play(Player::Music),
        "video-player" => app.play(Player::Video),
        "shorts-player" => app.play(Player::Shorts),
        "recognition" => app.ask(Dialog::Recognition),
        "quality" => app.ask(Dialog::Quality),
        "new-playlist" => app.ask(Dialog::NewPlaylist),
        "add-to-playlist" => app.ask(Dialog::AddToPlaylist),
        "clear-history" => app.ask(Dialog::ClearHistory),
        "sort" => app.open_menu = Some("sort"),
        "grid" => app.toggle("library-layout"),
        "results" => app.toggle("search-results"),
        _ => panic!("unknown screen {state}"),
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
