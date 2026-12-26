use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};
use some_core::{
    sponsorblock::{self, Skip},
    youtube::Storyboard,
};

use super::music_player::play_symbol;
use crate::{
    actions::Action,
    app::{Panel, Player, SomeApp},
    dimens::*,
    film::{Phase, Place, SPEEDS, STEP},
    media::{self, By, Media},
    pictures::{Form, picture},
    player::{Track, TrackKind},
    theme,
    tracks::{About, names},
    ui::*,
    words,
};

fn white_text(role: TypeRole, content: impl Into<SharedString>) -> Div {
    type_role(div(), role)
        .min_w_0()
        .text_color(white())
        .child(content.into())
}

/// A button straight on the picture, which it doesn't press too.
fn picture_button(
    ui: &Ui,
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    act: impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static,
) -> MaterialTooltip {
    let button = actions()
        .relative()
        .size(rem(48.))
        .flex_shrink_0()
        .justify_center()
        .rounded_full()
        .hover(|button| button.bg(white().opacity(0.1)))
        .child(icon(symbol).size(rem(24.)).color(white()))
        .child(tap(
            id,
            label,
            all(24.),
            ui.act(move |app, _, cx| act(app, cx)),
        ));
    tip(button, id, label)
}

fn play_button(app: &SomeApp, ui: &Ui, variant: IconButtonVariant) -> MaterialTooltip {
    let (symbol, label) = play_symbol(app);
    let play = IconButton::new("play-video", filled(symbol), label)
        .variant(variant)
        .button_size(ButtonSize::Large)
        .width(IconButtonWidth::Wide)
        .on_click(ui.act(|app, _, cx| app.toggle_play(cx)));
    tip(play, "play-video", label)
}

