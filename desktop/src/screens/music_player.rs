use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};

use super::video_player::live_button;
use crate::{
    actions::Action,
    app::{Page, Player, SomeApp},
    dimens::*,
    film::STEP,
    media::{Items, Media, artists},
    sample,
    ui::*,
    words,
};

/// What the mini player and the bar say about what plays.
struct Playing {
    video: bool,
    picture: Option<String>,
    /// What a song's shape goes by.
    id: String,
    title: SharedString,
    details: SharedString,
    /// How far it is, in percent
    at: f32,
    /// How far it is and how long, in seconds
    time: f64,
    length: f64,
}

impl Playing {
    fn of(app: &SomeApp, cx: &App) -> Self {
        let video = match app.player {
            Some(Player::Video | Player::Shorts) => Some(&app.film.video),
            _ => None,
        };
        if let Some(video) = video {
            return Self {
                video: true,
                picture: video.thumbnail.clone(),
                id: video.id.clone(),
                title: video.title.clone().into(),
                details: video.channel.clone().unwrap_or_default().into(),
                at: app.film.at(),
                time: app.film.time(),
                length: app.film.length(),
            };
        }
        let song = app.song();
        let length = song.and_then(|song| song.seconds).unwrap_or(0) as f64;
        let at = position(&app.music_position, cx);
        Self {
            video: false,
            picture: song.and_then(|song| song.cover.clone()),
            id: song.map(|song| song.id.clone()).unwrap_or_default(),
            title: song
                .map(|song| song.title.clone())
                .unwrap_or_default()
                .into(),
            details: song.map(artists).unwrap_or_default(),
            at,
            time: f64::from(at) / 100. * length,
            length,
        }
    }

    /// A video's picture `height` dp high, or a song's cover in its shape.
    fn art(&self, height: f32) -> Div {
        let picture = self.picture.as_deref();
        if self.video {
            cover(picture, 12.)
                .w(rem((height * 16. / 9.).floor()))
                .h(rem(height))
        } else {
            avatar(picture, &self.id, height)
        }
    }
}

/// What is playing on a phone's layout, floating over the page. A click opens its player.
pub fn mini(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let ink = ColorRole::ON_PRIMARY_CONTAINER;
    let playing = Playing::of(app, cx);
    let details = column()
        .flex_1()
        .min_w_0()
        .child(line(TypeRole::TitleSmall, ink, playing.title.clone()))
        .child(line(TypeRole::BodyMedium, ink, playing.details.clone()).opacity(0.8));
    row()
        .absolute()
        .bottom(rem(ITEM_GAP))
        .left_0()
        .right_0()
        .px(rem(16.))
        .justify_center()
        .child(
            row()
                .relative()
                .block_mouse_except_scroll()
                .w_full()
                .max_w(rem(LIST_MAX_WIDTH))
                .h(rem(64.))
                .p(rem(8.))
                .gap(rem(12.))
                .rounded_full()
                .shadow_lg()
                .bg(color(ColorRole::PRIMARY_CONTAINER))
                .child(tap(
                    "mini-player",
                    "Now playing",
                    all(32.),
                    ui.act(|app, _, _| app.toggle_player()),
                ))
                .child(playing.art(48.))
                .child(details)
                .child(actions().child(play_ring(app, ui, playing.at / 100.))),
        )
}

/// The play button inside the progress of what plays.
fn play_ring(app: &SomeApp, ui: &Ui, progress: f32) -> Div {
    let (symbol, label) = play_symbol(app);
    const RING: f32 = 48.;
    const BUTTON: f32 = 36.;
    div()
        .relative()
        .size(rem(RING))
        .child(wavy_ring(progress, app.playing).absolute().inset_0())
        .child(
            row().absolute().inset_0().justify_center().child(
                row()
                    .relative()
                    .size(rem(BUTTON))
                    .justify_center()
                    .rounded_full()
                    .bg(color(ColorRole::PRIMARY))
                    .child(glyph(filled(symbol), 20., ColorRole::ON_PRIMARY))
                    .child(tap(
                        "mini-play",
                        label,
                        all(BUTTON / 2.),
                        ui.act(|app, _, cx| app.toggle_play(cx)),
                    )),
            ),
        )
}

