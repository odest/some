use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    language::Language,
    subscriptions::Import,
    theme::Mode,
    ui::*,
    words,
};

/// What a video can start in at most, with the lines of it.
const QUALITIES: [Option<u32>; 7] = [
    None,
    Some(2160),
    Some(1440),
    Some(1080),
    Some(720),
    Some(480),
    Some(360),
];

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let ask = |dialog: Dialog| ui.act(move |app, _, _| app.ask(dialog));
    let menu = |key: &'static str| ui.act(move |app, _, _| app.open_menu = Some(key));
    let group = |title, entries| group(ui, title, entries);
    let list = &app.subscriptions;
    let quality = QUALITIES
        .iter()
        .position(|lines| *lines == app.settings.quality)
        .unwrap_or(0);
    let language = Language::all()
        .position(|language| language == app.settings.language)
        .unwrap_or(0);
    let importing = list.import == Import::Reading;
    let has_channels = !list.is_empty() && !importing;
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(group(
            texts::settings_section_appearance(),
            vec![
                Entry::Theme(themes(app, ui).into_any_element()),
                Entry::opens(
                    icon_row("language-row", "language", texts::settings_language()).trailing(
                        choice_menu(
                            app,
                            ui,
                            "language",
                            Language::all().map(|language| language.name().into()),
                            language,
                            |app, index, window, cx| {
                                let picked = Language::all().nth(index).unwrap_or_default();
                                app.speak(picked, window, cx)
                            },
                        ),
                    ),
                    Box::new(menu("language")),
                ),
            ],
        ))
        .child(group(
            texts::settings_section_playback(),
            vec![
                Entry::opens(
                    icon_row(
                        "quality-row",
                        "high_quality",
                        texts::settings_video_quality(),
                    )
                    .details(texts::settings_video_quality_summary())
                    .trailing(choice_menu(
                        app,
                        ui,
                        "quality",
                        QUALITIES.map(|lines| match lines {
                            Some(lines) => format!("{lines}p").into(),
                            None => texts::player_quality_auto().into(),
                        }),
                        quality,
                        |app, index, _, _| app.set(|settings| settings.quality = QUALITIES[index]),
                    )),
                    Box::new(menu("quality")),
                ),
                Entry::opens(
                    icon_row(
                        "sponsorblock",
                        "fast_forward",
                        texts::settings_sponsorblock(),
                    )
                    .details(texts::settings_sponsorblock_summary())
                    .trailing(skip_switch(app, ui)),
                    Box::new(ui.act(|app, _, _| app.set_skips(!app.settings.skips))),
                ),
            ],
        ))
        .child(group(
            texts::subscriptions(),
            vec![
                Entry::opens(
                    icon_row(
                        "import",
                        "subscriptions",
                        texts::settings_import_subscriptions(),
                    )
                    .details(match list.import {
                        Import::Reading => texts::settings_subscriptions_importing().into(),
                        Import::Failed => texts::settings_subscriptions_failed().into(),
                        Import::None if list.is_empty() => {
                            texts::settings_subscriptions_none().into()
                        }
                        Import::None => texts::channel_count(list.len() as u64),
                    })
                    .failed(list.import == Import::Failed)
                    .enabled(!importing),
                    Box::new(ui.act(|app, _, cx| app.import_subscriptions(cx))),
                ),
                Entry::opens(
                    icon_row(
                        "export",
                        "file_upload",
                        texts::settings_export_subscriptions(),
                    )
                    .details(texts::settings_export_subscriptions_summary())
                    .enabled(has_channels),
                    Box::new(ui.act(|app, _, cx| app.export_subscriptions(cx))),
                ),
                Entry::opens(
                    icon_row(
                        "clear-feed",
                        "cleaning_services",
                        texts::settings_clear_feed(),
                    )
                    .details(texts::settings_clear_feed_summary())
                    .enabled(has_channels),
                    Box::new(ui.act(|app, _, cx| app.forget_newest(cx))),
                ),
                Entry::opens(
                    icon_row("remove", "delete", texts::settings_remove_subscriptions())
                        .details(texts::settings_remove_subscriptions_summary())
                        .enabled(has_channels),
                    Box::new(ask(Dialog::RemoveSubscriptions)),
                ),
            ],
        ))
        .child(group(
            texts::settings_section_search(),
            vec![Entry::opens(
                icon_row(
                    "clear-history",
                    "history",
                    texts::settings_clear_search_history(),
                )
                .details(words::past_searches(app.searches.len()))
                .enabled(!app.searches.is_empty()),
                Box::new(ask(Dialog::ClearHistory)),
            )],
        ));
    under_bar(
        page_bar(ui, texts::tab_settings(), None, None),
        scroll_page(ui, "settings", FULL_WIDTH, 8., content),
    )
}

