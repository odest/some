use gpui_base::slider::SliderValue;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::music_player::play_symbol;
use crate::{
    app::{Dialog, Panel, SomeApp},
    art::{Art, picture},
    dimens::*,
    sample,
    ui::*,
};

/// The chapters of the example video: where they start in percent of its length, when that is,
/// and their names.
const CHAPTERS: [(f32, &str, &str); 5] = [
    (0., "0:00", "Introduction"),
    (14., "1:48", "The example so far"),
    (38., "4:55", "A longer example chapter title"),
    (61., "7:54", "What comes next"),
    (87., "11:16", "Closing words"),
];
/// A part a sponsor paid for, in percent.
const SPONSOR: (f32, f32) = (46., 55.);

fn white_text(role: TypeRole, content: impl Into<SharedString>) -> Div {
    type_role(div(), role)
        .min_w_0()
        .text_color(white())
        .child(content.into())
}

/// A button straight on the picture.
fn picture_button(
    ui: &Ui,
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    act: impl Fn(&mut SomeApp) + 'static,
) -> Div {
    row()
        .relative()
        .size(rem(48.))
        .flex_shrink_0()
        .justify_center()
        .rounded_full()
        .hover(|button| button.bg(white().opacity(0.1)))
        .child(icon(symbol).size(rem(24.)).color(white()))
        .child(tap(id, label, all(24.), ui.act(move |app, _, _| act(app))))
}

fn play_button(app: &SomeApp, ui: &Ui, variant: IconButtonVariant) -> IconButton {
    let (symbol, label) = play_symbol(app);
    IconButton::new("play-video", filled(symbol), label)
        .variant(variant)
        .button_size(ButtonSize::Large)
        .width(IconButtonWidth::Wide)
        .on_click(ui.act(|app, _, _| app.playing = !app.playing))
}

pub fn player(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let skip = |id: &'static str, symbol: &'static str, label: &'static str| {
        IconButton::new(id, filled(symbol), label)
            .variant(IconButtonVariant::Tonal)
            .button_size(ButtonSize::Medium)
            .on_click(ui.act(|_, _, _| {}))
    };
    let top = row()
        .absolute()
        .top(rem(TITLE_BAR))
        .left_0()
        .w_full()
        .px(rem(8.))
        .gap(rem(4.))
        .child(picture_button(
            ui,
            "close-video",
            "arrow_back",
            "Back",
            |app| app.player_open = false,
        ))
        .child(
            white_text(TypeRole::TitleMedium, sample::video(1))
                .flex_1()
                .truncate(),
        )
        .child(picture_button(
            ui,
            "video-options",
            "more_vert",
            "Options",
            |app| app.panel = Some(Panel::Options),
        ));
    div()
        .relative()
        .size_full()
        .bg(black())
        .child(
            picture(Art::Wide)
                .size_full()
                .object_fit(ObjectFit::Contain),
        )
        .child(div().absolute().inset_0().bg(black().opacity(0.5)))
        .child(top)
        .child(
            row()
                .absolute()
                .inset_0()
                .justify_center()
                .gap(rem(24.))
                .child(skip("replay", "replay_10", "Back 10 seconds"))
                .child(play_button(app, ui, IconButtonVariant::Filled))
                .child(skip("forward", "forward_10", "Forward 10 seconds")),
        )
        .child(timeline(app, ui, cx))
        .when(app.skipped, |player| player.child(skip_notice(ui)))
}

/// The chapter's name over the seek bar, with the times at its ends.
fn timeline(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let at = position(app, cx);
    let chapter = CHAPTERS[chapter_at(at)].2;
    let seconds = (at / 100. * (12. * 60. + 57.)) as u32;
    let time = |time: String| white_text(TypeRole::LabelLarge, time).flex_shrink_0();
    column()
        .absolute()
        .bottom(rem(16.))
        .left_0()
        .w_full()
        .px(rem(16.))
        .child(
            row().child(
                row()
                    .relative()
                    .h(rem(40.))
                    .pr(rem(8.))
                    .child(white_text(TypeRole::LabelLarge, chapter))
                    .child(icon("keyboard_arrow_right").size(rem(20.)).color(white()))
                    .child(tap(
                        "chapters",
                        "Chapters",
                        all(20.),
                        ui.act(|app, _, _| app.panel = Some(Panel::Chapters)),
                    )),
            ),
        )
        .child(
            row()
                .w_full()
                .gap(rem(12.))
                .child(time(format!("{}:{:02}", seconds / 60, seconds % 60)))
                .child(seek_bar(app, at))
                .child(time("12:57".into())),
        )
}

