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
    media::{Kind, Media, artists},
    queue::Repeat,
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
    fn of(app: &SomeApp) -> Self {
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
        let deck = &app.deck;
        let song = deck.queue.song();
        Self {
            video: false,
            picture: song.and_then(|song| song.cover.clone()),
            id: song.map(|song| song.id.clone()).unwrap_or_default(),
            title: song
                .map(|song| song.title.clone())
                .unwrap_or_default()
                .into(),
            details: song.map(artists).unwrap_or_default(),
            at: deck.at(),
            time: deck.time(),
            length: deck.length(),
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
            art(picture, &self.id, "music_note", height)
        }
    }
}

/// What is playing on a phone's layout, floating over the page. A click opens its player.
pub fn mini(app: &SomeApp, ui: &Ui) -> Div {
    let ink = ColorRole::ON_PRIMARY_CONTAINER;
    let playing = Playing::of(app);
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
                .max_w(rem(FLOATING_MAX_WIDTH))
                .h(rem(64.))
                .p(rem(8.))
                .gap(rem(12.))
                .rounded_full()
                .shadow_lg()
                .bg(color(ColorRole::PRIMARY_CONTAINER))
                .child(tap(
                    "mini-player",
                    texts::music_now_playing(),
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
        ("pause", texts::player_pause())
    } else {
        ("play_arrow", texts::player_play())
    }
}

/// The room of the queue's handle at the bottom of the player.
const QUEUE_PEEK: f32 = 56.;
const TOP_BAR: f32 = 64.;

/// What is playing and its controls, along the foot of a wide window.
pub fn bar(app: &SomeApp, ui: &Ui) -> Div {
    let playing = Playing::of(app);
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
            texts::music_now_playing(),
            all(COVER_CORNER),
            ui.act(|app, _, _| app.toggle_player()),
        ));
    let tipped = |id: &'static str, label: &'static str, button: IconButton| tip(button, id, label);
    // A video goes back and forward by a little, as in its player.
    let step = |id: &'static str, symbol: &'static str, label: &'static str, seconds: f64| {
        let button = IconButton::new(id, icon(symbol), label)
            .on_click(ui.act(move |app, _, cx| app.step(seconds, cx)));
        tipped(id, label, button)
    };
    let (before, after) = if video {
        (
            step("replay", "replay_10", texts::player_seek_back(), -STEP),
            step("forward", "forward_10", texts::player_seek_forward(), STEP),
        )
    } else {
        (
            tipped("previous", texts::previous(), skip_button(app, ui, false)),
            tipped("next", texts::next(), skip_button(app, ui, true)),
        )
    };
    let (symbol, label) = play_symbol(app);
    let play = IconButton::new("play", filled(symbol), label)
        .variant(IconButtonVariant::Filled)
        .width(IconButtonWidth::Wide)
        .on_click(ui.act(|app, _, cx| app.toggle_play(cx)));
    let play = div()
        .debug_selector(|| "mini-play".into())
        .child(tipped("play", label, play));
    let controls = row()
        .flex_shrink_0()
        .gap(rem(4.))
        .when(roomy && !video, |controls| {
            controls.child(tipped(
                "shuffle-queue",
                texts::shuffle(),
                shuffle_button(app, ui),
            ))
        })
        .child(before)
        .child(play)
        .child(after)
        .when(roomy && !video, |controls| {
            controls.child(tipped("repeat", repeat_way(app).1, repeat_button(app, ui)))
        });
    let slider = if video {
        &app.video_position
    } else {
        &app.music_position
    };
    let ink = color(ColorRole::PRIMARY).into();
    let track = color(ColorRole::OUTLINE_VARIANT).into();
    let queue = (!video).then(|| {
        let button = IconButton::new("show-queue", icon("queue_music"), texts::music_up_next())
            .toggle(true)
            .selected(app.queue_open)
            .on_click(ui.act(|app, _, _| app.toggle_queue()));
        tipped("show-queue", texts::music_up_next(), button)
    });
    let (symbol, label) = if app.player_open {
        ("keyboard_arrow_down", texts::music_collapse())
    } else {
        ("keyboard_arrow_up", texts::music_open_player())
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
                    .child(seek_bar(slider, at, 0., [0.], [], ink, track)),
            );
    }
    let time = |time: String| {
        text(TypeRole::LabelMedium, ColorRole::ON_SURFACE_VARIANT, time)
            .w(rem(if length < 3600. { 40. } else { 56. }))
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
                    .child(seek_bar(slider, at, 0., [0.], [], ink, track))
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
pub fn now_playing(app: &SomeApp, ui: &Ui) -> Div {
    let side = (ui.height - PAGE_BAR - 136.)
        .min(ui.width - 96.)
        .clamp(120., 560.);
    let shut = IconButton::new(
        "collapse",
        icon("keyboard_arrow_down"),
        texts::music_collapse(),
    )
    .on_click(ui.act(|app, _, _| app.close_player()));
    let playing = Playing::of(app);
    let artist = artist_line(app, ui, playing.details);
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
                        .child(tip(shut, "collapse", texts::music_collapse()))
                        .child(
                            row()
                                .flex_1()
                                .min_w_0()
                                .justify_center()
                                .children(source(app, ui)),
                        )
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

/// Who the playing song is by, which opens the first of them.
fn artist_line(app: &SomeApp, ui: &Ui, details: SharedString) -> Div {
    let page = app.deck.queue.current();
    let page = page.and_then(|song| song.media.artists().into_iter().next());
    div()
        .relative()
        .max_w_full()
        .px(rem(12.))
        .py(rem(4.))
        .child(
            text(
                TypeRole::TitleMedium,
                ColorRole::ON_SURFACE_VARIANT,
                details,
            )
            .truncate(),
        )
        .children(page.map(|page| {
            tap(
                "playing-artist",
                texts::artist_open(),
                all(16.),
                ui.open(page),
            )
        }))
}

/// The full-window player of a phone's layout, over a blurred cover.
pub fn player(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    /// The height from which the cover has room above the controls.
    const TALL: f32 = 600.;
    let stage = if ui.height < TALL {
        short_stage(app, ui)
    } else {
        stacked(app, ui)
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
    let itself = app.deck.items();
    let item = |action: Action| {
        let action = action.fitting(&itself, &ui.library, &ui.downloads)?;
        let item = MaterialMenuItem::new(action.label())
            .leading(menu_icon(icon(action.symbol())))
            .on_click(ui.act(move |app, _, cx| {
                let song = app.deck.items();
                app.act(action, song, cx);
            }));
        Some(item)
    };
    let song = app.deck.queue.current().map(|song| &song.media);
    let artists = song.map(Media::artists).unwrap_or_default();
    let artists = artists.into_iter().map(|page| {
        MaterialMenuItem::new(texts::open_page(page.name()))
            .leading(menu_icon(icon("person")))
            .on_click(ui.act(move |app, _, _| {
                app.open_menu = None;
                app.open(page.clone());
            }))
    });
    let actions: &[Action] = if song.is_some_and(|song| song.kind() == Kind::LocalSong) {
        &[Action::Like, Action::Add]
    } else {
        &[Action::Like, Action::Add, Action::AsMusic, Action::AsVideo]
    };
    let share = song.is_some_and(|song| song.kind() == Kind::Song);
    menu_button(
        ui,
        "player-options",
        icon("more_vert"),
        texts::options(),
        app.open_menu == Some("player-options"),
        actions
            .iter()
            .copied()
            .filter_map(item)
            .chain(artists)
            .chain(share.then(|| item(Action::Share)).flatten()),
    )
}

/// The list the song is played from, which it opens, if it is known.
fn source(app: &SomeApp, ui: &Ui) -> Option<Div> {
    let list = app.deck.queue.current()?.from.as_deref()?;
    let source = column()
        .relative()
        .items_center()
        .px(rem(16.))
        .py(rem(4.))
        .child(tap(
            "source",
            texts::music_open_source(),
            all(16.),
            ui.open(Page::Collection(list.clone())),
        ))
        .child(text(
            TypeRole::LabelMedium,
            ColorRole::ON_SURFACE_VARIANT,
            texts::music_playing_from(),
        ))
        .child(
            row()
                .max_w_full()
                .gap(rem(4.))
                .child(line(
                    TypeRole::TitleSmall,
                    ColorRole::ON_SURFACE,
                    list.title.clone(),
                ))
                .child(glyph(
                    icon("keyboard_arrow_right"),
                    18.,
                    ColorRole::ON_SURFACE,
                )),
        );
    Some(source.min_w_0())
}

fn top_bar(app: &SomeApp, ui: &Ui) -> Div {
    let shut = IconButton::new(
        "collapse",
        icon("keyboard_arrow_down"),
        texts::music_collapse(),
    )
    .on_click(ui.act(|app, _, _| app.close_player()));
    row()
        .w_full()
        .h(rem(TOP_BAR))
        .flex_shrink_0()
        .px(rem(16.))
        .child(tip(shut, "collapse", texts::music_collapse()))
        .child(
            row()
                .flex_1()
                .min_w_0()
                .justify_center()
                .children(source(app, ui)),
        )
        .child(song_options(app, ui))
}

fn song_picture(app: &SomeApp) -> Option<&str> {
    app.deck.queue.current()?.media.picture()
}

/// The cover, which draws back while the song is paused.
fn song_cover(app: &SomeApp, side: f32) -> Div {
    let drawn = if app.playing { side } else { side * 0.88 };
    let picture = song_picture(app);
    let symbol = picture.is_none().then(|| stand_in("music_note", drawn));
    row()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .child(
            cover(picture, CONTAINER_CORNER)
                .size(rem(drawn))
                .flex()
                .items_center()
                .justify_center()
                .children(symbol),
        )
}

fn stacked(app: &SomeApp, ui: &Ui) -> Div {
    /// The room the like button, the title, the seek bar, and the transport controls take.
    const DETAILS: f32 = 300.;
    let side = (ui.height - TITLE_BAR - TOP_BAR - DETAILS - QUEUE_PEEK - 40.)
        .min(ui.width - 48.)
        .clamp(96., 500.);
    let playing = Playing::of(app);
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
                                playing.title.clone(),
                            )
                            .text_center(),
                        )
                        .child(artist_line(app, ui, playing.details.clone())),
                )
                .child(seek(app, &playing))
                .child(transport(app, ui, false)),
        )
}