/// The video itself in corners of `corner` dp, or the picture for it until it is there. A click
/// pauses it, and it plays faster while it is held down.
fn screen(app: &SomeApp, ui: &Ui, poster: Div, corner: f32) -> Div {
    let film = &app.film;
    let fills = app.fills(ui.wide);
    let owner = ui.app.clone();
    let shown = ui.app.clone();
    // Asks for frames of the size they are drawn in, and follows the pointer whatever it is over.
    let watcher = canvas(
        move |bounds, window, cx| {
            let scale = window.scale_factor();
            let pixels = |length: Pixels| (f32::from(length) * scale).round() as u32;
            if let Some(app) = shown.upgrade() {
                let size = (pixels(bounds.size.width), pixels(bounds.size.height));
                app.read(cx).film.draw_in(Place { size, fills });
            }
        },
        move |bounds, _, window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && bounds.contains(&event.position) {
                    let _ = owner.update(cx, |app, cx| {
                        let rested = app.film.is_watched();
                        app.film.point();
                        if rested {
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0();
    let picture = match film.frame.clone() {
        Some(frame) => frame_view(frame, corner).into_any_element(),
        None => row()
            .size_full()
            .justify_center()
            .child(poster)
            .into_any_element(),
    };
    div()
        .absolute()
        .inset_0()
        .rounded(rem(corner))
        .when(film.is_seen(), |screen| screen.bg(black()))
        .child(picture)
        .child(watcher)
        .child(
            div()
                .id("stage")
                .debug_selector(|| "stage".into())
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    ui.on(|app, _: &MouseDownEvent, _, cx| app.hold_film(cx)),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    ui.on(|app, _: &MouseUpEvent, _, _| app.let_go_of_film()),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    ui.on(|app, _: &MouseUpEvent, _, _| app.let_go_of_film()),
                )
                .on_click(ui.act(|app, _, cx| {
                    // Not the end of holding it down.
                    if !app.film.was_held() {
                        app.toggle_play(cx);
                    }
                }))
                .when(app.can_zoom(ui.wide), |stage| {
                    stage
                        .on_pinch(ui.on(|app, event: &PinchEvent, _, cx| app.pinch(event, cx)))
                        .on_scroll(ui.on(|app, event: &ScrollEvent, window, cx| {
                            let distance = event.delta.pixel_delta(window.line_height()).y;
                            if event.modifiers.control && distance != px(0.) {
                                app.fill_window(distance > px(0.), cx);
                            }
                        }))
                }),
        )
        .children(film.is_held().then(|| {
            word(
                row()
                    .gap(rem(4.))
                    .child(white_text(TypeRole::LabelLarge, "2x"))
                    .child(filled("fast_forward").size(rem(20.)).color(white())),
            )
        }))
        .children(
            app.zoom
                .told()
                .map(|told| word(white_text(TypeRole::LabelLarge, told))),
        )
}

/// A word on what was just done, over the top of the picture.
fn word(word: Div) -> Div {
    row()
        .absolute()
        .top(rem(TITLE_BAR + 16.))
        .left_0()
        .right_0()
        .justify_center()
        .child(
            row()
                .h(rem(32.))
                .px(rem(12.))
                .rounded_full()
                .bg(black().opacity(0.6))
                .child(word),
        )
}

#[cfg(windows)]
pub fn frame_view(frame: crate::film::Picture, corner: f32) -> impl IntoElement {
    surface(frame).size_full().rounded(rem(corner))
}

#[cfg(not(windows))]
pub fn frame_view(_: crate::film::Picture, _: f32) -> impl IntoElement {
    div()
}

/// The picture for the video, as large as the video itself will be in `width` and `height` dp.
fn poster(app: &SomeApp, width: f32, height: f32, corner: f32) -> Div {
    let width = width.min(height * 16. / 9.);
    cover(app.film.video.thumbnail.as_deref(), corner)
        .w(rem(width))
        .h(rem(width * 9. / 16.))
}

/// What stands in the middle of the picture while nothing can be watched: that it loads, or why
/// it doesn't play.
fn notice(app: &SomeApp, ui: &Ui) -> Option<Div> {
    let film = &app.film;
    let middle = || {
        column()
            .absolute()
            .inset_0()
            .items_center()
            .justify_center()
    };
    if film.phase == Phase::Failed {
        let retry = material_button("retry-video", ButtonVariant::Tonal)
            .child(texts::retry())
            .on_click(ui.act(|app, _, cx| app.retry_film(cx)));
        return Some(
            middle()
                .p(rem(24.))
                .gap(rem(8.))
                .text_center()
                .bg(black().opacity(0.6))
                .child(white_text(TypeRole::TitleMedium, texts::video_load_error()))
                .child(
                    white_text(TypeRole::BodyMedium, texts::video_load_error_message())
                        .max_w(rem(400.)),
                )
                .child(actions().pt(rem(8.)).child(retry)),
        );
    }
    let waiting = film.is_waiting() && app.playing;
    waiting.then(|| {
        middle().child(LoadingIndicator::new("video-loading", texts::loading()).contained(true))
    })
}

/// Whether the controls show wherever the pointer is.
fn keeps_controls(app: &SomeApp) -> bool {
    !app.playing || app.panel.is_some() || app.film.scrub.is_some()
}

/// Whether anything shows over the video, rather than it alone once the pointer rests.
pub fn has_controls(app: &SomeApp) -> bool {
    keeps_controls(app) || !app.film.is_watched() || app.film.phase == Phase::Failed
}

/// The full-window player of a phone's layout.
pub fn player(app: &SomeApp, ui: &Ui) -> Div {
    let skip = |id: &'static str, symbol: &'static str, label: &'static str, seconds: f64| {
        let button = IconButton::new(id, filled(symbol), label)
            .variant(IconButtonVariant::Tonal)
            .button_size(ButtonSize::Medium)
            .on_click(ui.act(move |app, _, cx| app.step(seconds, cx)));
        tip(button, id, label)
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
            texts::back(),
            |app, _| app.close_player(),
        ))
        .child(
            white_text(TypeRole::TitleMedium, app.film.video.title.clone())
                .flex_1()
                .truncate(),
        )
        .child(picture_button(
            ui,
            "video-options",
            "more_vert",
            texts::options(),
            |app, _| app.panel = Some(Panel::Options),
        ));
    let notice = notice(app, ui);
    let middle = notice.is_none().then(|| {
        // The rest of the picture takes its own clicks, and leaves those at its top to the buttons
        // there.
        row().absolute().inset_0().justify_center().child(
            actions()
                .gap(rem(24.))
                .child(skip(
                    "replay",
                    "replay_10",
                    texts::player_seek_back(),
                    -STEP,
                ))
                .child(play_button(app, ui, IconButtonVariant::Filled))
                .child(skip(
                    "forward",
                    "forward_10",
                    texts::player_seek_forward(),
                    STEP,
                )),
        )
    });
    let failed = app.film.phase == Phase::Failed;
    let controls = div()
        .size_full()
        // Under the controls, and out of the way of what is under it.
        .bg(black().opacity(0.5))
        .child(top)
        .children(middle)
        .when(!failed, |controls| controls.child(timeline(app, ui)));
    let shown = has_controls(app);
    div()
        .relative()
        .size_full()
        .bg(black())
        .child(screen(app, ui, poster(app, ui.width, ui.height, 0.), 0.))
        // The buttons lie over it.
        .when(!shown, |player| player.children(self::notice(app, ui)))
        .when(shown, |player| {
            let whole = keeps_controls(app) || failed;
            player
                .children(notice)
                .child(reveal(move || controls).always(whole))
        })
        .when_some(app.film.skipped, |player, skip| {
            // Above the timeline and the chapter's name.
            player.child(skip_notice(ui, &skip).bottom(rem(108.)).right(rem(16.)))
        })
}

/// The seconds the video is in, in minutes and hours.
fn elapsed(app: &SomeApp) -> String {
    words::length(app.film.time() as u64)
}

fn whole_length(app: &SomeApp) -> String {
    words::length(app.film.length().round() as u64)
}

/// Says that the stream is live, and goes to what happens now. Its dot is red while that is what
/// shows.
pub fn live_button(app: &SomeApp, ui: &Ui, ink: Hsla) -> Div {
    let now = app.film.is_at_edge();
    let dot = if now {
        color(ColorRole::ERROR).into()
    } else {
        ink.opacity(0.6)
    };
    row()
        .relative()
        .h(rem(40.))
        .px(rem(12.))
        .gap(rem(6.))
        .flex_shrink_0()
        .child(div().size(rem(8.)).rounded_full().bg(dot))
        .child(
            type_role(div(), TypeRole::LabelLarge)
                .text_color(if now { ink } else { ink.opacity(0.6) })
                .child(texts::live_badge()),
        )
        .child(tap(
            "go-live",
            texts::player_go_live(),
            all(20.),
            ui.act(|app, _, cx| app.go_live(cx)),
        ))
}

/// The width of the page from which the chapters lie beside the video rather than over it.
const CHAPTERS_BESIDE: f32 = 860.;

/// Whether a wide window's page `width` dp wide has room for the chapters beside the video.
pub fn fits_chapters(app: &SomeApp, width: f32) -> bool {
    width >= CHAPTERS_BESIDE && !app.full && !app.film.chapters().is_empty()
}

/// The name of the chapter the video is in, which opens all of them, or closes them where they
/// are beside the video.
fn chapter_button(app: &SomeApp, ui: &Ui) -> Option<Div> {
    let chapter = app.film.chapters().get(app.film.chapter())?;
    let beside = ui.wide && fits_chapters(app, ui.width);
    Some(
        row()
            .relative()
            .min_w_0()
            .h(rem(40.))
            .child(white_text(TypeRole::LabelLarge, chapter.title.clone()).truncate())
            .child(icon("keyboard_arrow_right").size(rem(20.)).color(white()))
            .child(tap(
                "chapters",
                texts::player_chapters(),
                all(20.),
                ui.act(move |app, _, _| {
                    if beside {
                        app.chapters_closed = !app.chapters_closed;
                    } else {
                        app.panel = Some(Panel::Chapters);
                    }
                }),
            )),
    )
}

/// The chapter's name over the seek bar, with the times at its ends.
fn timeline(app: &SomeApp, ui: &Ui) -> Div {
    let time = |time: String| white_text(TypeRole::LabelLarge, time).flex_shrink_0();
    let end = if app.film.is_live() {
        live_button(app, ui, white())
    } else {
        time(whole_length(app))
    };
    column()
        .block_mouse_except_scroll()
        .absolute()
        .bottom(rem(16.))
        .left_0()
        .w_full()
        .px(rem(16.))
        .gap(rem(4.))
        .children(
            chapter_button(app, ui)
                .map(|button| row().w_full().child(button.max_w_full().pr(rem(8.)))),
        )
        .child(
            row()
                .w_full()
                .gap(rem(12.))
                .child(time(elapsed(app)))
                .child(chapters_bar(app))
                .child(end),
        )
}

/// The seek bar, cut at the chapters, with the frame it is dragged to over it.
fn chapters_bar(app: &SomeApp) -> Div {
    let film = &app.film;
    let chapters = film.chapters().iter();
    let mut starts: Vec<f32> = chapters
        .map(|chapter| film.percent(chapter.start as f64))
        .collect();
    if starts.first().is_none_or(|start| *start > 0.) {
        starts.insert(0, 0.);
    }
    let board = film
        .stream
        .as_ref()
        .and_then(|stream| stream.storyboard.as_ref());
    let preview = film
        .scrub
        .and_then(|at| Some(above(at, storyboard_frame(board?, film.time()))));
    seek_bar(
        &app.video_position,
        film.at(),
        film.percent(film.status.loaded),
        starts,
        film.skips
            .iter()
            .map(|skip| (film.percent(skip.start), film.percent(skip.end))),
        theme::color_over_video(ColorRole::PRIMARY),
        white().opacity(0.3),
    )
    .children(preview)
}

/// How wide the frame over the seek bar is.
const PREVIEW: f32 = 160.;

/// The small frame that stands for `second`, cut out of the page of frames it is on.
fn storyboard_frame(board: &Storyboard, second: f64) -> (f32, Div) {
    let frame = board.at(second);
    let scale = PREVIEW / board.width as f32;
    let height = board.height as f32 * scale;
    let (width_of_page, height_of_page) = board.page_size(frame.page);
    let page = board.pages.get(frame.page).map(String::as_str);
    let page = div()
        .absolute()
        .left(rem(-(frame.x as f32 * scale)))
        .top(rem(-(frame.y as f32 * scale)))
        .w(rem(width_of_page as f32 * scale))
        .h(rem(height_of_page as f32 * scale))
        .child(picture(page, Form::Whole, Corners::all(0.)));
    let frame = div()
        .relative()
        .w(rem(PREVIEW))
        .h(rem(height))
        .overflow_hidden()
        .bg(black())
        .child(page);
    (height, frame)
}

/// `item`, which is as high as the number with it, over the point `at` percent along its parent,
/// and within its ends.
fn above(at: f32, (height, item): (f32, Div)) -> Canvas<AnyElement> {
    const GAP: f32 = 8.;
    canvas(
        move |bounds, window, cx| {
            let rems = window.rem_size();
            let width = rem(PREVIEW).to_pixels(rems);
            let room = (bounds.size.width - width).max(px(0.));
            let left = (bounds.size.width * (at / 100.) - width / 2.).clamp(px(0.), room);
            let top = rem(height + GAP).to_pixels(rems);
            let mut item = item.into_any_element();
            let space = size(width, top).into();
            item.prepaint_as_root(bounds.origin + point(left, -top), space, window, cx);
            item
        },
        |_, mut item, window, cx| item.paint(window, cx),
    )
    .absolute()
    .inset_0()
}

/// Says what was skipped, and offers it back.
fn skip_notice(ui: &Ui, skip: &Skip) -> Div {
    let message = match skip.kind {
        sponsorblock::Kind::Sponsor => texts::player_skipped_sponsor(),
        sponsorblock::Kind::Promotion => texts::player_skipped_self_promotion(),
        sponsorblock::Kind::Reminder => texts::player_skipped_interaction(),
    };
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
                message,
            ))
            .child(
                row()
                    .relative()
                    .h(rem(40.))
                    .px(rem(12.))
                    .child(text(
                        TypeRole::LabelLarge,
                        ColorRole::INVERSE_PRIMARY,
                        texts::undo(),
                    ))
                    .child(tap(
                        "undo-skip",
                        texts::undo(),
                        all(20.),
                        ui.act(|app, _, cx| app.undo_skip(cx)),
                    )),
            ),
    )
}

