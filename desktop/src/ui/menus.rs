use gpui_kit::{prelude::*, *};
use gpui_kit_material::{icons::Icon, prelude::*};

use super::*;
use crate::{app::Dialog, media::Kind};

pub fn menu_icon(icon: Icon) -> Icon {
    glyph(icon, 20., ColorRole::ON_SURFACE_VARIANT)
}

/// What a menu offers for `media`, in the mobile app's order.
pub fn media_items(ui: &Ui, media: &Media) -> Vec<MaterialMenuItem> {
    let item = |symbol: &'static str, label: &'static str| {
        MaterialMenuItem::new(label).leading(menu_icon(icon(symbol)))
    };
    let note = |symbol, label, message: &'static str| {
        item(symbol, label).on_click(ui.act(move |app, _, cx| app.say(message, cx)))
    };
    let like = || note("favorite", "Like", "Liked");
    let next = || note("playlist_play", "Play next", "Playing next");
    let queue = || note("queue_music", "Add to queue", "Added to queue");
    let add = || {
        item("library_add", "Add to playlist")
            .on_click(ui.act(|app, _, _| app.ask(Dialog::AddToPlaylist)))
    };
    let as_music = || note("music_note", "Download as music", "Downloading");
    let as_video = || note("smart_display", "Download as video", "Downloading");
    let artist = || {
        let page = media.artist()?;
        let item = MaterialMenuItem::new(format!("Go to {}", page.name()))
            .leading(menu_icon(icon("person")))
            .on_click(ui.open(page));
        Some(item)
    };
    let channel = || {
        let page = media.channel()?.page()?;
        Some(item("account_circle", "Go to channel").on_click(ui.open(page)))
    };
    let play_all = || item("play_arrow", "Play all").on_click(ui.play_list(media, false));
    let shuffle = || item("shuffle", "Shuffle").on_click(ui.play_list(media, true));
    let save = || note("bookmark", "Save", "Saved");
    let share = || note("share", "Share", "Link copied");
    let delete =
        || item("delete", "Delete").on_click(ui.act(|app, _, _| app.ask(Dialog::DeleteFiles)));
    match media.kind() {
        Kind::Song => [like(), next(), queue(), add(), as_music(), as_video()]
            .into_iter()
            .chain(artist())
            .chain([share()])
            .collect(),
        Kind::LocalSong => vec![like(), next(), queue(), add(), share(), delete()],
        Kind::Video => vec![
            like(),
            note("schedule", "Save to Watch later", "Saved to Watch later"),
            add(),
            as_video(),
            as_music(),
            share(),
        ],
        Kind::LocalVideo => vec![like(), add(), share(), delete()],
        Kind::Music => [play_all(), shuffle(), next(), queue()]
            .into_iter()
            .chain(artist())
            .chain([save(), share()])
            .collect(),
        Kind::Videos => [play_all(), shuffle()]
            .into_iter()
            .chain(channel())
            .chain([save(), share()])
            .collect(),
        Kind::OwnMusic => vec![play_all(), shuffle(), next(), queue()],
        Kind::OwnVideos => vec![play_all(), shuffle()],
        Kind::Channel | Kind::Artist => vec![],
    }
}

/// The menu a right click on its relative parent opens; on the phone a long press does.
pub fn item_menu(ui: &Ui, item: &Item) -> impl IntoElement + use<> {
    let handle = ui.menu_handle(item);
    let (ui, item) = (ui.clone(), item.clone());
    MaterialContextMenu::new((item.id(), "menu"), move |_, _| {
        let mut items = media_items(&ui, item.media());
        if let Some(select) = item.select {
            if matches!(select, Select::PlaylistSongs | Select::PlaylistVideos) {
                let after_add = if item.kind() == Kind::Song { 4 } else { 3 };
                items.insert(
                    after_add,
                    MaterialMenuItem::new("Remove from this playlist")
                        .leading(menu_icon(icon("do_not_disturb_on")))
                        .on_click(ui.act(|app, _, cx| app.say("Removed from this playlist", cx))),
                );
            }
            // Before sharing, and before deleting what is on the computer.
            let end = match item.kind() {
                Kind::LocalSong | Kind::LocalVideo => 2,
                _ => 1,
            };
            let from = item.clone();
            items.insert(
                items.len() - end,
                MaterialMenuItem::new("Select")
                    .leading(menu_icon(icon("check_circle")))
                    .on_click(ui.act(move |app, _, _| app.selection = Selection::start(&from))),
            );
        }
        MaterialMenu::new((item.id(), "items")).items(items)
    })
    .handle(&handle)
}