/// The player in a window too short for a cover above the controls: a small one beside the title.
fn short_stage(app: &SomeApp, ui: &Ui) -> Div {
    let side = (ui.height - TITLE_BAR - TOP_BAR - QUEUE_PEEK - 180.)
        .min(ui.width * 0.26)
        .clamp(72., 160.);
    let playing = Playing::of(app);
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
                                    playing.title.clone(),
                                ))
                                .child(row().ml(rem(-12.)).child(artist_line(
                                    app,
                                    ui,
                                    playing.details.clone(),
                                ))),
                        )
                        .child(like_button(app, ui)),
                )
                .child(seek(app, &playing))
                .child(transport(app, ui, true)),
        )
}

fn like_button(app: &SomeApp, ui: &Ui) -> MaterialTooltip {
    let song = app.deck.items();
    let liked = ui.library.likes(&song);
    let (action, symbol) = if liked {
        (Action::Unlike, filled("favorite"))
    } else {
        (Action::Like, icon("favorite"))
    };
    let like = IconButton::new("like", symbol, action.label())
        .toggle(true)
        .selected(liked)
        .on_click(ui.act(move |app, _, cx| app.act(action, song.clone(), cx)));
    tip(like, "like", action.label())
}

fn seek(app: &SomeApp, playing: &Playing) -> Div {
    let time = |seconds: f64| {
        text(
            TypeRole::BodySmall,
            ColorRole::ON_SURFACE_VARIANT,
            words::length(seconds as u64),
        )
    };
    column()
        .w_full()
        .child(MaterialSlider::new(
            &app.music_position,
            texts::player_position(),
        ))
        .child(
            row()
                .w_full()
                .justify_between()
                .child(time(playing.time))
                .child(time(playing.length.round())),
        )
}

