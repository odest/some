//! The pages of the tools that something is made with of one of the user's songs or videos: where it is
//! chosen, and what a new file is made with. A song is corrected in [`super::details`].

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Section, SomeApp},
    bench::{Grip, Job, Made, Making, Tool},
    dimens::*,
    local,
    media::{Media, artists},
    ui::*,
    words,
};

use super::{
    details,
    library::{DEVICE_SONGS, DEVICE_VIDEOS},
};

/// How large the shape in the place for a file is.
const SIGN: f32 = 96.;
/// How high that place is.
const PLACE: f32 = 264.;
/// How high the card with the timeline is, with its buttons in one row.
const EDITOR: f32 = 196.;
/// The least the timeline is wide where the buttons over it have labels.
const LABELLED: f32 = 680.;
/// How wide the pane beside the preview is.
const PANE: f32 = 336.;
/// The room a radio button has around it, which its hover fills.
const RADIO_ROOM: f32 = 12.;

pub fn page(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    let bench = &app.bench;
    let tool = bench.tool;
    let open = match (tool, &bench.job, &bench.desk.sheet) {
        (Tool::Details, _, sheet) => sheet.as_ref().map(|sheet| {
            let editor = details::editor(app, ui, sheet, cx);
            (editor, sheet.saving)
        }),
        (_, job, _) => job
            .as_ref()
            .map(|job| (editor(app, ui, job), job.making.is_some())),
    };
    let page = match open {
        Some((editor, is_held)) => {
            let button = |id, symbol, label, act: fn(&mut SomeApp, &mut Context<SomeApp>)| {
                let button = IconButton::new(id, icon(symbol), label)
                    .disabled(is_held)
                    .on_click(ui.act(move |app, _, cx| act(app, cx)));
                tip(button, id, label)
            };
            let buttons = row()
                .gap(rem(ITEM_GAP))
                .child(button(
                    "other-media",
                    "folder_open",
                    texts::media_choose_other(),
                    SomeApp::pick_media,
                ))
                .child(button(
                    "put-away",
                    "close",
                    texts::media_put_away(),
                    SomeApp::put_media_away,
                ));
            under_bar(
                page_bar(ui, tool.name(), None, Some(buttons.into_any_element())),
                scroll_page(ui, "bench", 0., editor),
            )
        }
        None => {
            let has_both = tool.takes_songs() && tool.takes_videos();
            let sides = has_both.then(|| section_switcher(ui, app.section, window, cx));
            let content = column()
                .w_full()
                .gap(rem(GROUP_GAP))
                .child(place(app, ui))
                .children(on_device(app, ui));
            under_bar(
                page_bar(ui, tool.name(), sides, None),
                scroll_page(ui, "bench-choose", 0., content),
            )
        }
    };
    // Wherever it is dropped, it can only be meant for the tool. A button would keep what is dropped on
    // it from the page, but not from what lies over both.
    let over = div()
        .absolute()
        .inset_0()
        .on_drop(ui.on(|app, paths: &ExternalPaths, _, cx| app.drop_media(paths, cx)));
    page.relative().child(over)
}

