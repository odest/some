use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};

use super::music_player::play_symbol;
use crate::{
    app::{Dialog, Panel, SomeApp},
    dimens::*,
    media::{self, By, Media},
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
/// The example video's length, in seconds.
const LENGTH: f32 = 777.;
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

/// The full-window player of a phone's layout.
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
            white_text(TypeRole::TitleMedium, app.video.title.clone())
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
        .child(cover(app.video.thumbnail.as_deref(), 0.).size_full())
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
        .when(app.skipped, |player| {
            // Above the timeline.
            player.child(
                skip_notice(ui)
                    .bottom(rem(104.))
                    .left_0()
                    .right_0()
                    .justify_center(),
            )
        })
}

/// The chapter's name over the seek bar, with the times at its ends.
fn timeline(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let at = position(&app.video_position, cx);
    let chapter = CHAPTERS[chapter_at(at)].2;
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
                .child(time(time_at(at, LENGTH)))
                .child(chapters_bar(app, cx))
                .child(time(time_at(100., LENGTH))),
        )
}

fn chapter_at(position: f32) -> usize {
    CHAPTERS
        .iter()
        .rposition(|(start, ..)| *start <= position)
        .unwrap_or(0)
}

/// The seek bar, cut at the chapters and with the sponsored part marked.
fn chapters_bar(app: &SomeApp, cx: &App) -> Div {
    seek_bar(
        &app.video_position,
        CHAPTERS.map(|(start, ..)| start),
        Some(SPONSOR),
        white().opacity(0.3),
        cx,
    )
}

/// Says what was skipped, and offers it back.
fn skip_notice(ui: &Ui) -> Div {
    row().absolute().child(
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

/// The options that are open, or the chapters: their title and what they list. `actions` puts
/// what can be done with the video under its settings.
fn panel_content(
    app: &SomeApp,
    ui: &Ui,
    panel: Panel,
    actions: bool,
    cx: &App,
) -> (&'static str, Div) {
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
    match panel {
        Panel::Options => ("Options", options(app, ui, actions)),
        Panel::Speed => ("Playback speed", choices("speed", &SPEEDS, 3)),
        Panel::Quality => ("Quality", choices("video-quality", &QUALITIES, 0)),
        Panel::Audio => ("Audio", choices("audio", &AUDIO, 0)),
        Panel::Subtitles => ("Subtitles", choices("subtitles", &SUBTITLES, 0)),
        Panel::Chapters => ("Chapters", chapters(app, ui, cx)),
    }
}

fn panel_bar(ui: &Ui, panel: Panel, title: &'static str) -> Div {
    row()
        .w_full()
        .flex_shrink_0()
        .px(rem(12.))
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
        )
}

/// The player's options, or its chapters, over a phone's layout.
pub fn panel(app: &SomeApp, ui: &Ui, cx: &App) -> MaterialSideSheet {
    let shut = ui.on(|app, _: &(), _, _| app.panel = None);
    let sheet = MaterialSideSheet::new("video-panel")
        .open(!ui.wide && app.player_open && app.panel.is_some())
        .modal(true)
        .width(rems(25.))
        .label("Options")
        .on_dismiss(move |window, cx| shut(&(), window, cx));
    let Some(panel) = app.panel.filter(|_| !ui.wide) else {
        return sheet;
    };
    let (title, content) = panel_content(app, ui, panel, true, cx);
    sheet.child(
        column()
            .size_full()
            // Under the window's own buttons, which lie over the sheet's top.
            .pt(rem(TITLE_BAR))
            .child(panel_bar(ui, panel, title))
            .child(scroll_area(
                ui,
                title,
                div().px(rem(16.)).pb(rem(24.)).child(content),
            )),
    )
}

/// The same on a wide window: a card over the player's corner, above the button that opened it.
fn panel_card(
    app: &SomeApp,
    ui: &Ui,
    room: f32,
    actions: bool,
    bottom: f32,
    cx: &App,
) -> Option<Div> {
    let panel = app.panel?;
    let (title, content) = panel_content(app, ui, panel, actions, cx);
    let card = column()
        .id("panel-card")
        .absolute()
        .right(rem(16.))
        .bottom(rem(bottom))
        .w(rem(320.))
        .max_h(rem((room - bottom - 16.).max(160.)))
        .py(rem(8.))
        .rounded(rem(CONTAINER_CORNER))
        .shadow_lg()
        .occlude()
        .overflow_y_scroll()
        .bg(color(ColorRole::SURFACE_CONTAINER_LOW))
        .child(panel_bar(ui, panel, title))
        .child(div().px(rem(12.)).pb(rem(8.)).child(content));
    Some(
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("panel-shut")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_click(ui.act(|app, _, _| app.panel = None)),
            )
            .child(card),
    )
}

