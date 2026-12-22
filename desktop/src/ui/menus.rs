use gpui_kit::{prelude::*, *};
use gpui_kit_material::{icons::Icon, prelude::*};

use super::*;
use crate::{
    actions::Action,
    media::{Items, Kind},
};

pub fn menu_icon(icon: Icon) -> Icon {
    glyph(icon, 20., ColorRole::ON_SURFACE_VARIANT)
}

/// What a menu offers for `media`, in the mobile app's order.
pub fn media_items(ui: &Ui, media: &Media) -> Vec<MaterialMenuItem> {
    let item = |symbol: &'static str, label: &'static str| {
        MaterialMenuItem::new(label).leading(menu_icon(icon(symbol)))
    };
    let one = |action: Action| {
        let items = Items::new(vec![media.clone()]);
        item(action.symbol(), action.label())
            .on_click(ui.act(move |app, _, cx| app.act(action, items.clone(), cx)))
    };
    let all = |actions: &[Action]| actions.iter().copied().map(one).collect::<Vec<_>>();
    let artists = || {
        let named = |page: Page| {
            MaterialMenuItem::new(format!("Go to {}", page.name()))
                .leading(menu_icon(icon("person")))
                .on_click(ui.open(page))
        };
        media.artists().into_iter().map(named).collect::<Vec<_>>()
    };
    let channel = || {
        let page = media.channel()?.page()?;
        Some(item("account_circle", "Go to channel").on_click(ui.open(page)))
    };
    let play_all = || item("play_arrow", "Play all").on_click(ui.play_list(media, false));
    let shuffle = || item("shuffle", "Shuffle").on_click(ui.play_list(media, true));
    use Action::*;
    match media.kind() {
        Kind::Song => all(&[Like, Next, Queue, Add, AsMusic, AsVideo])
            .into_iter()
            .chain(artists())
            .chain([one(Share)])
            .collect(),
        Kind::LocalSong => all(&[Like, Next, Queue, Add, Delete]),
        Kind::Video => all(&[Like, Later, Add, AsVideo, AsMusic, Share]),
        Kind::LocalVideo => all(&[Like, Add, Delete]),
        Kind::Music => [play_all(), shuffle()]
            .into_iter()
            .chain(all(&[Next, Queue]))
            .chain(artists())
            .chain(all(&[Save, Share]))
            .collect(),
        Kind::Videos => [play_all(), shuffle()]
            .into_iter()
            .chain(channel())
            .chain(all(&[Save, Share]))
            .collect(),
        Kind::OwnMusic => [play_all(), shuffle()]
            .into_iter()
            .chain(all(&[Next, Queue]))
            .collect(),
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
                let action = Action::Remove;
                let removed = Items::new(vec![item.media().clone()]);
                items.insert(
                    after_add,
                    MaterialMenuItem::new(action.label())
                        .leading(menu_icon(icon(action.symbol())))
                        .on_click(ui.act(move |app, _, cx| app.act(action, removed.clone(), cx))),
                );
            }
            let from = item.clone();
            // Before sharing it, or deleting what is on the computer.
            items.insert(
                items.len() - 1,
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