/// How far what plays is, as an arc that is wavy while it plays, on a thin track.
fn wavy_ring(progress: f32, playing: bool) -> Canvas<()> {
    const STROKE: f32 = 3.;
    /// The room around the arc, in turns.
    const GAP: f32 = 0.04;
    const WAVES: f32 = 11.;
    let ink = color(ColorRole::PRIMARY);
    let track = translucent(ColorRole::ON_PRIMARY_CONTAINER, 0.3);
    let height = if playing { 1.1 } else { 0. };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let centre = bounds.center();
            let radius = f32::from(bounds.size.width) / 2. - STROKE / 2. - 1.1;
            let mut arc = |from: f32, to: f32, height: f32, ink: Rgba| {
                const STEPS: usize = 120;
                let mut path = PathBuilder::stroke(px(STROKE));
                for step in 0..=STEPS {
                    let turn = from + (to - from) * step as f32 / STEPS as f32;
                    let angle = (turn - 0.25) * std::f32::consts::TAU;
                    let far = radius + height * (turn * WAVES * std::f32::consts::TAU).sin();
                    let at = centre + point(px(far * angle.cos()), px(far * angle.sin()));
                    if step == 0 {
                        path.move_to(at);
                    } else {
                        path.line_to(at);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            };
            if progress + GAP < 1. - GAP {
                arc(progress + GAP, 1. - GAP, 0., track);
            }
            if progress > 0. {
                arc(0., progress, height, ink);
            }
        },
    )
}

pub fn play_symbol(app: &SomeApp) -> (&'static str, &'static str) {
    if app.playing {
        ("pause", "Pause")
    } else {
        ("play_arrow", "Play")
    }
}

/// The room of the queue's handle at the bottom of the player.
const QUEUE_PEEK: f32 = 56.;
const TOP_BAR: f32 = 64.;