/// From the picture's foot to a panel over it, which leaves the controls clear.
const PANEL_FOOT: f32 = 72.;

/// The picture with its controls over its foot, which show under the pointer and while it is
/// paused. `height` is how high it is drawn.
fn stage(app: &SomeApp, ui: &Ui, height: f32, cx: &App) -> Div {
    let button =
        |id: &'static str, symbol: &'static str, label: &'static str, act: fn(&mut SomeApp)| {
            tip(picture_button(ui, id, symbol, label, act), id, label)
                .placement(gpui_base::Placement::Top)
        };
    let (symbol, label) = play_symbol(app);
    let at = position(&app.video_position, cx);
    let full = app.full;
    let foot = row()
        .w_full()
        .gap(rem(4.))
        .child(button("play-video", symbol, label, |app| {
            app.playing = !app.playing
        }))
        .child(button("replay", "replay_10", "Back 10 seconds", |_| {}))
        .child(button(
            "forward",
            "forward_10",
            "Forward 10 seconds",
            |_| {},
        ))
        .child(
            white_text(
                TypeRole::LabelLarge,
                format!("{} / {}", time_at(at, LENGTH), time_at(100., LENGTH)),
            )
            .flex_shrink_0()
            .px(rem(8.)),
        )
        .child(
            row()
                .relative()
                .min_w_0()
                .h(rem(40.))
                .px(rem(12.))
                .child(white_text(TypeRole::LabelLarge, CHAPTERS[chapter_at(at)].2).truncate())
                .child(icon("keyboard_arrow_right").size(rem(20.)).color(white()))
                .child(tap(
                    "chapters",
                    "Chapters",
                    all(20.),
                    ui.act(|app, _, _| app.panel = Some(Panel::Chapters)),
                )),
        )
        .child(div().flex_1())
        .child(button("video-options", "settings", "Options", |app| {
            app.panel = Some(Panel::Options)
        }))
        .child(if full {
            button(
                "full-window",
                "fullscreen_exit",
                "Leave full window",
                |app| app.full = false,
            )
        } else {
            button("full-window", "fullscreen", "Full window", |app| {
                app.full = true
            })
        });
    let controls = column().size_full().justify_end().child(
        column()
            .w_full()
            .px(rem(12.))
            .pt(rem(48.))
            .pb(rem(4.))
            .when(!full, |foot| foot.rounded_b(rem(COVER_CORNER)))
            .bg(image_shade())
            .child(
                actions().w_full().child(
                    div()
                        .w_full()
                        .px(rem(4.))
                        .child(row().child(chapters_bar(app, cx))),
                ),
            )
            .child(actions().w_full().child(foot)),
    );
    let shown = !app.playing || app.panel.is_some();
    div()
        .relative()
        .w_full()
        .h(rem(height))
        .flex_shrink_0()
        .when(full, |stage| stage.bg(black()))
        .child(
            cover(
                app.video.thumbnail.as_deref(),
                if full { 0. } else { COVER_CORNER },
            )
            .size_full(),
        )
        .child(
            div()
                .id("stage")
                .debug_selector(|| "stage".into())
                .absolute()
                .inset_0()
                .on_click(ui.act(|app, _, _| app.playing = !app.playing)),
        )
        .child(reveal(move || controls).always(shown))
        .when(app.skipped, |stage| {
            // In the corner that stays where it is while the window changes its size.
            stage.child(
                skip_notice(ui)
                    .top(rem(if full { TOP_BAR } else { 16. }))
                    .left(rem(16.)),
            )
        })
        .when(full, |stage| {
            // Below the window's buttons.
            stage.children(panel_card(app, ui, height - TOP_BAR, true, PANEL_FOOT, cx))
        })
}

