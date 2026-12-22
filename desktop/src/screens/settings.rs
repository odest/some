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
const QUALITIES: [(&str, Option<u32>); 7] = [
    (n("Auto"), None),
    ("2160p", Some(2160)),
    ("1440p", Some(1440)),
    ("1080p", Some(1080)),
    ("720p", Some(720)),
    ("480p", Some(480)),
    ("360p", Some(360)),
];

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let ask = |dialog: Dialog| ui.act(move |app, _, _| app.ask(dialog));
    let menu = |key: &'static str| ui.act(move |app, _, _| app.open_menu = Some(key));
    let group = |title, entries| group(ui, title, entries);
    let list = &app.subscriptions;
    let quality = QUALITIES
        .iter()
        .position(|(_, lines)| *lines == app.settings.quality)
        .unwrap_or(0);
    let language = Language::ALL
        .iter()
        .position(|(language, _)| *language == app.settings.language)
        .unwrap_or(0);
    let importing = list.import == Import::Reading;
    let has_channels = !list.is_empty() && !importing;
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(group(
            t("Appearance"),
            vec![
                Entry::Theme(themes(app, ui).into_any_element()),
                Entry::Opens(
                    icon_row("language-row", "language", t("Language")).trailing(choice_menu(
                        app,
                        ui,
                        "language",
                        &Language::ALL.map(|(_, label)| t(label)),
                        language,
                        |app, index, window, cx| app.speak(Language::ALL[index].0, window, cx),
                    )),
                    Box::new(menu("language")),
                ),
            ],
        ))
        .child(group(
            t("Playback"),
            vec![
                Entry::Opens(
                    icon_row("quality-row", "high_quality", t("Default video quality"))
                        .details(t("Auto adapts to your connection"))
                        .trailing(choice_menu(
                            app,
                            ui,
                            "quality",
                            &QUALITIES.map(|(label, _)| t(label)),
                            quality,
                            |app, index, _, _| {
                                app.set(|settings| settings.quality = QUALITIES[index].1)
                            },
                        )),
                    Box::new(menu("quality")),
                ),
                Entry::Opens(
                    icon_row("sponsorblock", "fast_forward", "SponsorBlock")
                        .details(t("Skip sponsors, self-promotion and reminders"))
                        .trailing(skip_switch(app, ui)),
                    Box::new(ui.act(|app, _, _| app.set(|settings| settings.skips ^= true))),
                ),
            ],
        ))
        .child(group(
            t("Subscriptions"),
            vec![
                Entry::Opens(
                    icon_row("import", "subscriptions", t("Import YouTube subscriptions"))
                        .details(match list.import {
                            Import::Reading => t("Importing…").into(),
                            Import::Failed => t("Couldn't import this file.").into(),
                            Import::None if list.is_empty() => {
                                t("Choose subscriptions.csv or a Google Takeout zip").into()
                            }
                            Import::None => words::channels(list.len()),
                        })
                        .failed(list.import == Import::Failed)
                        .enabled(!importing),
                    Box::new(ui.act(|app, _, cx| app.import_subscriptions(cx))),
                ),
                Entry::Opens(
                    icon_row("export", "file_upload", t("Export subscriptions"))
                        .details(t("As subscriptions.csv, the way YouTube exports it"))
                        .enabled(has_channels),
                    Box::new(ui.act(|app, _, cx| app.export_subscriptions(cx))),
                ),
                Entry::Opens(
                    icon_row("clear-feed", "cleaning_services", t("Clear saved videos"))
                        .details(t("Videos are fetched again on the next refresh"))
                        .enabled(has_channels),
                    Box::new(ui.act(|app, _, cx| app.forget_newest(cx))),
                ),
                Entry::Opens(
                    icon_row("remove", "delete", t("Remove subscriptions"))
                        .details(t("Home shows live streams again"))
                        .enabled(has_channels),
                    Box::new(ask(Dialog::RemoveSubscriptions)),
                ),
            ],
        ))
        .child(group(
            t("Search@settings"),
            vec![Entry::Opens(
                icon_row("clear-history", "history", t("Clear search history"))
                    .details(words::past_searches(app.searches.len()))
                    .enabled(!app.searches.is_empty()),
                Box::new(ask(Dialog::ClearHistory)),
            )],
        ));
    under_bar(
        page_bar(ui, t("Settings"), None, None),
        scroll_page(ui, "settings", FULL_WIDTH, 8., content),
    )
}

/// The width from which the groups' titles lie beside them.
const BESIDE: f32 = 640.;

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Entry {
    Opens(Row, OnClick),
    /// The choice of a theme, across the width of its row.
    Theme(AnyElement),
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
                    t("Theme"),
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
            .on_change(ui.on(|app, on: &bool, _, _| app.set(|settings| settings.skips = *on))),
    )
}

fn themes(app: &SomeApp, ui: &Ui) -> impl IntoElement {
    ConnectedButtonGroup::new("themes", t("Theme"))
        .options(Mode::ALL.map(|(_, key, label)| (key, t(label))))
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