/// An icon button that opens a menu under it. The popup takes the button's presses itself: a click
/// handler on it too would close the menu again as the mouse button comes up.
pub fn menu_button(
    ui: &Ui,
    key: &'static str,
    symbol: Icon,
    label: &'static str,
    open: bool,
    items: impl IntoIterator<Item = MaterialMenuItem>,
) -> MenuPopup {
    MenuPopup::new(
        (ElementId::from(key), "popup"),
        div()
            .debug_selector(move || key.into())
            .child(IconButton::new(key, symbol, label)),
        MaterialMenu::new((ElementId::from(key), "menu")).items(items),
    )
    .anchor(Anchor::TopRight)
    .open(open)
    .on_open_change(ui.on(move |app, open: &bool, _, _| app.open_menu = open.then_some(key)))
}

/// A button that names the picked one of `labels` and lets another be picked from a menu.
pub fn choice_menu(
    app: &SomeApp,
    ui: &Ui,
    key: &'static str,
    labels: &'static [&'static str],
) -> MenuPopup {
    let picked = app.picked(key).unwrap_or(0);
    MenuPopup::new(
        (ElementId::from(key), "popup"),
        div().debug_selector(move || key.into()).child(
            material_button((ElementId::from(key), "button"), ButtonVariant::Tonal)
                .icon(icon("arrow_drop_down"))
                .icon_position(ButtonIconPosition::Trailing)
                .child(labels[picked]),
        ),
        MaterialMenu::new((ElementId::from(key), "menu")).items(labels.iter().enumerate().map(
            |(index, label)| {
                MaterialMenuItem::new(*label)
                    .selected(index == picked)
                    .on_click(ui.act(move |app, _, _| {
                        app.pick(key, index);
                        app.open_menu = None;
                    }))
            },
        )),
    )
    .anchor(Anchor::TopRight)
    .open(app.open_menu == Some(key))
    .on_open_change(ui.on(move |app, open: &bool, _, _| app.open_menu = open.then_some(key)))
}

/// The orders a list can be put in, and where the picked one is kept.
pub struct Sort {
    pub key: &'static str,
    /// The switch that is on once the order is turned around.
    pub turned: &'static str,
    pub options: &'static [&'static str],
}

/// Picks the order of a list. Picking the current one again turns it around.
pub fn sort_button(app: &SomeApp, ui: &Ui, sort: &'static Sort) -> MenuPopup {
    let picked = app.picked(sort.key).unwrap_or(0);
    let arrow = if app.is_on(sort.turned) {
        "arrow_upward"
    } else {
        "arrow_downward"
    };
    menu_button(
        ui,
        sort.key,
        icon("sort"),
        "Sort by",
        app.open_menu == Some(sort.key),
        sort.options.iter().enumerate().map(|(index, label)| {
            let selected = index == picked;
            let item = MaterialMenuItem::new(*label)
                .leading(menu_icon(icon(if selected {
                    "radio_button_checked"
                } else {
                    "radio_button_unchecked"
                })))
                .on_click(ui.act(move |app, _, _| {
                    if selected {
                        app.toggle(sort.turned);
                    }
                    app.pick(sort.key, index);
                    app.open_menu = None;
                }));
            if selected {
                item.trailing(menu_icon(icon(arrow)))
            } else {
                item
            }
        }),
    )
}
