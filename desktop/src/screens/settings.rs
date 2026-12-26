use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::releases::Release;

use super::sync;
use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    language::Language,
    settings::QUALITIES,
    subscriptions::Import,
    theme::Mode,
    ui::*,
    updates::{self, Look},
    words,
};

fn quality_name(lines: u32) -> SharedString {
    words::quality(&format!("{lines}p"), lines).into()
}

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let ask = |dialog: Dialog| ui.act(move |app, _, _| app.ask(dialog));
    let menu = |key: &'static str| ui.act(move |app, _, _| app.open_menu = Some(key));
    let group = |title, entries| group(ui, title, entries);
    let list = &app.subscriptions;
    let place = |quality: u32| QUALITIES.iter().position(|lines| *lines == quality);
    // Auto comes before them.
    let quality = app.settings.quality.and_then(place).map_or(0, |at| at + 1);
    let language = Language::all()
        .position(|language| language == app.settings.language)
        .unwrap_or(0);
    let importing = list.import == Import::Reading;
    let has_channels = !list.is_empty() && !importing;
    let content = column()
        .gap(rem(GROUP_GAP))
        .children(app.news().map(|news| news_card(ui, news)))
        .child(group(
            texts::settings_section_appearance(),
            vec![
                Entry::Choice {
                    symbol: "contrast",
                    title: texts::settings_theme(),
                    choice: themes(app, ui).into_any_element(),
                },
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
                        [texts::player_quality_auto().into()]
                            .into_iter()
                            .chain(QUALITIES.map(quality_name)),
                        quality,
                        |app, index, _, _| {
                            let lines = index.checked_sub(1).map(|index| QUALITIES[index]);
                            app.set(|settings| settings.quality = lines)
                        },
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
            texts::settings_section_downloads(),
            downloads(app, ui),
        ))
        .child(group(texts::settings_section_sync(), syncing(app, ui)))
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
        ))
        .child(group(texts::settings_section_about(), about(app, ui)));
    under_bar(
        page_bar(ui, texts::tab_settings(), None, None),
        scroll_page(ui, "settings", 8., content),
    )
}

/// The width from which the groups' titles lie beside them.
const BESIDE: f32 = 640.;

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Entry {
    Opens(Box<Row>, OnClick),
    /// Only what is on it can be pressed.
    Still(Box<Row>),
    /// A choice of a few, across the width of its row.
    Choice {
        symbol: &'static str,
        title: &'static str,
        choice: AnyElement,
    },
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
                    Entry::Still(row) => row.corners(corners).still(),
                    Entry::Choice {
                        symbol,
                        title,
                        choice,
                    } => choice_row(ui, symbol, title, choice, corners),
                }
            }),
        ))
}

fn choice_row(
    ui: &Ui,
    symbol: &'static str,
    title: &'static str,
    choice: AnyElement,
    corners: Corners<Pixels>,
) -> Div {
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
                .child(glyph(icon(symbol), 24., ColorRole::ON_SURFACE_VARIANT))
                .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, title)),
        )
        .child(
            div()
                .when(inline, |choice| choice.w(rem(300.)))
                .child(choice),
        )
}

/// Whether a video's quality is asked for each time, or else which one it is downloaded in.
fn downloads(app: &SomeApp, ui: &Ui) -> Vec<Entry> {
    const KEY: &str = "download-quality";
    let asks = app.settings.asks_quality;
    let choice = ConnectedButtonGroup::new("download-mode", texts::settings_download_mode())
        .options([
            ("now", texts::settings_download_now()),
            ("ask", texts::settings_download_ask()),
        ])
        .selected(if asks { "ask" } else { "now" })
        .variant(ButtonVariant::Filled)
        .full_width()
        .on_change(ui.on(|app, key: &SharedString, _, _| {
            let asks = key.as_ref() == "ask";
            app.set(|settings| settings.asks_quality = asks);
        }));
    let mode = Entry::Choice {
        symbol: "download",
        title: texts::settings_download_mode(),
        choice: choice.into_any_element(),
    };
    let most = app.settings.download_quality;
    let picked = QUALITIES.iter().position(|lines| *lines == most);
    let quality = (!asks).then(|| {
        let title = texts::settings_download_quality();
        let menu = choice_menu(
            app,
            ui,
            KEY,
            QUALITIES.map(quality_name),
            picked.unwrap_or(0),
            |app, index, _, _| app.set(|settings| settings.download_quality = QUALITIES[index]),
        );
        Entry::opens(
            icon_row("download-quality-row", "smart_display", title).trailing(menu),
            Box::new(ui.act(|app, _, _| app.open_menu = Some(KEY))),
        )
    });
    [mode].into_iter().chain(quality).collect()
}