/// What is playing and its controls, along the foot of a wide window.
pub fn bar(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let playing = Playing::of(app, cx);
    let video = playing.video;
    let (at, elapsed, length) = (playing.at, playing.time, playing.length);
    // The controls are in the middle, with the time under them, where there is room for it.
    let roomy = ui.width >= SIDE_PANE_FITS;
    let ink = ColorRole::ON_SURFACE;
    let about = row()
        .relative()
        .min_w_0()
        .p(rem(4.))
        .pr(rem(16.))
        .gap(rem(12.))
        .child(playing.art(56.))
        .child(
            column()
                .min_w_0()
                .child(line(TypeRole::TitleSmall, ink, playing.title))
                .child(line(
                    TypeRole::BodySmall,
                    ColorRole::ON_SURFACE_VARIANT,
                    playing.details,
                )),
        )
        .child(tap(
            "mini-player",
            "Now playing",
            all(COVER_CORNER),
            ui.act(|app, _, _| app.toggle_player()),
        ));
    let tipped = |id: &'static str, label: &'static str, button: IconButton| tip(button, id, label);
    let toggle = |id: &'static str, symbol: &'static str, label: &'static str| {
        let button = IconButton::new(id, icon(symbol), label)
            .toggle(true)
            .selected(app.is_on(id))
            .on_click(ui.act(move |app, _, _| app.toggle(id)));
        tipped(id, label, button)
    };
    let skip = |id: &'static str, symbol: &'static str, label: &'static str| {
        let button = IconButton::new(id, filled(symbol), label)
            .on_click(ui.act(move |app, _, _| app.skip(id == "next")));
        tipped(id, label, button)
    };
    // A video goes back and forward by a little, as in its player.
    let step = |id: &'static str, symbol: &'static str, label: &'static str, seconds: f64| {
        let button = IconButton::new(id, icon(symbol), label)
            .on_click(ui.act(move |app, _, cx| app.step(seconds, cx)));
        tipped(id, label, button)
    };
    let (before, after) = if video {
        (
            step("replay", "replay_10", "Back 10 seconds", -STEP),
            step("forward", "forward_10", "Forward 10 seconds", STEP),
        )
    } else {
        (
            skip("previous", "skip_previous", "Previous"),
            skip("next", "skip_next", "Next"),
        )
    };
    let (symbol, label) = play_symbol(app);
    let play = div().debug_selector(|| "mini-play".into()).child(
        IconButton::new("play", filled(symbol), label)
            .variant(IconButtonVariant::Filled)
            .width(IconButtonWidth::Wide)
            .on_click(ui.act(|app, _, cx| app.toggle_play(cx))),
    );
    let controls = row()
        .flex_shrink_0()
        .gap(rem(4.))
        .when(roomy && !video, |controls| {
            controls.child(toggle("shuffle-queue", "shuffle", "Shuffle"))
        })
        .child(before)
        .child(play)
        .child(after)
        .when(roomy && !video, |controls| {
            controls.child(toggle("repeat", "repeat", "Repeat all"))
        });
    let slider = if video {
        &app.video_position
    } else {
        &app.music_position
    };
    let track = color(ColorRole::OUTLINE_VARIANT).into();
    let queue = (!video).then(|| {
        let button = IconButton::new("show-queue", icon("queue_music"), "Up next")
            .toggle(true)
            .selected(app.queue_open)
            .on_click(ui.act(|app, _, _| app.queue_open = !app.queue_open));
        tipped("show-queue", "Up next", button)
    });
    let (symbol, label) = if app.player_open {
        ("keyboard_arrow_down", "Minimize player")
    } else {
        ("keyboard_arrow_up", "Open player")
    };
    let open = IconButton::new("open-player", icon(symbol), label)
        .on_click(ui.act(|app, _, _| app.toggle_player()));
    let end = row()
        .flex_shrink_0()
        .gap(rem(4.))
        .children(queue)
        .when(!video, |end| end.child(song_options(app, ui)))
        .child(tipped("open-player", label, open));
    let bar = row()
        .relative()
        .w_full()
        .h(rem(PLAYER_BAR))
        .flex_shrink_0()
        .px(rem(16.))
        .gap(rem(16.));
    if !roomy {
        return bar
            .pt(rem(12.))
            .child(row().flex_1().min_w_0().child(about))
            .child(controls)
            .child(end)
            .child(
                row()
                    .absolute()
                    .top(rem(-4.))
                    .left(rem(16.))
                    .right(rem(16.))
                    .child(seek_bar(slider, at, [0.], None, track)),
            );
    }
    let time = |time: String| {
        text(TypeRole::LabelMedium, ColorRole::ON_SURFACE_VARIANT, time)
            .w(rem(40.))
            .flex_shrink_0()
    };
    bar.child(
        row()
            .flex_1()
            .min_w_0()
            .gap(rem(4.))
            .child(about)
            .when(!video, |start| start.child(like_button(app, ui))),
    )
    .child(
        column()
            .w(relative(0.4))
            .max_w(rem(600.))
            .items_center()
            .child(controls)
            .child(
                row()
                    .w_full()
                    .gap(rem(8.))
                    .child(time(words::length(elapsed as u64)).text_right())
                    .child(seek_bar(slider, at, [0.], None, track))
                    .child(if video && app.film.is_live() {
                        live_button(app, ui, color(ColorRole::ON_SURFACE).into())
                    } else {
                        time(words::length(length.round() as u64))
                    }),
            ),
    )
    .child(row().flex_1().min_w_0().justify_end().child(end))
}