fn chapter_at(position: f32) -> usize {
    CHAPTERS
        .iter()
        .rposition(|(start, ..)| *start <= position)
        .unwrap_or(0)
}

fn position(app: &SomeApp, cx: &App) -> f32 {
    match app.video_position.read(cx).value() {
        SliderValue::Single(at) => at,
        SliderValue::Range(at, _) => at,
    }
}

/// A thin track cut at the chapters, with the sponsored part marked. The library's slider lies
/// over it unseen and does the seeking.
fn seek_bar(app: &SomeApp, at: f32) -> Div {
    const TRACK: f32 = 4.;
    const THUMB: f32 = 20.;
    /// Half the room around the thumb, in percent.
    const CLEAR: f32 = 0.4;
    let pill = |from: f32, to: f32, ink: Hsla| {
        div()
            .absolute()
            .left(relative(from / 100.))
            .w(relative((to - from).max(0.) / 100.))
            .top(rem((THUMB - TRACK) / 2.))
            .h(rem(TRACK))
            .rounded_full()
            .bg(ink)
    };
    let primary: Hsla = color(ColorRole::PRIMARY).into();
    let ends = CHAPTERS
        .iter()
        .skip(1)
        .map(|(start, ..)| *start)
        .chain([100.]);
    let mut bar = div().relative().w_full().h(rem(THUMB));
    for ((start, ..), end) in CHAPTERS.iter().zip(ends) {
        // The gap between chapters.
        let end = if end < 100. { end - 0.2 } else { end };
        if *start < at - CLEAR {
            bar = bar.child(pill(*start, end.min(at - CLEAR), primary));
        }
        if end > at + CLEAR {
            bar = bar.child(pill(start.max(at + CLEAR), end, white().opacity(0.3)));
        }
    }
    let (from, to) = SPONSOR;
    let ahead = if at > to { white() } else { primary };
    bar = bar.child(pill(from, to, ahead)).child(
        div()
            .absolute()
            .left(relative(at / 100.))
            .ml(rem(-2.))
            .top_0()
            .w(rem(4.))
            .h_full()
            .rounded_full()
            .bg(primary),
    );
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(rem(44.))
        .child(row().absolute().inset_0().child(bar))
        .child(
            row()
                .absolute()
                .inset_0()
                .opacity(0.)
                .child(MaterialSlider::new(&app.video_position, "Position")),
        )
}

/// Says what was skipped, and offers it back.
fn skip_notice(ui: &Ui) -> Div {
    row()
        .absolute()
        .bottom(rem(120.))
        .left_0()
        .right_0()
        .justify_center()
        .child(
            row()
                .occlude()
                .pl(rem(16.))
                .pr(rem(4.))
                .h(rem(48.))
                .gap(rem(8.))
                .rounded_full()
                .bg(color(ColorRole::INVERSE_SURFACE))
                .child(text(
                    TypeRole::LabelLarge,
                    ColorRole::INVERSE_ON_SURFACE,
                    "Sponsor skipped",
                ))
                .child(
                    row()
                        .relative()
                        .h(rem(40.))
                        .px(rem(12.))
                        .child(text(
                            TypeRole::LabelLarge,
                            ColorRole::INVERSE_PRIMARY,
                            "Undo",
                        ))
                        .child(tap(
                            "undo-skip",
                            "Undo",
                            all(20.),
                            ui.act(|app, _, _| app.skipped = false),
                        )),
                ),
        )
}