/// Where a file is dropped or chosen, which also says why the last one couldn't be opened.
fn place(app: &SomeApp, ui: &Ui) -> Div {
    let bench = &app.bench;
    let (shape, symbol) = match bench.trouble {
        Some(_) => (ShapeKind::SoftBurst, "error"),
        None => bench.tool.sign(),
    };
    let sign = if bench.opening.is_some() {
        let sign = LoadingIndicator::new("opening-media", texts::loading())
            .contained(true)
            .size(72.);
        row().size(rem(SIGN)).justify_center().child(sign)
    } else {
        shaped_icon("media-shape", shape, symbol, SIGN)
    };
    let (drop, kinds) = match bench.tool {
        Tool::Cut => (texts::media_drop(), texts::media_kinds()),
        Tool::Sound | Tool::Silent => (texts::media_drop_video(), texts::media_video_kinds()),
        Tool::Details => (texts::media_drop_song(), texts::media_song_kinds()),
    };
    let trouble = bench.trouble.map(|trouble| {
        let words = trouble.words();
        text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, words).text_center()
    });
    let words = column()
        .items_center()
        .gap(rem(4.))
        .children(trouble)
        .child(text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, kinds).text_center());
    let choose = primary_button("choose-media", ButtonVariant::Filled)
        .icon(icon("folder_open"))
        .child(texts::media_choose())
        .disabled(bench.opening.is_some())
        .on_click(ui.act(|app, _, cx| app.pick_media(cx)));
    let content = column()
        .min_h(rem(PLACE))
        .items_center()
        .justify_center()
        .p(rem(24.))
        .gap(rem(16.))
        .child(sign)
        .child(words)
        .child(choose);
    drop_card(ui, drop, content)
}

/// The songs or the videos on this computer that the tool takes, to pick one of them.
fn on_device(app: &SomeApp, ui: &Ui) -> Option<Div> {
    const LIST: &str = "bench-media";
    let tool = app.bench.tool;
    let songs = match app.section {
        Section::Music => tool.takes_songs(),
        _ => !tool.takes_videos(),
    };
    let all = if songs {
        app.views.sorted(&DEVICE_SONGS, &app.device.songs)
    } else {
        app.views.sorted(&DEVICE_VIDEOS, &app.device.videos)
    };
    let fitting: Vec<&Media> = all
        .iter()
        .filter(|media| media.file().is_some_and(|file| tool.takes(&file.path)))
        .collect();
    let list = long_list(ui, LIST, fitting.len(), |index, corners| {
        let media = fitting[index];
        let picture = row_cover(&Face::of(media), ROW_COVER);
        let (details, length) = match media {
            Media::Song(song) => (artists(song), song.seconds),
            Media::Video(video) => {
                let size = video.file.as_ref().map(|file| words::size(file.size));
                (size.unwrap_or_default().into(), video.seconds)
            }
            _ => Default::default(),
        };
        let path = media.file().map(|file| file.path.clone());
        Row::new((LIST, index), media.title(), picture)
            .details(details)
            .corners(corners)
            .ending(div().children(ending(false, false, length.map(words::length))))
            .on_click(ui.act(move |app, _, cx| {
                if let Some(path) = path.clone() {
                    app.open_media(path, cx);
                }
            }))
    });
    (!fitting.is_empty()).then(|| {
        column()
            .child(header(texts::library_on_device()))
            .child(list)
    })
}

/// The open file: its preview, what is made of it, and the timeline.
fn editor(app: &SomeApp, ui: &Ui, job: &Job) -> Div {
    /// What the pane needs with everything that can be in it.
    const LEAST: f32 = 372.;
    let width = ui.content();
    let all = column().w_full().gap(rem(CARD_GAP));
    if width < TWO_PANES {
        // The sounds to choose from need some of the room.
        let share = if has_choice(job) { 0.36 } else { 0.42 };
        let edges = 2. * CARD_INSET;
        let high = (width - edges) * 9. / 16. + edges;
        let high = high.min((ui.height - PAGE_BAR) * share);
        let high = high.max(160.);
        let preview = match job.about.pictures {
            true => screen(ui, job, (width, high)).h(rem(high)),
            false => song_line(job),
        };
        return all
            .child(preview)
            .child(timeline_card(app, ui, job, width))
            .child(low_pane(app, ui, job));
    }
    let foot = if ui.has_mini { MINI_PLAYER_AREA } else { 24. };
    let high = ui.height - PAGE_BAR - foot;
    let pane = pane(app, ui, job).w(rem(PANE)).h_full().flex_shrink_0();
    let panes = |height: f32| {
        row()
            .items_stretch()
            .w_full()
            .h(rem(height))
            .gap(rem(CARD_GAP))
    };
    let beside = width - PANE - CARD_GAP;
    let above = high - EDITOR - CARD_GAP;
    if above >= LEAST {
        let preview = preview(ui, job, (beside, above))
            .flex_1()
            .min_w_0()
            .h_full();
        let top = panes(above).child(preview).child(pane);
        return all.child(top).child(timeline_card(app, ui, job, width));
    }
    // In a low window the timeline lies beside the pane, so that all of it is seen at once.
    let high = high.max(LEAST);
    let editor = if beside - 2. * CARD_GAP >= LABELLED {
        EDITOR
    } else {
        EDITOR + 36.
    };
    let above = preview(ui, job, (beside, high - editor - CARD_GAP));
    let left = column()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(rem(CARD_GAP))
        .child(above.flex_1().min_h_0().w_full())
        .child(timeline_card(app, ui, job, beside).flex_shrink_0());
    all.child(panes(high).child(left).child(pane))
}