/// The playing song large over the page of a wide window. Its controls stay in the bar under it.
pub fn now_playing(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let side = (ui.height - PAGE_BAR - 136.)
        .min(ui.width - 96.)
        .clamp(120., 560.);
    let shut = IconButton::new("collapse", icon("keyboard_arrow_down"), "Minimize player")
        .on_click(ui.act(|app, _, _| app.close_player()));
    let playing = Playing::of(app, cx);
    let page = app.queue.get(app.song).and_then(Media::artist);
    let artist = row().justify_center().child(
        div()
            .relative()
            .px(rem(12.))
            .py(rem(4.))
            .child(text(
                TypeRole::TitleMedium,
                ColorRole::ON_SURFACE_VARIANT,
                playing.details,
            ))
            .children(
                page.map(|page| tap("playing-artist", "Go to artist", all(16.), ui.open(page))),
            ),
    );
    div()
        .relative()
        .size_full()
        .bg(color(ColorRole::SURFACE))
        .child(backdrop(song_picture(app), ui.width, ui.height))
        .child(
            column()
                .relative()
                .size_full()
                .child(
                    row()
                        .w_full()
                        .h(rem(PAGE_BAR))
                        .flex_shrink_0()
                        .px(rem(16.))
                        .child(tip(shut, "collapse", "Minimize player"))
                        .child(row().flex_1().min_w_0().justify_center().child(source(ui)))
                        // As wide as the button, which keeps the middle in the middle.
                        .child(div().w(rem(40.))),
                )
                .child(
                    column()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .items_center()
                        .justify_center()
                        .px(rem(24.))
                        .pb(rem(16.))
                        .child(song_cover(app, side))
                        .child(
                            line(
                                TypeRole::HeadlineMedium,
                                ColorRole::ON_SURFACE,
                                playing.title,
                            )
                            .pt(rem(16.))
                            .text_center(),
                        )
                        .child(artist),
                ),
        )
}

/// The full-window player of a phone's layout, over a blurred cover.
pub fn player(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    /// The height from which the cover has room above the controls.
    const TALL: f32 = 600.;
    let stage = if ui.height < TALL {
        short_stage(app, ui, cx)
    } else {
        stacked(app, ui, cx)
    };
    div()
        .relative()
        .size_full()
        .bg(color(ColorRole::SURFACE))
        .child(backdrop(song_picture(app), ui.width, ui.height))
        .child(
            column()
                .relative()
                .size_full()
                .pt(rem(TITLE_BAR))
                .pb(rem(QUEUE_PEEK))
                .child(top_bar(app, ui))
                .child(stage),
        )
        .child(queue(app, ui, window, cx))
}

/// What can be done with the playing song.
fn song_options(app: &SomeApp, ui: &Ui) -> MenuPopup {
    let item = |action: Action| {
        MaterialMenuItem::new(action.label())
            .leading(menu_icon(icon(action.symbol())))
            .on_click(ui.act(move |app, _, cx| {
                let song = app.queue.get(app.song).cloned();
                app.act(action, Items::new(song.into_iter().collect()), cx);
            }))
    };
    let artist = app.queue.get(app.song).and_then(Media::artist);
    let artist = artist.map(|page| {
        MaterialMenuItem::new(format!("Go to {}", page.name()))
            .leading(menu_icon(icon("person")))
            .on_click(ui.act(move |app, _, _| {
                app.open_menu = None;
                app.open(page.clone());
            }))
    });
    menu_button(
        ui,
        "player-options",
        icon("more_vert"),
        "Options",
        app.open_menu == Some("player-options"),
        [Action::Like, Action::Add, Action::AsMusic, Action::AsVideo]
            .map(item)
            .into_iter()
            .chain(artist)
            .chain([item(Action::Share)]),
    )
}

/// The list the song is played from, which it opens.
fn source(ui: &Ui) -> Div {
    column()
        .relative()
        .items_center()
        .px(rem(16.))
        .py(rem(4.))
        .child(tap(
            "source",
            "Open source collection",
            all(16.),
            ui.open(Page::Collection(sample::a_collection(1))),
        ))
        .child(text(
            TypeRole::LabelMedium,
            ColorRole::ON_SURFACE_VARIANT,
            "Playing from",
        ))
        .child(
            row()
                .gap(rem(4.))
                .child(text(
                    TypeRole::TitleSmall,
                    ColorRole::ON_SURFACE,
                    sample::collection(1),
                ))
                .child(glyph(
                    icon("keyboard_arrow_right"),
                    18.,
                    ColorRole::ON_SURFACE,
                )),
        )
}

fn top_bar(app: &SomeApp, ui: &Ui) -> Div {
    row()
        .w_full()
        .h(rem(TOP_BAR))
        .flex_shrink_0()
        .px(rem(16.))
        .child(
            IconButton::new("collapse", icon("keyboard_arrow_down"), "Minimize player")
                .on_click(ui.act(|app, _, _| app.player_open = false)),
        )
        .child(row().flex_1().min_w_0().justify_center().child(source(ui)))
        .child(song_options(app, ui))
}