/// Tells of a new version, until the user closes it.
fn news_card(ui: &Ui, news: &Release) -> Div {
    let page = news.page.clone();
    icon_row("update", "new_releases", texts::update_title(&news.version))
        .selected(true)
        .details(texts::update_open())
        .trailing(
            // On a container of its own colour a tonal one wouldn't be seen.
            IconButton::new("close-update", icon("close"), texts::close())
                .on_click(ui.act(|app, _, _| app.close_news())),
        )
        .on_click(move |_, _, cx| cx.open_url(&page))
}

/// The version, whether there is a newer one, and where to find out more.
fn about(app: &SomeApp, ui: &Ui) -> Vec<Entry> {
    let (updates, asking) = (&app.updates, app.updates.look == Look::Asking);
    let version = icon_row("version", "info", texts::about_version(updates::VERSION));
    let version = match (updates.look, updates.found()) {
        (Look::Asking, _) => version.details(texts::update_checking()),
        (Look::Failed, _) => version.details(texts::update_failed()).failed(true),
        (_, Some(found)) => version.details(texts::update_available(&found.version)),
        (_, None) if updates.is_fresh() => version.details(texts::update_none()),
        _ => version,
    };
    let button = material_button("check-version", ButtonVariant::Tonal).disabled(asking);
    let button = match updates.found() {
        Some(found) if !asking => {
            let page = found.page.clone();
            button
                .child(texts::update_open())
                .on_click(move |_, _, cx| cx.open_url(&page))
        }
        _ => button
            .child(texts::update_check())
            .on_click(ui.act(|app, _, cx| app.look(true, cx))),
    };
    let leads_out = || glyph(icon("open_in_new"), 20., ColorRole::ON_SURFACE_VARIANT);
    let link = |key, symbol, title: &'static str, address: &'static str| {
        Entry::opens(
            icon_row(key, symbol, title).ending(leads_out()),
            Box::new(move |_, _, cx| cx.open_url(address)),
        )
    };
    let on = app.settings.updates;
    vec![
        Entry::Still(Box::new(version.trailing(button))),
        Entry::opens(
            icon_row(
                "announce-updates",
                "notifications",
                texts::settings_update_news(),
            )
            .details(texts::settings_update_news_summary())
            .trailing(
                MaterialSwitch::new("updates", texts::settings_update_news())
                    .show_label(false)
                    .checked(on)
                    .icons(SwitchIcons::Selected)
                    .on_change(ui.on(|app, on: &bool, _, cx| app.set_updates(*on, cx))),
            ),
            Box::new(ui.act(|app, _, cx| app.set_updates(!app.settings.updates, cx))),
        ),
        link("github", "code", texts::about_github(), updates::GITHUB),
        link(
            "website",
            "public",
            texts::about_website(),
            updates::WEBSITE,
        ),
        Entry::opens(
            icon_row("report", "bug_report", texts::about_report()).ending(leads_out()),
            Box::new(ui.act(|app, _, _| app.ask(Dialog::Report))),
        ),
    ]
}

/// Whether the user's devices are synced, and which these are.
fn syncing(app: &SomeApp, ui: &Ui) -> Vec<Entry> {
    let state = &app.sync.state;
    let mut entries = vec![Entry::opens(
        sync::switch(app, ui),
        Box::new(ui.act(|app, _, _| app.set_sync(!app.sync.state.on))),
    )];
    if state.on {
        let devices = state.devices.iter().enumerate();
        let devices = devices.map(|(index, device)| sync::paired(ui, index, device));
        entries.extend(devices.map(|row| Entry::Still(Box::new(row))));
        entries.push(Entry::opens(
            icon_row("add-device", "add", texts::sync_add()),
            Box::new(ui.act(|app, _, _| app.add_device(true))),
        ));
    }
    entries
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