/// The video over the whole of a wide window.
pub fn full(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let top = row()
        .absolute()
        .top_0()
        .left_0()
        .right(rem(150.))
        .h(rem(TOP_BAR))
        .px(rem(8.))
        .gap(rem(4.))
        .child(title_bar_control(div()).child(picture_button(
            ui,
            "leave-full",
            "arrow_back",
            "Back",
            |app| app.full = false,
        )))
        .child(
            white_text(TypeRole::TitleMedium, app.video.title.clone())
                .flex_1()
                .truncate(),
        );
    div()
        .size_full()
        .bg(black())
        .child(stage(app, ui, ui.height, cx))
        .child(top)
}

/// The page of the playing video on a wide window: the picture, what it is, and what can be done
/// with it, with the chapters beside them where there is room.
pub fn watch(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    /// The width from which the chapters lie beside the video.
    const BESIDE: f32 = 860.;
    /// The width from which the buttons lie beside the channel rather than under it.
    const ONE_ROW: f32 = 480.;
    /// The height under which a panel over the picture would show too little of itself.
    const PANEL_ROOM: f32 = 480.;
    let two = ui.width >= BESIDE;
    let gap = 24.;
    let width = if two {
        ui.width - SIDE_PANE - 2. * gap
    } else {
        ui.width - 2. * gap
    };
    // Over the room of the title and the buttons.
    let fit = |words: f32| (width * 9. / 16.).min(ui.height - gap - words).max(180.);
    let mut height = fit(148.);
    if height * 16. / 9. < ONE_ROW {
        height = fit(196.);
    }
    let width = height * 16. / 9.;
    let act =
        |id: &'static str, symbol: &'static str, label: &'static str, message: &'static str| {
            let press = ui.act(move |app, _, cx| {
                if message.is_empty() {
                    app.ask(Dialog::AddToPlaylist);
                } else {
                    app.say(message, cx);
                }
            });
            (id, symbol, label, press)
        };
    let buttons = [
        act("like-video", "favorite", "Like", "Liked"),
        act("later", "schedule", "Watch later", "Saved to Watch later"),
        act("add-video", "library_add", "Add to playlist", ""),
        act("share-video", "share", "Share", "Link copied"),
    ];
    // Only the first keeps its label where they would run out of room.
    let labels = if width >= 860. { 4 } else { 1 };
    let buttons = buttons
        .into_iter()
        .enumerate()
        .map(|(index, (id, symbol, label, press))| {
            if index < labels {
                material_button(id, ButtonVariant::Tonal)
                    .icon(icon(symbol))
                    .child(label)
                    .on_click(press)
                    .into_any_element()
            } else {
                let button = IconButton::new(id, icon(symbol), label)
                    .variant(IconButtonVariant::Tonal)
                    .on_click(press);
                tip(button, id, label).into_any_element()
            }
        });
    let download = menu_button(
        ui,
        "download-video",
        icon("download"),
        "Download",
        app.open_menu == Some("download-video"),
        [
            ("smart_display", "Download as video"),
            ("music_note", "Download as music"),
        ]
        .map(|(symbol, label)| {
            MaterialMenuItem::new(label)
                .leading(menu_icon(icon(symbol)))
                .on_click(ui.act(|app, _, cx| app.say("Downloading", cx)))
        }),
    );
    let by = Media::Video(app.video.clone()).channel();
    let by = by.as_ref();
    let channel = row()
        .relative()
        .min_w_0()
        .gap(rem(12.))
        .p(rem(4.))
        .pr(rem(16.))
        .children(by.map(|by| avatar(by.picture.as_deref(), by.seed(), 40.)))
        .child(
            column()
                .min_w_0()
                .children(by.map(|by| {
                    line(
                        TypeRole::TitleMedium,
                        ColorRole::ON_SURFACE,
                        by.name.clone(),
                    )
                }))
                .child(line(
                    TypeRole::BodySmall,
                    ColorRole::ON_SURFACE_VARIANT,
                    media::details(&app.video),
                )),
        )
        .children(by.and_then(By::page).map(|page| {
            tap(
                "video-channel",
                "Go to channel",
                all(COVER_CORNER),
                ui.open(page),
            )
        }));
    let words = column()
        .w_full()
        .gap(rem(8.))
        .child(line(
            TypeRole::HeadlineSmall,
            ColorRole::ON_SURFACE,
            app.video.title.clone(),
        ))
        .map(|words| {
            let channel = row().min_w_0().ml(rem(-4.)).child(channel);
            let buttons = row().gap(rem(8.)).children(buttons).child(download);
            if width < ONE_ROW {
                words.child(channel).child(buttons)
            } else {
                words.child(
                    row()
                        .w_full()
                        .gap(rem(8.))
                        .child(channel.flex_1())
                        .child(buttons.flex_shrink_0()),
                )
            }
        });
    let main = column()
        .w(rem(width))
        .flex_shrink_0()
        .h_full()
        .gap(rem(16.))
        .child(stage(app, ui, height, cx))
        .child(words);
    let side = two.then(|| {
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(header("Chapters"))
            .child(scroll_area(
                ui,
                "watch-chapters",
                chapters(app, ui, cx).pb(rem(gap)),
            ))
    });
    // Over the page rather than the picture alone, so that a small video doesn't cut it short.
    let panel_foot = if height < PANEL_ROOM {
        16.
    } else {
        ui.height - gap - height + PANEL_FOOT
    };
    let panel = (!app.full)
        .then(|| panel_card(app, ui, ui.height, false, panel_foot, cx))
        .flatten();
    div()
        .size_full()
        .relative()
        .flex()
        .gap(rem(gap))
        .pl(rem(gap))
        .pr(rem(if two { 12. } else { gap }))
        .pt(rem(gap))
        .child(main)
        .children(side)
        // Its card is by the right edge of what holds it: the picture's.
        .children(panel.map(|panel| {
            div()
                .absolute()
                .inset_0()
                .right(rem(ui.width - gap - width))
                .child(panel)
        }))
}