/// `rate` as it is put in the options.
fn speed_name(speed: f32) -> SharedString {
    if speed == 1. {
        texts::player_speed_normal().into()
    } else {
        format!("{speed}x").into()
    }
}

/// One setting of the video: what it can be, and which of that it is.
struct Setting {
    panel: Panel,
    symbol: &'static str,
    title: &'static str,
    choices: Vec<SharedString>,
    picked: usize,
    pick: fn(&mut SomeApp, usize, &mut Context<SomeApp>),
}

/// The settings this video has a choice in.
fn settings(app: &SomeApp) -> Vec<Setting> {
    let film = &app.film;
    let mut settings = Vec::new();
    // What happens now can't be played faster than it happens.
    if !film.is_live() {
        settings.push(Setting {
            panel: Panel::Speed,
            symbol: "speed",
            title: texts::player_speed(),
            choices: SPEEDS.map(speed_name).into(),
            picked: SPEEDS
                .iter()
                .position(|speed| *speed == film.speed)
                .unwrap_or(2),
            pick: |app, index, _| app.pick_speed(SPEEDS[index]),
        });
    }
    let sounds = |about: Vec<About>, picked: usize, pick| {
        (about.len() > 1).then(|| Setting {
            panel: Panel::Audio,
            symbol: "graphic_eq",
            title: texts::player_audio_tracks(),
            choices: names(&about).into_iter().map(Into::into).collect(),
            picked,
            pick,
        })
    };
    let subtitles = |about: Vec<About>, picked: Option<usize>, pick| {
        (!about.is_empty()).then(|| Setting {
            panel: Panel::Subtitles,
            symbol: "subtitles",
            title: texts::player_subtitles(),
            choices: [texts::player_track_off().to_owned()]
                .into_iter()
                .chain(names(&about))
                .map(Into::into)
                .collect(),
            picked: picked.map_or(0, |track| track + 1),
            pick,
        })
    };
    let Some(tracks) = film.tracks() else {
        let inside = |kind| film.inside(kind).map(Track::about).collect();
        let picked = |kind| film.inside(kind).position(|track| track.picked);
        settings.extend(sounds(
            inside(TrackKind::Audio),
            picked(TrackKind::Audio).unwrap_or(usize::MAX),
            |app, index, _| app.pick_inside(TrackKind::Audio, Some(index)),
        ));
        settings.extend(subtitles(
            inside(TrackKind::Sub),
            picked(TrackKind::Sub),
            |app, index, _| app.pick_inside(TrackKind::Sub, index.checked_sub(1)),
        ));
        return settings;
    };
    if tracks.qualities.len() > 1 {
        let auto = match film.playing_quality() {
            Some(quality) if film.quality.is_none() => {
                texts::player_quality_auto_at(words::quality(&quality.name(), quality.lines()))
            }
            _ => texts::player_quality_auto().into(),
        };
        let qualities = tracks.qualities.iter();
        let qualities = qualities.map(|quality| words::quality(&quality.name(), quality.lines()));
        settings.push(Setting {
            panel: Panel::Quality,
            symbol: "high_quality",
            title: texts::player_quality(),
            choices: [auto]
                .into_iter()
                .chain(qualities)
                .map(Into::into)
                .collect(),
            picked: film.quality.map_or(0, |quality| quality + 1),
            pick: |app, index, cx| app.pick_quality(index.checked_sub(1), cx),
        });
    }
    let about = tracks.sounds.iter().map(|sound| About {
        language: sound.language.clone(),
        title: Some(sound.name.clone()),
        original: sound.original,
        channels: None,
    });
    settings.extend(sounds(about.collect(), film.sound, |app, index, cx| {
        app.pick_sound(index, cx)
    }));
    let about = tracks.subtitles.iter().map(|subtitles| About {
        language: Some(subtitles.language.clone()),
        title: Some(subtitles.name.clone()),
        ..About::default()
    });
    settings.extend(subtitles(
        about.collect(),
        film.subtitles,
        |app, index, cx| app.pick_subtitles(index.checked_sub(1), cx),
    ));
    settings
}

