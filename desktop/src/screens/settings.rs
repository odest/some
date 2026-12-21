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
                Entry::Still(icon_row("theme", "contrast", "Theme").trailing(themes(app, ui))),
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
                    icon_row("import", "subscriptions", "Import YouTube subscriptions")
                        .details("Choose subscriptions.csv or a Google Takeout zip"),
                    Box::new(ui.act(|app, _, cx| app.say("Subscriptions imported", cx))),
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
                    .details("6 past searches"),
                Box::new(ask(Dialog::ClearHistory)),
            )],
        ))
        .child(group(
            "Assistant",
            vec![Entry::Opens(
                icon_row("use-assistant", "auto_awesome", "Use the assistant")
                    .details("Find, play and download by voice")
                    .trailing(switch(app, ui, "assistant", "Use the assistant")),
                Box::new(ui.act(|app, _, _| ask_assistant(app))),
            )],
        ));
    scroll_page(ui, "settings", LIST_MAX_WIDTH, 16., content)
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Entry {
    Opens(Row, OnClick),
    /// Only the control at its end does something.
    Still(Row),
}

fn group(title: &'static str, entries: Vec<Entry>) -> Div {
    let count = entries.len();
    column().w_full().gap(rem(4.)).child(header(title)).child(
        column()
            .w_full()
            .gap(rem(SEGMENT_GAP))
            .children(entries.into_iter().enumerate().map(move |(index, entry)| {
                let corners = segment(index, count, 1);
                match entry {
                    Entry::Opens(row, on_click) => row.corners(corners).on_click(on_click),
                    Entry::Still(row) => row.corners(corners).still(),
                }
            })),
    )
}

fn ask_assistant(app: &mut SomeApp) {
    app.ask(if app.is_on("assistant") {
        Dialog::AssistantOff
    } else {
        Dialog::AssistantKey
    });
}

fn switch(app: &SomeApp, ui: &Ui, key: &'static str, label: &'static str) -> impl IntoElement {
    div().pr(rem(8.)).child(
        MaterialSwitch::new((key, 0usize), label)
            .show_label(false)
            .checked(app.is_on(key))
            .icons(SwitchIcons::Selected)
            .on_change(ui.on(move |app, _: &bool, _, _| match key {
                "assistant" => ask_assistant(app),
                _ => app.toggle(key),
            })),
    )
}

fn themes(app: &SomeApp, ui: &Ui) -> impl IntoElement {
    ConnectedButtonGroup::new("themes", "Theme")
        .options(Mode::ALL.map(|(_, key, label)| (key, label)))
        .selected(app.mode.key())
        .on_change(ui.on(|app, key: &SharedString, _, _| {
            if let Some((mode, ..)) = Mode::ALL
                .into_iter()
                .find(|(_, mode, _)| *mode == key.as_ref())
            {
                app.mode = mode;
            }
        }))
}
