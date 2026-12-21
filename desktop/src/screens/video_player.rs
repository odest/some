use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::SomeApp,
    art::{Art, picture},
    dimens::*,
    sample,
    ui::*,
};

/// A round button on a video, light on its shade.
fn control(
    ui: &Ui,
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    side: f32,
    act: impl Fn(&mut SomeApp) + 'static,
) -> Div {
    row()
        .relative()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .rounded_full()
        .bg(black().opacity(0.4))
        .child(filled(symbol).size(rem(side / 2.)).color(white()))
        .child(tap(
            id,
            label,
            all(side / 2.),
            ui.act(move |app, _, _| act(app)),
        ))
}

fn play_button(app: &SomeApp, ui: &Ui) -> IconButton {
    let (symbol, label) = if app.playing {
        ("pause", "Pause")
    } else {
        ("play_arrow", "Play")
    };
    IconButton::new("play-video", filled(symbol), label)
        .variant(IconButtonVariant::Filled)
        .button_size(ButtonSize::Large)
        .width(IconButtonWidth::Wide)
        .on_click(ui.act(|app, _, _| app.playing = !app.playing))
}

fn white_text(role: TypeRole, content: &'static str) -> Div {
    type_role(div(), role)
        .min_w_0()
        .text_color(white())
        .child(content)
}

pub fn player(app: &SomeApp, ui: &Ui) -> Div {
    let shade = |from: f32| {
        linear_gradient(
            180.,
            linear_color_stop(black().opacity(from), 0.),
            linear_color_stop(black().opacity(0.7 - from), 1.),
        )
    };
    let inset = ui.inset();
    div()
        .relative()
        .size_full()
        .bg(black())
        .child(
            picture(Art::Wide)
                .size_full()
                .object_fit(ObjectFit::Contain),
        )
        .child(div().absolute().inset_0().bg(black().opacity(0.35)))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(rem(160.))
                .bg(shade(0.7)),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(rem(200.))
                .bg(shade(0.)),
        )
        .child(
            row()
                .absolute()
                .top(rem(TITLE_BAR + 8.))
                .left_0()
                .w_full()
                .px(rem(inset))
                .gap(rem(16.))
                .child(control(
                    ui,
                    "close-video",
                    "arrow_back",
                    "Back",
                    48.,
                    |app| app.player_open = false,
                ))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(white_text(TypeRole::TitleMedium, sample::video(1)).truncate())
                        .child(white_text(TypeRole::BodyMedium, sample::channel(1)).opacity(0.8)),
                )
                .child(control(
                    ui,
                    "video-options",
                    "more_vert",
                    "Options",
                    48.,
                    |app| app.ask(crate::app::Dialog::Quality),
                )),
        )
        .child(
            row()
                .absolute()
                .inset_0()
                .justify_center()
                .gap(rem(32.))
                .child(control(
                    ui,
                    "replay",
                    "replay_10",
                    "Back 10 seconds",
                    64.,
                    |_| {},
                ))
                .child(play_button(app, ui))
                .child(control(
                    ui,
                    "forward",
                    "forward_10",
                    "Forward 10 seconds",
                    64.,
                    |_| {},
                )),
        )
        .child(
            row()
                .absolute()
                .bottom(rem(24.))
                .left_0()
                .w_full()
                .px(rem(inset))
                .gap(rem(16.))
                .child(white_text(TypeRole::LabelLarge, "3:01").flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(MaterialSlider::new(&app.video_position, "Position")),
                )
                .child(white_text(TypeRole::LabelLarge, "12:57").flex_shrink_0()),
        )
}

/// A Short in the middle of the window, as tall as fits.
pub fn shorts(app: &SomeApp, ui: &Ui) -> Div {
    let height = (ui.height - TITLE_BAR - 16.).min((ui.width - 32.) * 16. / 9.);
    let width = height * 9. / 16.;
    let liked = app.is_on("short-liked");
    let beside = ui.width >= MEDIUM;
    let side_actions = column()
        .gap(rem(16.))
        .child(control(
            ui,
            "like-short",
            if liked { "heart_check" } else { "favorite" },
            "Like",
            48.,
            |app| app.toggle("short-liked"),
        ))
        .child(control(ui, "share-short", "share", "Share", 48., |_| {}))
        .child(control(
            ui,
            "short-options",
            "more_vert",
            "Options",
            48.,
            |app| app.ask(crate::app::Dialog::AddToPlaylist),
        ));
    let steps = column()
        .gap(rem(16.))
        .child(control(
            ui,
            "previous-short",
            "keyboard_arrow_up",
            "Previous",
            56.,
            |_| {},
        ))
        .child(control(
            ui,
            "next-short",
            "keyboard_arrow_down",
            "Next",
            56.,
            |_| {},
        ));
    div()
        .relative()
        .size_full()
        .bg(black())
        .child(
            picture(Art::Backdrop)
                .absolute()
                .inset_0()
                .size_full()
                .opacity(0.35),
        )
        .child(
            row()
                .absolute()
                .inset_0()
                .pt(rem(TITLE_BAR))
                .justify_center()
                .items_end()
                .pb(rem(16.))
                .gap(rem(16.))
                .child(
                    div()
                        .relative()
                        .w(rem(width))
                        .h(rem(height))
                        .flex_shrink_0()
                        .child(short_card(0))
                        .child(
                            // On the picture where there is no room beside it.
                            side_actions
                                .absolute()
                                .right(rem(if beside { -64. } else { 12. }))
                                .bottom(rem(if beside { 0. } else { 96. })),
                        ),
                ),
        )
        .when(beside, |player| {
            player.child(
                column()
                    .absolute()
                    .right(rem(24.))
                    .top_0()
                    .bottom_0()
                    .justify_center()
                    .child(steps),
            )
        })
        .child(
            div()
                .absolute()
                .top(rem(TITLE_BAR + 8.))
                .left(rem(16.))
                .child(control(
                    ui,
                    "close-short",
                    "arrow_back",
                    "Back",
                    48.,
                    |app| app.player_open = false,
                )),
        )
}