/// The options that are open, or the chapters: their title and what they list. `actions` puts
/// what can be done with the video under its settings.
fn panel_content(app: &SomeApp, ui: &Ui, panel: Panel, actions: bool) -> (&'static str, Div) {
    match panel {
        Panel::Options => return (texts::options(), options(app, ui, actions)),
        Panel::Chapters => return (texts::player_chapters(), chapters(app, ui)),
        _ => {}
    }
    let mut settings = settings(app).into_iter();
    let Some(setting) = settings.find(|setting| setting.panel == panel) else {
        return (texts::options(), options(app, ui, actions));
    };
    let content = segments(setting.choices.len(), |index, corners| {
        let selected = index == setting.picked;
        let pick = setting.pick;
        icon_row(
            (setting.title, index),
            if selected {
                "radio_button_checked"
            } else {
                "radio_button_unchecked"
            },
            setting.choices[index].clone(),
        )
        .title_role(TypeRole::BodyLarge)
        .corners(corners)
        .selected(selected)
        .on_click(ui.act(move |app, _, cx| {
            pick(app, index, cx);
            app.panel = Some(Panel::Options);
        }))
    });
    (setting.title, content)
}

fn panel_bar(ui: &Ui, panel: Panel, title: &'static str) -> Div {
    let close = IconButton::new("panel-close", icon("close"), texts::close())
        .on_click(ui.act(|app, _, _| app.panel = None));
    row()
        .w_full()
        .flex_shrink_0()
        .px(rem(12.))
        .when(!matches!(panel, Panel::Options | Panel::Chapters), |bar| {
            let back = IconButton::new("panel-back", icon("arrow_back"), texts::back())
                .on_click(ui.act(|app, _, _| app.panel = Some(Panel::Options)));
            bar.child(tip(back, "panel-back", texts::back()))
        })
        .child(header(title).flex_1().min_w_0().px(rem(8.)))
        .child(tip(close, "panel-close", texts::close()))
}