const SPEEDS: [&str; 8] = [
    "0.25x", "0.5x", "0.75x", "Normal", "1.25x", "1.5x", "1.75x", "2x",
];
const QUALITIES: [&str; 7] = ["Auto", "2160p", "1440p", "1080p60", "720p", "480p", "360p"];
const AUDIO: [&str; 2] = ["Original", "English"];
const SUBTITLES: [&str; 3] = ["Off", "English", "Turkish"];

/// The player's options, or its chapters, at the side of the video.
pub fn panel(app: &SomeApp, ui: &Ui, cx: &App) -> MaterialSideSheet {
    let shut = ui.on(|app, _: &(), _, _| app.panel = None);
    let sheet = MaterialSideSheet::new("video-panel")
        .open(app.player_open && app.panel.is_some())
        .modal(true)
        .width(rems(25.))
        .label("Options")
        .on_dismiss(move |window, cx| shut(&(), window, cx));
    let Some(panel) = app.panel else {
        return sheet;
    };
    let choices = |group: &'static str, options: &'static [&'static str], first: usize| {
        let picked = app.picked(group).unwrap_or(first);
        segments(options.len(), |index, corners| {
            let selected = index == picked;
            icon_row(
                (group, index),
                if selected {
                    "radio_button_checked"
                } else {
                    "radio_button_unchecked"
                },
                options[index],
            )
            .title_role(TypeRole::BodyLarge)
            .corners(corners)
            .selected(selected)
            .on_click(ui.act(move |app, _, _| {
                app.pick(group, index);
                app.panel = Some(Panel::Options);
            }))
        })
    };
    let (title, content) = match panel {
        Panel::Options => ("Options", options(app, ui)),
        Panel::Speed => ("Playback speed", choices("speed", &SPEEDS, 3)),
        Panel::Quality => ("Quality", choices("video-quality", &QUALITIES, 0)),
        Panel::Audio => ("Audio", choices("audio", &AUDIO, 0)),
        Panel::Subtitles => ("Subtitles", choices("subtitles", &SUBTITLES, 0)),
        Panel::Chapters => ("Chapters", chapters(app, ui, cx)),
    };
    // Under the window's own buttons, which lie over the sheet's top.
    let bar = row()
        .w_full()
        .flex_shrink_0()
        .pt(rem(TITLE_BAR))
        .px(rem(16.))
        .pb(rem(8.))
        .when(!matches!(panel, Panel::Options | Panel::Chapters), |bar| {
            bar.child(
                IconButton::new("panel-back", icon("arrow_back"), "Back")
                    .on_click(ui.act(|app, _, _| app.panel = Some(Panel::Options))),
            )
        })
        .child(header(title).flex_1().min_w_0().px(rem(8.)))
        .child(
            IconButton::new("panel-close", icon("close"), "Close")
                .on_click(ui.act(|app, _, _| app.panel = None)),
        );
    sheet.child(
        column().size_full().child(bar).child(
            div()
                .id("panel")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(rem(16.))
                .pb(rem(24.))
                .child(content),
        ),
    )
}

fn options(app: &SomeApp, ui: &Ui) -> Div {
    let settings = [
        ("speed", "Playback speed", &SPEEDS[..], 3, Panel::Speed),
        (
            "video-quality",
            "Quality",
            &QUALITIES[..],
            0,
            Panel::Quality,
        ),
        ("audio", "Audio", &AUDIO[..], 0, Panel::Audio),
        (
            "subtitles",
            "Subtitles",
            &SUBTITLES[..],
            0,
            Panel::Subtitles,
        ),
    ];
    let symbols = ["speed", "high_quality", "graphic_eq", "subtitles"];
    let actions = [
        ("favorite", "Like", "Liked"),
        ("schedule", "Save to Watch later", "Saved to Watch later"),
        ("library_add", "Add to playlist", ""),
        ("smart_display", "Download as video", "Downloading"),
        ("music_note", "Download as music", "Downloading"),
        ("share", "Share", "Link copied"),
    ];
    column()
        .w_full()
        .gap(rem(16.))
        .child(segments(settings.len(), |index, corners| {
            let (group, title, options, first, panel) = settings[index];
            icon_row(("option", index), symbols[index], title)
                .title_role(TypeRole::BodyLarge)
                .details(options[app.picked(group).unwrap_or(first)])
                .corners(corners)
                .on_click(ui.act(move |app, _, _| app.panel = Some(panel)))
        }))
        .child(segments(actions.len(), |index, corners| {
            let (symbol, title, message) = actions[index];
            icon_row(("action", index), symbol, title)
                .title_role(TypeRole::BodyLarge)
                .corners(corners)
                .on_click(ui.act(move |app, _, cx| {
                    app.panel = None;
                    if message.is_empty() {
                        app.ask(Dialog::AddToPlaylist);
                    } else {
                        app.say(message, cx);
                    }
                }))
        }))
}