/// The width from which the groups' titles lie beside them.
const BESIDE: f32 = 640.;

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Entry {
    Opens(Box<Row>, OnClick),
    /// The choice of a theme, across the width of its row.
    Theme(AnyElement),
}

impl Entry {
    fn opens(row: Row, on_click: OnClick) -> Self {
        Self::Opens(Box::new(row), on_click)
    }
}

/// Settings under their title, or beside it on a wide page.
fn group(ui: &Ui, title: &'static str, entries: Vec<Entry>) -> Div {
    let count = entries.len();
    let beside = ui.content() >= BESIDE;
    div()
        .w_full()
        .max_w(rem(FORM_MAX_WIDTH))
        .flex()
        .map(|group| {
            if beside {
                group.child(div().w(rem(200.)).flex_shrink_0().child(header(title)))
            } else {
                group.flex_col().child(header(title))
            }
        })
        .child(column().flex_1().min_w_0().gap(rem(SEGMENT_GAP)).children(
            entries.into_iter().enumerate().map(move |(index, entry)| {
                let corners = segment(index, count);
                match entry {
                    Entry::Opens(row, on_click) => row.corners(corners).on_click(on_click),
                    Entry::Theme(themes) => theme_row(ui, themes, corners),
                }
            }),
        ))
}

fn theme_row(ui: &Ui, themes: AnyElement, corners: Corners<Pixels>) -> Div {
    let inline = ui.content() >= BESIDE;
    div()
        .flex()
        .w_full()
        .map(|entry| {
            if inline {
                entry.items_center().justify_between()
            } else {
                entry.flex_col()
            }
        })
        .px(rem(16.))
        .py(rem(12.))
        .gap(rem(12.))
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_br(corners.bottom_right)
        .rounded_bl(corners.bottom_left)
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(
            row()
                .gap(rem(ROW_LEADING_GAP))
                .child(glyph(icon("contrast"), 24., ColorRole::ON_SURFACE_VARIANT))
                .child(text(
                    TypeRole::TitleMedium,
                    ColorRole::ON_SURFACE,
                    texts::settings_theme(),
                )),
        )
        .child(
            div()
                .when(inline, |themes| themes.w(rem(300.)))
                .child(themes),
        )
}

fn skip_switch(app: &SomeApp, ui: &Ui) -> impl IntoElement {
    div().child(
        MaterialSwitch::new("skips", "SponsorBlock")
            .show_label(false)
            .checked(app.settings.skips)
            .icons(SwitchIcons::Selected)
            .on_change(ui.on(|app, on: &bool, _, _| app.set_skips(*on))),
    )
}

fn themes(app: &SomeApp, ui: &Ui) -> impl IntoElement {
    ConnectedButtonGroup::new("themes", texts::settings_theme())
        .options(Mode::ALL.map(|(_, key, label)| (key, label())))
        .selected(app.settings.theme.key())
        .variant(ButtonVariant::Filled)
        .full_width()
        .on_change(ui.on(|app, key: &SharedString, _, _| {
            if let Some((mode, ..)) = Mode::ALL
                .into_iter()
                .find(|(_, mode, _)| *mode == key.as_ref())
            {
                app.set(|settings| settings.theme = mode);
            }
        }))
}