/// The player's options, or its chapters, over a phone's layout.
pub fn panel(app: &SomeApp, ui: &Ui) -> MaterialSideSheet {
    let shut = ui.on(|app, _: &(), _, _| app.panel = None);
    let sheet = MaterialSideSheet::new("video-panel")
        .open(!ui.wide && app.player_open && app.panel.is_some())
        .modal(true)
        .width(rems(25.))
        .label(texts::options())
        .on_dismiss(move |window, cx| shut(&(), window, cx));
    let Some(panel) = app.panel.filter(|_| !ui.wide) else {
        return sheet;
    };
    let (title, content) = panel_content(app, ui, panel, true);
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
fn panel_card(app: &SomeApp, ui: &Ui, room: f32, actions: bool, bottom: f32) -> Option<Div> {
    let panel = app.panel?;
    let (title, content) = panel_content(app, ui, panel, actions);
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

/// The video with its controls over its foot, which show while the pointer moves over it and while
/// it is paused. `height` is how high it is drawn.
fn stage(app: &SomeApp, ui: &Ui, height: f32) -> Div {
    let button = |id: &'static str,
                  symbol: &'static str,
                  label: &'static str,
                  act: fn(&mut SomeApp, &mut Context<SomeApp>)| {
        picture_button(ui, id, symbol, label, act).placement(gpui_base::Placement::Top)
    };
    let (symbol, label) = play_symbol(app);
    let full = app.full;
    let corner = if full { 0. } else { COVER_CORNER };
    let time = |time: String| {
        white_text(TypeRole::LabelLarge, time)
            .flex_shrink_0()
            .px(rem(8.))
    };
    let foot = row()
        .w_full()
        .gap(rem(4.))
        .child(button("play-video", symbol, label, |app, cx| {
            app.toggle_play(cx)
        }))
        .child(button(
            "replay",
            "replay_10",
            texts::player_seek_back(),
            |app, cx| app.step(-STEP, cx),
        ))
        .child(button(
            "forward",
            "forward_10",
            texts::player_seek_forward(),
            |app, cx| app.step(STEP, cx),
        ))
        .map(|foot| {
            if app.film.is_live() {
                foot.child(time(elapsed(app)))
                    .child(live_button(app, ui, white()))
            } else {
                foot.child(time(format!("{} / {}", elapsed(app), whole_length(app))))
            }
        })
        .children(chapter_button(app, ui).map(|button| button.px(rem(12.))))
        .child(div().flex_1())
        .child(button(
            "video-options",
            "settings",
            texts::options(),
            |app, _| app.panel = Some(Panel::Options),
        ))
        .child(if full {
            button(
                "full-window",
                "fullscreen_exit",
                texts::player_exit_full_screen(),
                |app, _| app.full = false,
            )
        } else {
            button(
                "full-window",
                "fullscreen",
                texts::player_full_screen(),
                |app, _| app.full = true,
            )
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
                        .child(row().child(chapters_bar(app))),
                ),
            )
            .child(actions().w_full().child(foot)),
    );
    let failed = app.film.phase == Phase::Failed;
    let shown = !failed && (keeps_controls(app) || !app.film.is_watched());
    div()
        .relative()
        .w_full()
        .h(rem(height))
        .flex_shrink_0()
        .when(full, |stage| stage.bg(black()))
        .child(screen(
            app,
            ui,
            poster(app, ui.width, height, corner),
            corner,
        ))
        .children(notice(app, ui).map(|notice| notice.rounded(rem(corner))))
        .when(shown, |stage| {
            stage.child(reveal(move || controls).always(keeps_controls(app)))
        })
        .when_some(app.film.skipped, |stage, skip| {
            // Above the seek bar, whether that shows or not, so that it can be pressed.
            stage.child(skip_notice(ui, &skip).bottom(rem(88.)).right(rem(16.)))
        })
        .when(full, |stage| {
            // Below the window's buttons.
            stage.children(panel_card(app, ui, height - TOP_BAR, true, PANEL_FOOT))
        })
}

/// The video over the whole screen, with its title over its top, which comes and goes with the
/// controls at its foot. There is no title bar then.
pub fn full(app: &SomeApp, ui: &Ui) -> Div {
    let top = row()
        .w_full()
        .h(rem(TOP_BAR))
        .px(rem(8.))
        .gap(rem(4.))
        .child(picture_button(
            ui,
            "leave-full",
            "arrow_back",
            texts::back(),
            |app, _| app.full = false,
        ))
        .child(
            white_text(TypeRole::TitleMedium, app.film.video.title.clone())
                .flex_1()
                .truncate(),
        );
    let top = div()
        .w_full()
        .pb(rem(48.))
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(black().opacity(0.8), 0.),
            gpui::linear_color_stop(black().opacity(0.), 1.),
        ))
        .child(top);
    let whole = keeps_controls(app) || app.film.phase == Phase::Failed;
    div()
        .size_full()
        .bg(black())
        .child(stage(app, ui, ui.height))
        .when(has_controls(app), |full| {
            full.child(reveal(move || div().size_full().child(top)).always(whole))
        })
}

