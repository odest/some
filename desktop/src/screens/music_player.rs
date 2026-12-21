use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Player, SomeApp},
    art::Art,
    dimens::*,
    sample,
    ui::*,
};

/// The playing song, floating over the page. A click opens the player.
pub fn mini(app: &SomeApp, ui: &Ui) -> Div {
    let ink = ColorRole::ON_PRIMARY_CONTAINER;
    let button = |id: &'static str, symbol: &'static str, label: &'static str| {
        div()
            .relative()
            .size(rem(40.))
            .child(tap(id, label, all(20.), ui.act(|_, _, _| {})))
            .child(
                row()
                    .size_full()
                    .justify_center()
                    .child(glyph(filled(symbol), 24., ink)),
            )
    };
    let details = column()
        .flex_1()
        .min_w_0()
        .child(line(TypeRole::TitleSmall, ink, sample::song(0)))
        .child(line(TypeRole::BodyMedium, ink, sample::artist(0)).opacity(0.8));
    row()
        .absolute()
        .bottom(rem(16.))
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
                .child(tap(
                    "mini-player",
                    "Now playing",
                    all(32.),
                    ui.play(Player::Music),
                ))
                .child(avatar(0, 48.))
                .child(details)
                .child(
                    actions()
                        .gap(rem(4.))
                        .when(ui.width >= MEDIUM, |actions| {
                            actions.child(button("mini-previous", "skip_previous", "Previous"))
                        })
                        .child(play_ring(app, ui))
                        .when(ui.width >= MEDIUM, |actions| {
                            actions.child(button("mini-next", "skip_next", "Next"))
                        }),
                ),
        )
}

/// The play button inside the song's progress.
fn play_ring(app: &SomeApp, ui: &Ui) -> Div {
    let (symbol, label) = if app.playing {
        ("pause", "Pause")
    } else {
        ("play_arrow", "Play")
    };
    const RING: f32 = 52.;
    const BUTTON: f32 = 32.;
    div()
        .relative()
        .size(rem(RING))
        .child(
            CircularProgress::new("mini-progress", "Progress")
                .value(Some(0.38))
                .size(RING)
                .wavy(),
        )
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

/// The full-window player: the cover and controls, with the queue beside them on a wide window.
pub fn player(app: &SomeApp, ui: &Ui) -> Div {
    let queue_beside = ui.is_expanded();
    // A short window has the cover beside the controls instead of above them.
    let short = ui.height < 640. && ui.width >= MEDIUM;
    let stage = if short {
        side_by_side(app, ui)
    } else {
        stacked(app, ui, queue_beside)
    };
    div()
        .relative()
        .size_full()
        .bg(color(ColorRole::SURFACE))
        .child(super::collection::backdrop(ui.height))
        .child(
            row()
                .relative()
                .size_full()
                .items_start()
                .pt(rem(TITLE_BAR))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(top_bar(ui))
                        .child(stage),
                )
                .when(queue_beside && !short, |player| {
                    player.child(queue(app, ui))
                }),
        )
}

fn top_bar(ui: &Ui) -> Div {
    row()
        .w_full()
        .h(rem(64.))
        .flex_shrink_0()
        .px(rem(16.))
        .child(
            IconButton::new("collapse", icon("keyboard_arrow_down"), "Minimize player")
                .on_click(ui.act(|app, _, _| app.player_open = false)),
        )
        .child(
            row().flex_1().min_w_0().justify_center().child(
                column()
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
                    ),
            ),
        )
        .child(
            div().relative().child(
                IconButton::new("player-options", icon("more_vert"), "Options")
                    .on_click(ui.act(|app, _, _| app.ask(crate::app::Dialog::AddToPlaylist))),
            ),
        )
}

fn stacked(app: &SomeApp, ui: &Ui, queue_beside: bool) -> Div {
    /// The room the title, the seek bar, and the transport controls take.
    const DETAILS: f32 = 290.;
    let width = if queue_beside {
        ui.width - QUEUE_WIDTH
    } else {
        ui.width
    };
    let side = (ui.height - TITLE_BAR - 64. - DETAILS - 32.)
        .min(width - 48.)
        .clamp(120., 500.);
    column()
        .w_full()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(rem(24.))
        .px(rem(24.))
        .pb(rem(24.))
        .child(cover(Art::Square, CONTAINER_CORNER).size(rem(side)))
        .child(details(app, ui))
}