/// The video or the song in this `room`, which is so many dp wide and high.
fn preview(ui: &Ui, job: &Job, room: (f32, f32)) -> Div {
    /// What the cover needs with the words under it.
    const SHEET: f32 = 272.;
    let height = room.1;
    if job.about.pictures {
        screen(ui, job, room)
    } else if height >= SHEET {
        song_sheet(job, height)
    } else {
        song_line(job)
    }
}

/// The card with the video, as large as it fits in this `room`.
fn screen(ui: &Ui, job: &Job, room: (f32, f32)) -> Div {
    let preview = &job.preview;
    let video = preview.aspect.map(|aspect| {
        let (width, height) = (room.0 - 2. * CARD_INSET, room.1 - 2. * CARD_INSET);
        let wide = width.min(height * aspect as f32);
        video(ui, job)
            .w(rem(wide))
            .h(rem(wide / aspect as f32))
            .flex_shrink_0()
    });
    let waits = if preview.is_loading() {
        let sign = LoadingIndicator::new("loading-preview", texts::loading());
        Some(sign.contained(true).into_any_element())
    } else if preview.frame.is_none() {
        // It can be cut without being seen.
        let sign = glyph(icon("movie"), 48., ColorRole::ON_SURFACE_VARIANT);
        Some(sign.into_any_element())
    } else {
        None
    };
    row()
        .relative()
        .w_full()
        .justify_center()
        .overflow_hidden()
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .children(video)
        .children(waits.map(|waits| {
            let middle = row().absolute().inset_0().justify_center();
            middle.child(waits)
        }))
}

