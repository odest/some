use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};

use crate::{
    app::{Dialog, Page, Player, SomeApp},
    art::{Art, picture},
    dimens::*,
    sample,
    ui::*,
};

/// What is playing, floating over the page. A click opens its player.
pub fn mini(app: &SomeApp, ui: &Ui) -> Div {
    let ink = ColorRole::ON_PRIMARY_CONTAINER;
    let video = app.player == Some(Player::Video) || app.player == Some(Player::Shorts);
    let (art, title, details, player) = if video {
        (
            div()
                .w(rem(85.))
                .h(rem(48.))
                .flex_shrink_0()
                .child(picture(Art::WideSmall).size_full().rounded(rem(12.))),
            sample::video(1),
            sample::channel(1),
            Player::Video,
        )
    } else {
        (
            avatar(0, 48.),
            sample::song(0),
            sample::artist(0),
            Player::Music,
        )
    };
    let details = column()
        .flex_1()
        .min_w_0()
        .child(line(TypeRole::TitleSmall, ink, title))
        .child(line(TypeRole::BodyMedium, ink, details).opacity(0.8));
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
                .occlude()
                .w_full()
                .max_w(rem(LIST_MAX_WIDTH))
                .h(rem(64.))
                .p(rem(8.))
                .gap(rem(12.))
                .rounded_full()
                .shadow_lg()
                .bg(color(ColorRole::PRIMARY_CONTAINER))
                .child(tap("mini-player", "Now playing", all(32.), ui.play(player)))
                .child(art)
                .child(details)
                .child(actions().child(play_ring(app, ui))),
        )
}

/// The play button inside the progress of what plays.
fn play_ring(app: &SomeApp, ui: &Ui) -> Div {
    let (symbol, label) = play_symbol(app);
    const RING: f32 = 48.;
    const BUTTON: f32 = 36.;
    div()
        .relative()
        .size(rem(RING))
        .child(wavy_ring(0.38, app.playing).absolute().inset_0())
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
                        ui.act(|app, _, _| app.playing = !app.playing),
                    )),
            ),
        )
}

/// How far the song is, as an arc that is wavy while it plays, on a thin track.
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
            arc(progress + GAP, 1. - GAP, 0., track);
            arc(0., progress, height, ink);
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

/// The full-window player over a blurred cover.
pub fn player(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    // A short window has the cover beside the controls instead of above them.
    let stage = if ui.height < 560. && ui.width >= MEDIUM {
        side_by_side(app, ui)
    } else {
        stacked(app, ui)
    };
    div()
        .relative()
        .size_full()
        .bg(color(ColorRole::SURFACE))
        .child(backdrop(ui.height))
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

fn top_bar(app: &SomeApp, ui: &Ui) -> Div {
    let source = column()
        .relative()
        .items_center()
        .px(rem(16.))
        .py(rem(4.))
        .child(tap(
            "source",
            "Open source collection",
            all(16.),
            ui.open(Page::Collection(1)),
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
        );
    let item = |symbol: &'static str, label: &'static str, message: &'static str| {
        MaterialMenuItem::new(label)
            .leading(menu_icon(icon(symbol)))
            .on_click(ui.act(move |app, _, cx| {
                app.open_menu = None;
                app.say(message, cx);
            }))
    };
    let options = [
        item("favorite", "Like", "Liked"),
        MaterialMenuItem::new("Add to playlist")
            .leading(menu_icon(icon("library_add")))
            .on_click(ui.act(|app, _, _| {
                app.open_menu = None;
                app.ask(Dialog::AddToPlaylist);
            })),
        item("music_note", "Download as music", "Downloading"),
        item("smart_display", "Download as video", "Downloading"),
        MaterialMenuItem::new(format!("Go to {}", sample::artist(0)))
            .leading(menu_icon(icon("person")))
            .on_click(ui.act(|app, _, _| {
                app.open_menu = None;
                app.open(Page::Artist(0));
            })),
        item("share", "Share", "Link copied"),
    ];
    row()
        .w_full()
        .h(rem(TOP_BAR))
        .flex_shrink_0()
        .px(rem(16.))
        .child(
            IconButton::new("collapse", icon("keyboard_arrow_down"), "Minimize player")
                .on_click(ui.act(|app, _, _| app.player_open = false)),
        )
        .child(row().flex_1().min_w_0().justify_center().child(source))
        .child(menu_button(
            ui,
            "player-options",
            icon("more_vert"),
            "Options",
            app.open_menu == Some("player-options"),
            options,
        ))
}

/// The cover, which draws back while the song is paused.
fn song_cover(app: &SomeApp, side: f32) -> Div {
    let drawn = if app.playing { side } else { side * 0.88 };
    row()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .child(cover(Art::Square, CONTAINER_CORNER).size(rem(drawn)))
}

fn stacked(app: &SomeApp, ui: &Ui) -> Div {
    /// The room the like button, the title, the seek bar, and the transport controls take.
    const DETAILS: f32 = 300.;
    let side = (ui.height - TITLE_BAR - TOP_BAR - DETAILS - QUEUE_PEEK - 40.)
        .min(ui.width - 48.)
        .clamp(96., 500.);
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
                                sample::song(0),
                            )
                            .text_center(),
                        )
                        .child(
                            line(
                                TypeRole::TitleMedium,
                                ColorRole::ON_SURFACE_VARIANT,
                                sample::artist(0),
                            )
                            .text_center(),
                        ),
                )
                .child(seek_bar(app))
                .child(transport(app, ui, false)),
        )
}