fn options(app: &SomeApp, ui: &Ui, with_actions: bool) -> Div {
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
        .children(with_actions.then(|| {
            segments(actions.len(), |index, corners| {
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
            })
        }))
}

fn chapters(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let current = chapter_at(position(&app.video_position, cx));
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
        let frame = cover(app.video.thumbnail.as_deref(), 12.)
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

/// The Shorts one above the other, each `height` dp high in the middle of the player. The wheel, a
/// touchpad, and the arrow keys go from one to the next.
fn shorts_pager(
    app: &SomeApp,
    ui: &Ui,
    height: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let at = motion::token_value(
        ("short-at", app.shorts_opened),
        app.short as f32,
        MotionToken::DefaultSpatial,
        window,
        cx,
    )
    .max(0.);
    let last = app.shorts.len().saturating_sub(1);
    let shown = at.floor() as usize..=(at.ceil() as usize).min(last);
    div()
        .id("shorts")
        .debug_selector(|| "shorts".into())
        .absolute()
        .inset_0()
        .overflow_hidden()
        .on_scroll(ui.on(|app, event: &ScrollEvent, _, _| app.scroll_shorts(event.delta)))
        .children(shown.map(|index| {
            row()
                .absolute()
                .left_0()
                .top(rem((index as f32 - at) * ui.height))
                .w_full()
                .h(rem(ui.height))
                .justify_center()
                .child(short(app, ui, index, height))
        }))
}

/// Short `index`, `height` dp high.
fn short(app: &SomeApp, ui: &Ui, index: usize, height: f32) -> Div {
    let Some(video) = app.shorts.get(index).and_then(Media::video) else {
        return div();
    };
    let picture = video.thumbnail.as_deref();
    div()
        .relative()
        .w(rem(height * 9. / 16.))
        .h(rem(height))
        .flex_shrink_0()
        .child(cover(picture, if ui.wide { CONTAINER_CORNER } else { 0. }).size_full())
        .child(
            column()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(rem(160.))
                .justify_end()
                .when(ui.wide, |foot| foot.rounded_b(rem(CONTAINER_CORNER)))
                .bg(image_shade())
                .child(
                    column()
                        .w_full()
                        .px(rem(if ui.wide { 20. } else { 12. }))
                        .pb(rem(12.))
                        .gap(rem(4.))
                        .child(
                            white_text(
                                TypeRole::TitleSmall,
                                video.channel.clone().unwrap_or_default(),
                            )
                            .truncate(),
                        )
                        .child(
                            white_text(TypeRole::BodyMedium, video.title.clone())
                                .line_clamp(2)
                                .text_ellipsis(),
                        ),
                )
                .child(
                    div()
                        .h(rem(4.))
                        // Clear of the round corners.
                        .when(ui.wide, |bar| bar.mx(rem(20.)).mb(rem(12.)).rounded_full())
                        .bg(white().opacity(0.3))
                        .child(div().w(relative(0.4)).h_full().rounded_full().bg(white())),
                ),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .id(("short", index))
                .on_click(ui.act(|app, _, _| app.playing = !app.playing)),
        )
        .when(!app.playing && index == app.short, |short| {
            short.child(
                row()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .child(play_button(app, ui, IconButtonVariant::Tonal)),
            )
        })
}

/// A Short on a phone's layout, as tall as the window.
pub fn shorts(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    let height = ui.height.min(ui.width * 16. / 9.);
    div()
        .relative()
        .size_full()
        .bg(black())
        .child(shorts_pager(app, ui, height, window, cx))
        // Keeps the white buttons readable over a light picture.
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(rem(TITLE_BAR + 96.))
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(black().opacity(0.6), 0.),
                    gpui::linear_color_stop(black().opacity(0.), 1.),
                )),
        )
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