/// The video itself, which a click plays or pauses.
fn video(ui: &Ui, job: &Job) -> Div {
    let shown = ui.app.clone();
    let watcher = canvas(
        move |bounds, window, cx| {
            let scale = window.scale_factor();
            let pixels = |length: Pixels| (f32::from(length) * scale).round() as u32;
            let size = (pixels(bounds.size.width), pixels(bounds.size.height));
            if let Some(app) = shown.upgrade()
                && let Some(job) = &app.read(cx).bench.job
            {
                job.preview.draw_in(size);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0();
    // Frames are asked for in the size it has here, also before the first one is there.
    let seen = job.preview.frame.clone().map(|frame| {
        div()
            .absolute()
            .inset_0()
            .child(super::video_player::frame_view(frame, CARD_COVER_CORNER))
            .child(tap(
                "preview",
                play_symbol(job).1,
                all(CARD_COVER_CORNER),
                ui.act(|app, _, cx| app.toggle_preview(cx)),
            ))
    });
    div().relative().child(watcher).children(seen)
}

fn song_cover(job: &Job, side: f32) -> Div {
    let cover = job.has_cover.then(|| local::picture(&job.path));
    art(cover.as_deref(), &job.name, "music_note", side)
}

/// The song in a pane `height` dp high.
fn song_sheet(job: &Job, height: f32) -> Div {
    let artist = job.details.artist.clone();
    column()
        .items_center()
        .justify_center()
        .gap(rem(20.))
        .p(rem(24.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(song_cover(job, (height - 168.).clamp(96., 320.)))
        .child(
            column()
                .w_full()
                .gap(rem(4.))
                .child(
                    line(
                        TypeRole::TitleLarge,
                        ColorRole::ON_SURFACE,
                        job.title().to_owned(),
                    )
                    .text_center(),
                )
                .children(artist.map(|artist| {
                    line(TypeRole::BodyLarge, ColorRole::ON_SURFACE_VARIANT, artist).text_center()
                })),
        )
}

/// The song where there is little room.
fn song_line(job: &Job) -> Div {
    let artist = job.details.artist.clone();
    row()
        .w_full()
        .gap(rem(16.))
        .p(rem(CARD_GAP))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(song_cover(job, 72.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(line(
                    TypeRole::TitleMedium,
                    ColorRole::ON_SURFACE,
                    job.title().to_owned(),
                ))
                .children(artist.map(|artist| {
                    line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, artist)
                })),
        )
}

fn play_symbol(job: &Job) -> (&'static str, &'static str) {
    if job.preview.playing {
        ("pause", texts::player_pause())
    } else {
        ("play_arrow", texts::player_play())
    }
}

/// The timeline under the buttons that go with it.
fn timeline_card(app: &SomeApp, ui: &Ui, job: &Job, width: f32) -> Div {
    let inner = width - 2. * CARD_GAP;
    let (symbol, label) = play_symbol(job);
    let play = IconButton::new("play-preview", filled(symbol), label)
        .variant(IconButtonVariant::Filled)
        .button_size(ButtonSize::Medium)
        .width(IconButtonWidth::Wide)
        .on_click(ui.act(|app, _, cx| app.toggle_preview(cx)));
    let play = tip(play, "play-preview", label);
    let here = |grip: Grip| {
        let (id, symbol, label) = match grip {
            Grip::Start => ("start-here", "line_start", texts::media_start_here()),
            _ => ("end-here", "line_end", texts::media_end_here()),
        };
        let act = ui.act(move |app, _, _| app.cut_here(grip));
        let is_off = job.making.is_some();
        if inner >= LABELLED {
            return primary_button(id, ButtonVariant::Tonal)
                .icon(icon(symbol))
                .child(label)
                .disabled(is_off)
                .on_click(act)
                .into_any_element();
        }
        let button = big_icon_button(id, icon(symbol), label)
            .disabled(is_off)
            .on_click(act);
        tip(button, id, label).into_any_element()
    };
    let cuts = job.tool == Tool::Cut;
    let buttons = row()
        .justify_center()
        .gap(rem(ITEM_GAP))
        .children(cuts.then(|| here(Grip::Start)))
        .child(play)
        .children(cuts.then(|| here(Grip::End)));
    let at = format!(
        "{} / {}",
        words::exact(job.preview.at),
        words::exact(job.about.seconds)
    );
    let at = text(TypeRole::LabelLarge, ColorRole::ON_SURFACE_VARIANT, at).whitespace_nowrap();
    let kept = cuts.then(|| {
        row()
            .gap(rem(6.))
            .child(glyph(icon("content_cut"), 18., ColorRole::PRIMARY))
            .child(text(
                TypeRole::LabelLarge,
                ColorRole::PRIMARY,
                words::exact(job.span.seconds()),
            ))
    });
    let line = timeline(ui, &app.bench, job, inner);
    if inner >= LABELLED {
        let top = row()
            .w_full()
            .child(row().flex_1().child(at))
            .child(buttons)
            .child(row().flex_1().justify_end().children(kept));
        return card().child(top).child(line);
    }
    if !cuts {
        let top = row().w_full().justify_between().child(at).child(buttons);
        return card().child(top).child(line);
    }
    let times = row().w_full().justify_between().child(at).children(kept);
    card().child(buttons).child(line).child(times)
}

/// What the open file is called.
fn name_of(job: &Job) -> Div {
    let symbol = if job.about.pictures {
        "movie"
    } else {
        "music_note"
    };
    file_name(symbol, &job.name)
}

/// The name of a file, in one line.
pub fn file_name(symbol: &'static str, name: &str) -> Div {
    let name = line(
        TypeRole::TitleMedium,
        ColorRole::ON_SURFACE,
        name.to_owned(),
    );
    row()
        .w_full()
        .gap(rem(12.))
        .child(glyph(icon(symbol), 24., ColorRole::ON_SURFACE_VARIANT))
        .child(name.flex_1().min_w_0())
}

/// Why something couldn't be saved.
pub fn trouble_line(words: &'static str) -> Div {
    row()
        .gap(rem(ITEM_GAP))
        .child(glyph(icon("error"), 20., ColorRole::ERROR))
        .child(text(TypeRole::BodyMedium, ColorRole::ERROR, words))
}

/// What holds a part of a tool's page.
pub fn card() -> Div {
    column()
        .w_full()
        .p(rem(CARD_GAP))
        .gap(rem(CARD_GAP))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
}

/// What is chosen of the file, and what saves it, beside the preview.
fn pane(app: &SomeApp, ui: &Ui, job: &Job) -> Div {
    let card = card().child(name_of(job));
    let card = match job.tool {
        Tool::Cut => card.child(
            column()
                .gap(rem(12.))
                .child(time(app, ui, job, Grip::Start, true))
                .child(time(app, ui, job, Grip::End, true)),
        ),
        // A film can have more languages than there is room for.
        _ if has_choice(job) => {
            let sounds = scroll_area(ui, "bench-sounds", sounds(ui, job));
            card.child(sounds.mx(rem(-RADIO_ROOM)))
        }
        _ => card,
    };
    // What saves it is at the foot of a pane that is higher than what is in it.
    let gap = div().when(!has_choice(job), Styled::flex_1);
    card.child(gap).child(ending_of(ui, job))
}

/// The same under the timeline, where what saves it should be seen without scrolling.
fn low_pane(app: &SomeApp, ui: &Ui, job: &Job) -> Div {
    let buttons = ui.content() >= MEDIUM;
    let chosen = match job.tool {
        Tool::Cut => Some(
            row()
                .w_full()
                .gap(rem(if buttons { 24. } else { ITEM_GAP }))
                .child(time(app, ui, job, Grip::Start, buttons))
                .child(time(app, ui, job, Grip::End, buttons)),
        ),
        Tool::Sound => has_choice(job).then(|| sounds(ui, job).mx(rem(-RADIO_ROOM))),
        Tool::Silent | Tool::Details => None,
    };
    card()
        .children(chosen)
        .child(ending_of(ui, job))
        .child(name_of(job))
}

/// Whether one of several sounds is taken.
fn has_choice(job: &Job) -> bool {
    job.tool == Tool::Sound && job.about.sounds.len() > 1
}

/// The sounds of a video, one of which is taken. They need [`RADIO_ROOM`] at the sides of what lines up
/// with them.
fn sounds(ui: &Ui, job: &Job) -> Div {
    let group = job.sounds().into_iter().fold(
        MaterialRadioGroup::new("media-sound", texts::media_which_sound()),
        |group, name| group.option(name, true),
    );
    let group = group
        .selected(Some(job.sound))
        .disabled(job.making.is_some())
        .on_change(ui.on(|app, index: &usize, _, _| app.pick_media_sound(*index)));
    let title = texts::media_which_sound();
    column()
        .gap(rem(4.))
        .child(text(TypeRole::TitleSmall, ColorRole::ON_SURFACE, title).px(rem(RADIO_ROOM)))
        .child(group)
}

/// Where the part starts or ends, to type it, or with `buttons` to move it a little.
fn time(app: &SomeApp, ui: &Ui, job: &Job, grip: Grip, buttons: bool) -> Div {
    let starts = grip == Grip::Start;
    let (id, input, earlier, later) = if starts {
        (
            "start-time",
            &app.bench.times[0],
            texts::media_start_earlier(),
            texts::media_start_later(),
        )
    } else {
        (
            "end-time",
            &app.bench.times[1],
            texts::media_end_earlier(),
            texts::media_end_later(),
        )
    };
    let is_off = job.making.is_some();
    let button = |id: &'static str, symbol, label, later: bool| {
        let button = IconButton::new(id, icon(symbol), label)
            .variant(IconButtonVariant::Tonal)
            .disabled(is_off)
            .on_click(ui.act(move |app, _, _| app.nudge(grip, later)));
        tip(button, id, label)
    };
    let (less, more) = if starts {
        ("start-less", "start-more")
    } else {
        ("end-less", "end-more")
    };
    row()
        .w_full()
        .gap(rem(ITEM_GAP))
        .child(
            div().flex_1().min_w_0().child(
                TextField::new(id, input)
                    .w_full()
                    .min_w_0()
                    .outlined()
                    .density(TextFieldDensity::Compact)
                    .label(grip.name())
                    .disabled(is_off),
            ),
        )
        .when(buttons, |row| {
            row.child(button(less, "remove", earlier, false))
                .child(button(more, "add", later, true))
        })
}

/// What saves the new file, or how far that is, or where it is now.
fn ending_of(ui: &Ui, job: &Job) -> Div {
    let foot = column().w_full().gap(rem(12.));
    if let Some(making) = &job.making {
        return foot.child(progress(ui, making));
    }
    if let Some(made) = &job.made {
        return foot.child(result(ui, made));
    }
    let failure = job.failure.map(|failure| trouble_line(failure.words()));
    let save = primary_button("save-media", ButtonVariant::Filled)
        .w_full()
        .icon(icon(job.tool.sign().1))
        .child(match job.tool {
            Tool::Sound => texts::media_save_sound(),
            _ => texts::media_save_copy(),
        })
        .disabled(!job.can_make())
        .on_click(ui.act(|app, _, cx| app.make(cx)));
    foot.children(failure).child(save)
}

fn progress(ui: &Ui, making: &Making) -> Div {
    let percent = format!("{}%", (making.progress * 100.) as u32);
    let bar = LinearProgress::new("media-progress", texts::media_saving())
        .wavy()
        .value(Some(making.progress));
    let words = row()
        .w_full()
        .justify_between()
        .child(text(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE,
            texts::media_saving(),
        ))
        .child(text(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE_VARIANT,
            percent,
        ));
    let stop = primary_button("stop-media", ButtonVariant::Tonal)
        .w_full()
        .icon(icon("close"))
        .child(texts::stop())
        .on_click(ui.act(|app, _, _| app.stop_making()));
    column()
        .w_full()
        .gap(rem(12.))
        .child(words)
        .child(bar)
        .child(stop)
}

fn result(ui: &Ui, made: &Made) -> Div {
    let words = row()
        .w_full()
        .gap(rem(12.))
        .child(shaped_icon("made-shape", ShapeKind::Sunny, "check", 40.))
        .child(
            line(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE,
                texts::media_saved_as(&made.name),
            )
            .flex_1()
            .min_w_0(),
        );
    let path = made.path.clone();
    let show = material_button("show-made", ButtonVariant::Tonal)
        .w_full()
        .icon(icon("folder_open"))
        .child(texts::media_show_in_folder())
        .on_click(move |_, _, cx| cx.reveal_path(&path));
    let play = material_button("play-made", ButtonVariant::Filled)
        .icon(filled("play_arrow"))
        .child(texts::player_play())
        .on_click(ui.act(|app, _, cx| app.play_made(cx)));
    column().w_full().gap(rem(12.)).child(words).child(
        row()
            .w_full()
            .gap(rem(ITEM_GAP))
            .child(div().flex_1().min_w_0().child(show))
            .child(play),
    )
}