/// The button to the next song, or the one before.
fn skip_button(app: &SomeApp, ui: &Ui, next: bool) -> IconButton {
    let (id, symbol, label) = if next {
        ("next", "skip_next", texts::next())
    } else {
        ("previous", "skip_previous", texts::previous())
    };
    IconButton::new(id, filled(symbol), label)
        // The one before is also a way back to the start of the song.
        .disabled(next && app.deck.queue.beside(true).is_none())
        .on_click(ui.act(move |app, _, cx| app.skip(next, cx)))
}

fn shuffle_button(app: &SomeApp, ui: &Ui) -> IconButton {
    IconButton::new("shuffle-queue", icon("shuffle"), texts::shuffle())
        .toggle(true)
        .selected(app.deck.queue.is_shuffled())
        .on_click(ui.act(|app, _, cx| app.shuffle_queue(cx)))
}

/// The symbol and the name of how the queue repeats.
fn repeat_way(app: &SomeApp) -> (&'static str, &'static str) {
    match app.deck.queue.repeat {
        Repeat::Off => ("repeat", texts::music_repeat_off()),
        Repeat::All => ("repeat", texts::music_repeat_all()),
        Repeat::One => ("repeat_one", texts::music_repeat_one()),
    }
}

fn repeat_button(app: &SomeApp, ui: &Ui) -> IconButton {
    let (symbol, label) = repeat_way(app);
    IconButton::new("repeat", icon(symbol), label)
        .toggle(true)
        .selected(app.deck.queue.repeat != Repeat::Off)
        .on_click(ui.act(|app, _, cx| app.turn_repeat(cx)))
}