fn side_by_side(app: &SomeApp, ui: &Ui) -> Div {
    let side = (ui.height - TITLE_BAR - TOP_BAR - QUEUE_PEEK - 16.)
        .min(ui.width / 2. - 64.)
        .clamp(96., 500.);
    row()
        .w_full()
        .flex_1()
        .min_h_0()
        .justify_center()
        .gap(rem(48.))
        .px(rem(32.))
        .child(song_cover(app, side))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .max_w(rem(500.))
                .gap(rem(8.))
                .child(
                    row()
                        .w_full()
                        .child(
                            column()
                                .flex_1()
                                .min_w_0()
                                .child(line(
                                    TypeRole::HeadlineSmall,
                                    ColorRole::ON_SURFACE,
                                    sample::song(0),
                                ))
                                .child(line(
                                    TypeRole::TitleMedium,
                                    ColorRole::ON_SURFACE_VARIANT,
                                    sample::artist(0),
                                )),
                        )
                        .child(like_button(app, ui)),
                )
                .child(seek_bar(app))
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

fn seek_bar(app: &SomeApp) -> Div {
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
            .on_click(ui.act(|_, _, _| {}))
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
                        .on_click(ui.act(|app, _, _| app.playing = !app.playing)),
                )
                .child(skip("next", "skip_next", "Next")),
        )
        .child(side("repeat", "repeat", "Repeat all"))
}

/// The songs up next: a sheet whose handle shows at the bottom, and which slides up over the
/// player.
fn queue(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    const COUNT: usize = 20;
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
    let playing = app.picked("queue").unwrap_or(0);
    let rows = segments(COUNT, |index, corners| {
        let current = index == playing;
        let row = Row::new(
            ("queued", index),
            sample::song(index),
            avatar(index, ROW_COVER),
        )
        .details(sample::artist(index))
        .corners(corners)
        .selected(current);
        match ending(false, current, Some(sample::song_length(index))) {
            Some(end) => row.ending(end),
            None => row,
        }
        .on_click(ui.act(move |app, _, _| app.pick("queue", index)))
    });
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
                        .child(
                            div()
                                .id("queue")
                                .flex_1()
                                .min_h_0()
                                .mx(rem(16.))
                                .mb(rem(16.))
                                .overflow_y_scroll()
                                .child(rows),
                        )
                }),
        )
}