fn song_picture(app: &SomeApp) -> Option<&str> {
    app.queue.get(app.song).and_then(Media::picture)
}

/// The cover, which draws back while the song is paused.
fn song_cover(app: &SomeApp, side: f32) -> Div {
    let drawn = if app.playing { side } else { side * 0.88 };
    row()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .child(cover(song_picture(app), CONTAINER_CORNER).size(rem(drawn)))
}

fn stacked(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    /// The room the like button, the title, the seek bar, and the transport controls take.
    const DETAILS: f32 = 300.;
    let side = (ui.height - TITLE_BAR - TOP_BAR - DETAILS - QUEUE_PEEK - 40.)
        .min(ui.width - 48.)
        .clamp(96., 500.);
    let playing = Playing::of(app, cx);
    column()
        .w_full()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(rem(16.))
        .px(rem(24.))
        .child(song_cover(app, side))
        .child(
            column()
                .w_full()
                .max_w(rem(500.))
                .items_center()
                .gap(rem(16.))
                .child(
                    column()
                        .w_full()
                        .items_center()
                        .child(like_button(app, ui))
                        .child(
                            line(
                                TypeRole::HeadlineSmall,
                                ColorRole::ON_SURFACE,
                                playing.title,
                            )
                            .text_center(),
                        )
                        .child(
                            line(
                                TypeRole::TitleMedium,
                                ColorRole::ON_SURFACE_VARIANT,
                                playing.details,
                            )
                            .text_center(),
                        ),
                )
                .child(seek(app))
                .child(transport(app, ui, false)),
        )
}

/// The player in a window too short for a cover above the controls: a small one beside the title.
fn short_stage(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let side = (ui.height - TITLE_BAR - TOP_BAR - QUEUE_PEEK - 180.)
        .min(ui.width * 0.26)
        .clamp(72., 160.);
    let playing = Playing::of(app, cx);
    column()
        .w_full()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .px(rem(24.))
        .child(
            column()
                .w_full()
                .max_w(rem(500.))
                .gap(rem(16.))
                .child(
                    row()
                        .w_full()
                        .gap(rem(16.))
                        .child(song_cover(app, side))
                        .child(
                            column()
                                .flex_1()
                                .min_w_0()
                                .child(line(
                                    TypeRole::HeadlineSmall,
                                    ColorRole::ON_SURFACE,
                                    playing.title,
                                ))
                                .child(line(
                                    TypeRole::TitleMedium,
                                    ColorRole::ON_SURFACE_VARIANT,
                                    playing.details,
                                )),
                        )
                        .child(like_button(app, ui)),
                )
                .child(seek(app))
                .child(transport(app, ui, true)),
        )
}

fn like_button(app: &SomeApp, ui: &Ui) -> IconButton {
    let liked = app.is_on("liked");
    let (symbol, label) = if liked {
        (filled("favorite"), "Remove like")
    } else {
        (icon("favorite"), "Like")
    };
    IconButton::new("like", symbol, label)
        .toggle(true)
        .selected(liked)
        .on_click(ui.act(|app, _, _| app.toggle("liked")))
}

fn seek(app: &SomeApp) -> Div {
    let time = |time: &'static str| text(TypeRole::BodySmall, ColorRole::ON_SURFACE_VARIANT, time);
    column()
        .w_full()
        .child(MaterialSlider::new(&app.music_position, "Position"))
        .child(
            row()
                .w_full()
                .justify_between()
                .child(time("1:26"))
                .child(time("3:45")),
        )
}

