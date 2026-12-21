use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    theme::Mode,
    ui::*,
};

pub const QUALITIES: [&str; 7] = [
    "Auto, adapts to your connection",
    "2160p",
    "1440p",
    "1080p",
    "720p",
    "480p",
    "360p",
];
pub const LANGUAGES: [&str; 3] = ["System default", "English", "Turkish"];

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let ask = |dialog: Dialog| ui.act(move |app, _, _| app.ask(dialog));
    let quality = QUALITIES[app.picked("quality").unwrap_or(0)];
    let language = LANGUAGES[app.picked("language").unwrap_or(0)];
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(group(
            "Appearance",
            vec![
                Entry::Theme(themes(app, ui).into_any_element()),
                Entry::Opens(
                    icon_row("language", "language", "Language").details(language),
                    Box::new(ask(Dialog::Language)),
                ),
            ],
        ))
        .child(group(
            "Playback",
            vec![
                Entry::Opens(
                    icon_row("quality", "high_quality", "Default video quality").details(quality),
                    Box::new(ask(Dialog::Quality)),
                ),
                Entry::Opens(
                    icon_row("sponsorblock", "fast_forward", "SponsorBlock")
                        .details("Skip sponsors, self-promotion and reminders")
                        .trailing(switch(app, ui, "sponsorblock", "SponsorBlock")),
                    Box::new(ui.act(|app, _, _| app.toggle("sponsorblock"))),
                ),
            ],
        ))
        .child(group(
            "Subscriptions",
            vec![
                Entry::Opens(
                    icon_row("import", "subscriptions", "Import YouTube subscriptions").details(
                        if app.is_on("no-subscriptions") {
                            "Choose subscriptions.csv or a Google Takeout zip"
                        } else {
                            "24 channels"
                        },
                    ),
                    Box::new(ui.act(|app, _, _| {
                        if app.is_on("no-subscriptions") {
                            app.toggle("no-subscriptions");
                        }
                    })),
                ),
                Entry::Opens(
                    icon_row("export", "file_upload", "Export subscriptions")
                        .details("As subscriptions.csv, the way YouTube exports it"),
                    Box::new(ui.act(|app, _, cx| app.say("Subscriptions exported", cx))),
                ),
                Entry::Opens(
                    icon_row("clear-feed", "cleaning_services", "Clear saved videos")
                        .details("Videos are fetched again on the next refresh"),
                    Box::new(ui.act(|app, _, cx| app.say("Saved videos cleared", cx))),
                ),
                Entry::Opens(
                    icon_row("remove", "delete", "Remove subscriptions")
                        .details("Home shows live streams again"),
                    Box::new(ask(Dialog::RemoveSubscriptions)),
                ),
            ],
        ))
        .child(group(
            "Search",
            vec![Entry::Opens(
                icon_row("clear-history", "history", "Clear search history")
                    .details("5 past searches"),
                Box::new(ask(Dialog::ClearHistory)),
            )],
        ));
    scroll_page(ui, "settings", LIST_MAX_WIDTH, 16., content)
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Entry {
    Opens(Row, OnClick),
    /// The choice of a theme, across the width of its row.
    Theme(AnyElement),
}

fn group(title: &'static str, entries: Vec<Entry>) -> Div {
    let count = entries.len();
    column()
        .w_full()
        .child(header(title))
        .child(column().w_full().gap(rem(SEGMENT_GAP)).children(
            entries.into_iter().enumerate().map(move |(index, entry)| {
                let corners = segment(index, count);
                match entry {
                    Entry::Opens(row, on_click) => row.corners(corners).on_click(on_click),
                    Entry::Theme(themes) => theme_row(themes, corners),
                }
            }),
        ))
}

fn theme_row(themes: AnyElement, corners: Corners<Pixels>) -> Div {
    column()
        .w_full()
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
                .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, "Theme")),
        )
        .child(themes)
}

fn switch(app: &SomeApp, ui: &Ui, key: &'static str, label: &'static str) -> impl IntoElement {
    div().child(
        MaterialSwitch::new((key, 0usize), label)
            .show_label(false)
            .checked(app.is_on(key))
            .icons(SwitchIcons::Selected)
            .on_change(ui.on(move |app, _: &bool, _, _| app.toggle(key))),
    )
}

fn themes(app: &SomeApp, ui: &Ui) -> impl IntoElement {
    ConnectedButtonGroup::new("themes", "Theme")
        .options(Mode::ALL.map(|(_, key, label)| (key, label)))
        .selected(app.mode.key())
        .variant(ButtonVariant::Filled)
        .full_width()
        .on_change(ui.on(|app, key: &SharedString, _, _| {
            if let Some((mode, ..)) = Mode::ALL
                .into_iter()
                .find(|(_, mode, _)| *mode == key.as_ref())
            {
                app.mode = mode;
            }
        }))
}