/// A Short on a wide window: in the middle of the page, with its buttons beside it.
pub fn shorts_page(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    const MARGIN: f32 = 16.;
    let height = ui.height - 2. * MARGIN;
    let button = |id: &'static str,
                  symbol: &'static str,
                  label: &'static str,
                  act: fn(&mut SomeApp, &mut Context<SomeApp>)| {
        let button = IconButton::new(id, icon(symbol), label)
            .variant(IconButtonVariant::Tonal)
            .button_size(ButtonSize::Medium)
            .disabled(
                id == "previous-short" && app.short == 0
                    || id == "next-short" && app.short + 1 >= app.shorts.len(),
            )
            .on_click(ui.act(move |app, _, cx| act(app, cx)));
        tip(button, id, label).placement(gpui_base::Placement::Right)
    };
    let buttons = column()
        .h_full()
        .justify_between()
        .child(
            column()
                .gap(rem(8.))
                .child(button(
                    "previous-short",
                    "keyboard_arrow_up",
                    "Previous",
                    |app, _| app.turn_short(-1),
                ))
                .child(button(
                    "next-short",
                    "keyboard_arrow_down",
                    "Next",
                    |app, _| app.turn_short(1),
                )),
        )
        .child(
            column()
                .gap(rem(8.))
                .child(button("like-short", "favorite", "Like", |app, cx| {
                    app.say("Liked", cx)
                }))
                .child(button(
                    "add-short",
                    "library_add",
                    "Add to playlist",
                    |app, _| app.ask(Dialog::AddToPlaylist),
                ))
                .child(button("share-short", "share", "Share", |app, cx| {
                    app.say("Link copied", cx)
                }))
                .child(button("short-options", "more_vert", "Options", |app, _| {
                    app.panel = Some(Panel::Options)
                })),
        );
    div()
        .relative()
        .size_full()
        .child(shorts_pager(app, ui, height, window, cx))
        .child(
            div()
                .absolute()
                .top(rem(MARGIN))
                .bottom(rem(MARGIN))
                .left(relative(0.5))
                .ml(rem(height * 9. / 32. + 16.))
                .child(buttons),
        )
        .children(panel_card(app, ui, ui.height, true, MARGIN, cx))
}