fn chapters(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let current = chapter_at(position(app, cx));
    segments(CHAPTERS.len(), |index, corners| {
        let (start, time, title) = CHAPTERS[index];
        let playing = index == current;
        let (pill, ink) = if playing {
            (ColorRole::PRIMARY, ColorRole::ON_PRIMARY)
        } else {
            (
                ColorRole::SURFACE_CONTAINER_HIGHEST,
                ColorRole::ON_SURFACE_VARIANT,
            )
        };
        let frame = cover(Art::WideSmall, 12.)
            .w(rem(96.))
            .h(rem(54.))
            .when(playing, |frame| {
                frame.child(
                    row()
                        .absolute()
                        .inset_0()
                        .justify_center()
                        .rounded(rem(12.))
                        .bg(black().opacity(0.5))
                        .child(icon("graphic_eq").size(rem(24.)).color(white())),
                )
            });
        Row::new(("chapter", index), title, frame)
            .title_lines(2)
            // The playing one stands out from the group with round corners all around.
            .corners(if playing {
                all(CONTAINER_CORNER)
            } else {
                corners
            })
            .selected(playing)
            .ending(
                div()
                    .px(rem(8.))
                    .py(rem(4.))
                    .rounded_full()
                    .bg(color(pill))
                    .child(text(TypeRole::LabelMedium, ink, time)),
            )
            .on_click(ui.act(move |app, window, cx| {
                app.video_position
                    .update(cx, |at, cx| at.set_value(start, window, cx));
                app.panel = None;
            }))
    })
}

/// A Short in the middle of the window, as tall as it.
pub fn shorts(app: &SomeApp, ui: &Ui) -> Div {
    let height = ui.height.min(ui.width * 16. / 9.);
    let short = div()
        .relative()
        .w(rem(height * 9. / 16.))
        .h(rem(height))
        .flex_shrink_0()
        .child(picture(Art::Wide).size_full())
        .child(
            column()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(rem(160.))
                .justify_end()
                .bg(image_shade())
                .child(
                    column()
                        .w_full()
                        .px(rem(12.))
                        .pb(rem(12.))
                        .gap(rem(4.))
                        .child(white_text(TypeRole::TitleSmall, sample::channel(1)).truncate())
                        .child(
                            white_text(TypeRole::BodyMedium, sample::short(1))
                                .line_clamp(2)
                                .text_ellipsis(),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(rem(4.))
                        .bg(white().opacity(0.3))
                        .child(div().w(relative(0.4)).h_full().bg(white())),
                ),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .id("short")
                .on_click(ui.act(|app, _, _| app.playing = !app.playing)),
        )
        .when(!app.playing, |short| {
            short.child(
                row()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .child(play_button(app, ui, IconButtonVariant::Tonal)),
            )
        });
    div()
        .relative()
        .size_full()
        .bg(black())
        .child(row().absolute().inset_0().justify_center().child(short))
        .child(
            row()
                .absolute()
                .top(rem(TITLE_BAR))
                .left_0()
                .right_0()
                .px(rem(8.))
                .justify_between()
                .child(picture_button(
                    ui,
                    "close-short",
                    "arrow_back",
                    "Back",
                    |app| app.player_open = false,
                ))
                .child(picture_button(
                    ui,
                    "short-options",
                    "more_vert",
                    "Options",
                    |app| app.panel = Some(Panel::Options),
                )),
        )
}