fn transport(app: &SomeApp, ui: &Ui, compact: bool) -> Div {
    let side = |id: &'static str, symbol: &'static str, label: &'static str| {
        IconButton::new(id, icon(symbol), label)
            .toggle(true)
            .selected(app.is_on(id))
            .on_click(ui.act(move |app, _, _| app.toggle(id)))
    };
    let skip = |id: &'static str, symbol: &'static str, label: &'static str| {
        IconButton::new(id, filled(symbol), label)
            .variant(IconButtonVariant::Tonal)
            .button_size(if compact {
                ButtonSize::Small
            } else {
                ButtonSize::Medium
            })
            .on_click(ui.act(move |app, _, _| app.skip(id == "next")))
    };
    let (symbol, label) = play_symbol(app);
    row()
        .w_full()
        .justify_between()
        .child(side("shuffle-queue", "shuffle", "Shuffle"))
        .child(
            row()
                .gap(rem(ITEM_GAP))
                .child(skip("previous", "skip_previous", "Previous"))
                .child(
                    IconButton::new("play", filled(symbol), label)
                        .variant(IconButtonVariant::Filled)
                        .button_size(if compact {
                            ButtonSize::Medium
                        } else {
                            ButtonSize::Large
                        })
                        .on_click(ui.act(|app, _, cx| app.toggle_play(cx))),
                )
                .child(skip("next", "skip_next", "Next")),
        )
        .child(side("repeat", "repeat", "Repeat all"))
}

fn queue_rows(app: &SomeApp, ui: &Ui) -> Div {
    long_list(ui, "queued", app.queue.len(), |index, corners| {
        let media = &app.queue[index];
        let song = media.song();
        let current = index == app.song;
        let side = if ui.wide { DENSE_COVER } else { ROW_COVER };
        let row = Row::new(("queued", index), media.title(), shaped(media, side))
            .details(song.map(artists).unwrap_or_default())
            .dense(ui.wide)
            .corners(corners)
            .selected(current);
        let length = song.and_then(|song| song.seconds).map(words::length);
        match ending(false, current, length) {
            Some(end) => row.ending(end),
            None => row,
        }
        .on_click(ui.act(move |app, _, _| app.go_to_song(index)))
    })
}

/// The songs up next, beside the page of a wide window.
pub fn queue_pane(app: &SomeApp, ui: &Ui) -> Div {
    let close = IconButton::new("close-queue", icon("close"), "Close")
        .on_click(ui.act(|app, _, _| app.queue_open = false));
    column()
        .size_full()
        .child(
            row()
                .h(rem(PAGE_BAR))
                .flex_shrink_0()
                .pl(rem(24.))
                .pr(rem(12.))
                .child(header("Up next").flex_1().min_w_0())
                .child(tip(close, "close-queue", "Close")),
        )
        .child(scroll_area(ui, "queue", queue_rows(app, ui).pb(rem(12.))).mx(rem(12.)))
}

/// The songs up next on a phone's layout: a sheet whose handle shows at the bottom, and which slides up over the
/// player.
fn queue(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    let target = if app.queue_open { 1. } else { 0. };
    let shown = motion::token_value(
        "queue-shown",
        target,
        MotionToken::DefaultSpatial,
        window,
        cx,
    )
    .max(0.);
    let height = ui.height - TITLE_BAR - ITEM_GAP;
    let (symbol, label) = if app.queue_open {
        ("keyboard_arrow_down", "Hide queue")
    } else {
        ("keyboard_arrow_up", "Up next")
    };
    let handle = row()
        .relative()
        .w_full()
        .h(rem(QUEUE_PEEK))
        .flex_shrink_0()
        .justify_center()
        .child(glyph(icon(symbol), 40., ColorRole::ON_SURFACE))
        .child(tap(
            "queue-handle",
            label,
            all(CONTAINER_CORNER),
            ui.act(|app, _, _| app.queue_open = !app.queue_open),
        ));
    let rows = queue_rows(app, ui);
    row()
        .absolute()
        .left_0()
        .right_0()
        .bottom(rem((QUEUE_PEEK - height) * (1. - shown)))
        .h(rem(height))
        .justify_center()
        .child(
            column()
                .w_full()
                .max_w(rem(LIST_MAX_WIDTH))
                .h_full()
                .rounded_t(rem(CONTAINER_CORNER))
                .bg(translucent(
                    ColorRole::SURFACE_CONTAINER_LOW,
                    (shown * 4.).min(1.),
                ))
                .when(shown > 0.01, |sheet| sheet.occlude())
                .child(handle)
                .when(shown > 0.01, |sheet| {
                    sheet
                        .child(div().px(rem(24.)).child(header("Up next")))
                        .child(scroll_area(ui, "queue", rows).mx(rem(16.)).mb(rem(16.)))
                }),
        )
}