fn transport(app: &SomeApp, ui: &Ui, compact: bool) -> Div {
    let skip = |next: bool| {
        let button = skip_button(app, ui, next)
            .variant(IconButtonVariant::Tonal)
            .button_size(if compact {
                ButtonSize::Small
            } else {
                ButtonSize::Medium
            });
        if next {
            tip(button, "next", texts::next())
        } else {
            tip(button, "previous", texts::previous())
        }
    };
    let (symbol, label) = play_symbol(app);
    let play = IconButton::new("play", filled(symbol), label)
        .variant(IconButtonVariant::Filled)
        .button_size(if compact {
            ButtonSize::Medium
        } else {
            ButtonSize::Large
        })
        .on_click(ui.act(|app, _, cx| app.toggle_play(cx)));
    row()
        .w_full()
        .justify_between()
        .child(tip(
            shuffle_button(app, ui),
            "shuffle-queue",
            texts::shuffle(),
        ))
        .child(
            row()
                .gap(rem(ITEM_GAP))
                .child(skip(false))
                .child(tip(play, "play", label))
                .child(skip(true)),
        )
        .child(tip(repeat_button(app, ui), "repeat", repeat_way(app).1))
}

fn queue_rows(app: &SomeApp, ui: &Ui) -> Div {
    let queue = &app.deck.queue;
    long_list(ui, "queued", queue.len(), |index, corners| {
        let Some(queued) = queue.get(index) else {
            return div();
        };
        let media = &queued.media;
        let song = media.song();
        let current = index == queue.at();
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
        .on_click(ui.act(move |app, _, cx| app.go_to_song(index, cx)))
    })
}

/// The songs up next, beside the page of a wide window.
pub fn queue_pane(app: &SomeApp, ui: &Ui) -> Div {
    let close = IconButton::new("close-queue", icon("close"), texts::close())
        .on_click(ui.act(|app, _, _| app.toggle_queue()));
    column()
        .size_full()
        .child(
            row()
                .h(rem(PAGE_BAR))
                .flex_shrink_0()
                .pl(rem(24.))
                .pr(rem(12.))
                .child(header(texts::music_up_next()).flex_1().min_w_0())
                .child(tip(close, "close-queue", texts::close())),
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
        ("keyboard_arrow_down", texts::music_hide_queue())
    } else {
        ("keyboard_arrow_up", texts::music_up_next())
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
            ui.act(|app, _, _| app.toggle_queue()),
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
                .max_w(rem(FLOATING_MAX_WIDTH))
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
                        .child(div().px(rem(24.)).child(header(texts::music_up_next())))
                        .child(scroll_area(ui, "queue", rows).mx(rem(16.)).mb(rem(16.)))
                }),
        )
}