/// The page of the playing video on a wide window: the picture, what it is, and what can be done
/// with it, with the chapters beside them where there is room.
pub fn watch(app: &SomeApp, ui: &Ui) -> Div {
    /// The width from which the buttons lie beside the channel rather than under it.
    const ONE_ROW: f32 = 480.;
    /// The height under which a panel over the picture would show too little of itself.
    const PANEL_ROOM: f32 = 480.;
    let two = fits_chapters(app, ui.width) && !app.chapters_closed;
    let gap = 24.;
    let width = if two {
        ui.width - SIDE_PANE - 2. * gap
    } else {
        ui.width - 2. * gap
    };
    // Over the room of the title and the buttons.
    let fit = |words: f32| (width * 9. / 16.).min(ui.height - gap - words).max(180.);
    let mut height = fit(168.);
    if height * 16. / 9. < ONE_ROW {
        height = fit(216.);
    }
    let width = height * 16. / 9.;
    let itself = app.film.media_items();
    let act = |id: &'static str, label: &'static str, action: Action| {
        let fitting = action.fitting(&itself, &ui.library, &ui.downloads)?;
        // Once it is done, the button undoes it.
        let done = fitting != action;
        let symbol = action.symbol();
        let symbol = if done { filled(symbol) } else { icon(symbol) };
        let press = ui.act(move |app, _, cx| app.act(fitting, app.film.media_items(), cx));
        Some((id, symbol, label, done, press))
    };
    let buttons = [
        act("like-video", texts::music_like(), Action::Like),
        act("later", texts::library_watch_later(), Action::Later),
        act("add-video", texts::playlist_add(), Action::Add),
        act("share-video", texts::share(), Action::Share),
    ];
    // Only the first keeps its label where they would run out of room.
    let labels = if width >= 860. { 4 } else { 1 };
    let buttons = buttons.into_iter().flatten().enumerate().map(
        |(index, (id, symbol, label, done, press))| {
            if index < labels {
                let variant = if done {
                    ButtonVariant::Filled
                } else {
                    ButtonVariant::Tonal
                };
                let button = material_button(id, variant)
                    .icon(symbol)
                    .child(label)
                    .on_click(press);
                div()
                    .debug_selector(|| id.into())
                    .child(button)
                    .into_any_element()
            } else {
                let button = IconButton::new(id, symbol, label)
                    .variant(if done {
                        IconButtonVariant::Filled
                    } else {
                        IconButtonVariant::Tonal
                    })
                    .on_click(press);
                tip(button, id, label).into_any_element()
            }
        },
    );
    let downloads = [Action::AsVideo, Action::AsMusic]
        .into_iter()
        .filter_map(|action| action.fitting(&itself, &ui.library, &ui.downloads));
    let downloads: Vec<_> = downloads
        .map(|action| {
            MaterialMenuItem::new(action.label())
                .leading(menu_icon(icon(action.symbol())))
                .on_click(ui.act(move |app, _, cx| app.act(action, app.film.media_items(), cx)))
        })
        .collect();
    let download = (!downloads.is_empty()).then(|| {
        const KEY: &str = "download-video";
        let button = button_menu(
            ui,
            KEY,
            IconButton::new(KEY, icon("download"), texts::download())
                .variant(IconButtonVariant::Tonal),
            texts::download(),
            app.open_menu == Some(KEY),
            downloads,
        );
        ringed(ui, &itself[0], button)
    });
    let by = Media::Video(app.film.video.clone()).channel();
    let by = by.as_ref();
    let channel = row()
        .relative()
        .min_w_0()
        .gap(rem(12.))
        .p(rem(4.))
        .pr(rem(16.))
        .children(by.map(|by| avatar(by.picture.as_deref(), by.seed(), 40.)))
        .children(by.map(|by| {
            line(
                TypeRole::TitleMedium,
                ColorRole::ON_SURFACE,
                by.name.clone(),
            )
        }))
        .children(by.and_then(By::page).map(|page| {
            tap(
                "video-channel",
                texts::collection_open_channel(),
                all(COVER_CORNER),
                ui.open(page),
            )
        }));
    let words = column()
        .w_full()
        .gap(rem(8.))
        .child(
            column()
                .w_full()
                .child(line(
                    TypeRole::HeadlineSmall,
                    ColorRole::ON_SURFACE,
                    app.film.video.title.clone(),
                ))
                // Of the video rather than of its channel, which is under them.
                .child(line(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    media::details(&app.film.video),
                )),
        )
        .map(|words| {
            let channel = row().min_w_0().ml(rem(-4.)).child(channel);
            let buttons = row().gap(rem(8.)).children(buttons).children(download);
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
        .child(stage(app, ui, height))
        .child(words);
    let side = two.then(|| {
        let close = IconButton::new("close-chapters", icon("close"), texts::close())
            .on_click(ui.act(|app, _, _| app.chapters_closed = true));
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .child(header(texts::player_chapters()).flex_1().min_w_0())
                    .child(tip(close, "close-chapters", texts::close())),
            )
            .child(scroll_area(
                ui,
                "watch-chapters",
                chapters(app, ui).pb(rem(gap)),
            ))
    });
    // Over the page rather than the picture alone, so that a small video doesn't cut it short.
    let panel_foot = if height < PANEL_ROOM {
        16.
    } else {
        ui.height - gap - height + PANEL_FOOT
    };
    let end = if two {
        ui.width - gap - width
    } else {
        (ui.width - width) / 2.
    };
    let panel = (!app.full)
        .then(|| panel_card(app, ui, ui.height, false, panel_foot))
        .flatten();
    div()
        .size_full()
        .relative()
        .flex()
        .gap(rem(gap))
        .pl(rem(gap))
        .pr(rem(if two { 12. } else { gap }))
        .pt(rem(gap))
        .when(!two, |page| page.justify_center())
        .child(main)
        .children(side)
        // Its card is by the right edge of what holds it: the picture's.
        .children(panel.map(|panel| div().absolute().inset_0().right(rem(end)).child(panel)))
}

fn options(app: &SomeApp, ui: &Ui, with_actions: bool) -> Div {
    let settings = settings(app);
    use Action::*;
    let itself = app.film.media_items();
    let actions = [Like, Later, Add, AsVideo, AsMusic, Share].into_iter();
    let actions: Vec<_> = actions
        .filter_map(|action| action.fitting(&itself, &ui.library, &ui.downloads))
        .collect();
    column()
        .w_full()
        .gap(rem(16.))
        .child(segments(settings.len(), |index, corners| {
            let setting = &settings[index];
            let panel = setting.panel;
            icon_row(("option", index), setting.symbol, setting.title)
                .title_role(TypeRole::BodyLarge)
                .details(setting.choices[setting.picked].clone())
                .corners(corners)
                .on_click(ui.act(move |app, _, _| app.panel = Some(panel)))
        }))
        .children(with_actions.then(|| {
            segments(actions.len(), |index, corners| {
                let action = actions[index];
                icon_row(("action", index), action.symbol(), action.label())
                    .title_role(TypeRole::BodyLarge)
                    .corners(corners)
                    .on_click(ui.act(move |app, _, cx| {
                        app.panel = None;
                        app.act(action, app.film.media_items(), cx);
                    }))
            })
        }))
}

fn chapters(app: &SomeApp, ui: &Ui) -> Div {
    let film = &app.film;
    let current = film.chapter();
    segments(film.chapters().len(), |index, corners| {
        let chapter = &film.chapters()[index];
        let start = chapter.start as f64;
        let playing = index == current;
        let (pill, ink) = if playing {
            (ColorRole::PRIMARY, ColorRole::ON_PRIMARY)
        } else {
            (
                ColorRole::SURFACE_CONTAINER_HIGHEST,
                ColorRole::ON_SURFACE_VARIANT,
            )
        };
        let picture = chapter.thumbnail.as_deref();
        let frame = cover(picture.or(film.video.thumbnail.as_deref()), 12.)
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
        Row::new(("chapter", index), chapter.title.clone(), frame)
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
                    .child(text(
                        TypeRole::LabelMedium,
                        ink,
                        words::length(chapter.start),
                    )),
            )
            .on_click(ui.act(move |app, _, cx| {
                app.seek(start, cx);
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
        .on_scroll(ui.on(|app, event: &ScrollEvent, _, cx| app.scroll_shorts(event.delta, cx)))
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
    let corner = if ui.wide { CONTAINER_CORNER } else { 0. };
    let width = height * 9. / 16.;
    let poster = || {
        cover(video.thumbnail.as_deref(), corner)
            .w(rem(width))
            .h(rem(height))
    };
    let film = &app.film;
    let open = index == app.short && app.player == Some(Player::Shorts);
    // What the list didn't say of it is known once it is open.
    let video = if open { &film.video } else { video };
    let waits = open && (film.is_waiting() || film.phase == Phase::Failed);
    let progress = if open { film.at() / 100. } else { 0. };
    let foot = column()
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
                .child(
                    div()
                        .w(relative(progress))
                        .h_full()
                        .rounded_full()
                        .bg(white()),
                ),
        );
    // While it plays only the video shows, unless the pointer moves over it. The ones beside it keep
    // what they are called.
    let whole = !open || !app.playing || waits;
    let shown = whole || !film.is_watched();
    div()
        .relative()
        .w(rem(width))
        .h(rem(height))
        .flex_shrink_0()
        .child(if open {
            screen(app, ui, poster(), corner)
        } else {
            poster()
        })
        .when(shown, |short| {
            short.child(reveal(move || div().size_full().child(foot)).always(whole))
        })
        .when(open, |short| {
            let notice = notice(app, ui).map(|notice| notice.rounded(rem(corner)));
            let paused = (!app.playing && notice.is_none()).then(|| {
                row()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .child(play_button(app, ui, IconButtonVariant::Tonal))
            });
            short.children(notice).children(paused)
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
                    texts::back(),
                    |app, _| app.close_player(),
                ))
                .child(picture_button(
                    ui,
                    "short-options",
                    "more_vert",
                    texts::options(),
                    |app, _| app.panel = Some(Panel::Options),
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
    let short = app.film.media_items();
    let liked = ui.library.likes(&short);
    let (action, symbol) = if liked {
        (Action::Unlike, filled("favorite"))
    } else {
        (Action::Like, icon("favorite"))
    };
    let like = IconButton::new("like-short", symbol, action.label())
        .variant(IconButtonVariant::Tonal)
        .button_size(ButtonSize::Medium)
        .toggle(true)
        .selected(liked)
        .on_click(ui.act(move |app, _, cx| app.act(action, short.clone(), cx)));
    let like = tip(like, "like-short", action.label()).placement(gpui_base::Placement::Right);
    let buttons = column()
        .h_full()
        .justify_between()
        .child(
            column()
                .gap(rem(8.))
                .child(button(
                    "previous-short",
                    "keyboard_arrow_up",
                    texts::previous(),
                    |app, cx| app.turn_short(-1, cx),
                ))
                .child(button(
                    "next-short",
                    "keyboard_arrow_down",
                    texts::next(),
                    |app, cx| app.turn_short(1, cx),
                )),
        )
        .child(
            column()
                .gap(rem(8.))
                .child(like)
                .child(button(
                    "add-short",
                    "library_add",
                    texts::playlist_add(),
                    |app, cx| app.act(Action::Add, app.film.media_items(), cx),
                ))
                .child(button("share-short", "share", texts::share(), |app, cx| {
                    app.act(Action::Share, app.film.media_items(), cx)
                }))
                .child(button(
                    "short-options",
                    "more_vert",
                    texts::options(),
                    |app, _| app.panel = Some(Panel::Options),
                )),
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
        .children(panel_card(app, ui, ui.height, true, MARGIN))
}