fn side_by_side(app: &SomeApp, ui: &Ui) -> Div {
    let side = (ui.height - TITLE_BAR - 64. - 48.)
        .min(ui.width / 2. - 64.)
        .clamp(120., 500.);
    row()
        .w_full()
        .flex_1()
        .min_h_0()
        .justify_center()
        .gap(rem(48.))
        .px(rem(32.))
        .pb(rem(24.))
        .child(cover(Art::Square, CONTAINER_CORNER).size(rem(side)))
        .child(details(app, ui))
}

fn details(app: &SomeApp, ui: &Ui) -> Div {
    let liked = app.is_on("liked");
    column()
        .w_full()
        .max_w(rem(500.))
        .gap(rem(12.))
        .child(
            row()
                .w_full()
                .gap(rem(8.))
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
                            TypeRole::BodyLarge,
                            ColorRole::ON_SURFACE_VARIANT,
                            sample::artist(0),
                        )),
                )
                .child(
                    IconButton::new(
                        "like",
                        if liked {
                            filled("favorite")
                        } else {
                            icon("favorite")
                        },
                        if liked { "Remove like" } else { "Like" },
                    )
                    .on_click(ui.act(|app, _, _| app.toggle("liked"))),
                ),
        )
        .child(
            column()
                .w_full()
                .child(MaterialSlider::new(&app.music_position, "Position"))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text(
                            TypeRole::BodySmall,
                            ColorRole::ON_SURFACE_VARIANT,
                            "1:26",
                        ))
                        .child(text(
                            TypeRole::BodySmall,
                            ColorRole::ON_SURFACE_VARIANT,
                            "3:45",
                        )),
                ),
        )
        .child(transport(app, ui))
}

fn transport(app: &SomeApp, ui: &Ui) -> Div {
    let side = |id: &'static str, symbol: &'static str, label: &'static str| {
        IconButton::new(id, icon(symbol), label)
            .toggle(true)
            .selected(app.is_on(id))
            .on_click(ui.act(move |app, _, _| app.toggle(id)))
    };
    let skip = |id: &'static str, symbol: &'static str, label: &'static str| {
        IconButton::new(id, filled(symbol), label)
            .variant(IconButtonVariant::Tonal)
            .button_size(ButtonSize::Medium)
            .on_click(ui.act(|_, _, _| {}))
    };
    let (symbol, label) = if app.playing {
        ("pause", "Pause")
    } else {
        ("play_arrow", "Play")
    };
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
                        .button_size(ButtonSize::Large)
                        .on_click(ui.act(|app, _, _| app.playing = !app.playing)),
                )
                .child(skip("next", "skip_next", "Next")),
        )
        .child(side("repeat", "repeat", "Repeat all"))
}

const QUEUE_WIDTH: f32 = 400.;

fn queue(app: &SomeApp, ui: &Ui) -> Div {
    let playing = app.picked("queue").unwrap_or(0);
    div()
        .w(rem(QUEUE_WIDTH))
        .flex_shrink_0()
        .h_full()
        .pr(rem(16.))
        .pb(rem(16.))
        .child(
            column()
                .size_full()
                .rounded(rem(CONTAINER_CORNER))
                .bg(translucent(ColorRole::SURFACE_CONTAINER_LOW, 0.8))
                .child(
                    div()
                        .flex_shrink_0()
                        .px(rem(24.))
                        .pt(rem(12.))
                        .pb(rem(4.))
                        .child(header("Up next")),
                )
                .child(
                    div()
                        .id("queue")
                        .flex_1()
                        .min_h_0()
                        .mx(rem(16.))
                        .mb(rem(16.))
                        .overflow_y_scroll()
                        .child(segments(20, 1, |index, corners| {
                            Row::new(
                                ("queued", index),
                                sample::song(index),
                                avatar(index, ROW_COVER),
                            )
                            .details(sample::artist(index))
                            .corners(corners)
                            .selected(index == playing)
                            .trailing(div().pr(rem(8.)).child(glyph(
                                icon(if index == playing {
                                    "graphic_eq"
                                } else {
                                    "drag_handle"
                                }),
                                24.,
                                if index == playing {
                                    ColorRole::ON_SECONDARY_CONTAINER
                                } else {
                                    ColorRole::ON_SURFACE_VARIANT
                                },
                            )))
                            .on_click(ui.act(move |app, _, _| app.pick("queue", index)))
                        })),
                ),
        )
}
