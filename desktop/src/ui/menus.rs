use gpui_kit::{prelude::*, *};
use gpui_kit_material::{icons::Icon, prelude::*};

use super::*;
use crate::{
    actions::Action,
    media::{Items, Kind},
    views::{Listing, Order},
};

pub fn menu_icon(icon: Icon) -> Icon {
    glyph(icon, 20., ColorRole::ON_SURFACE_VARIANT)
}

/// What the menu of `of` offers, in the mobile app's order.
fn media_items(ui: &Ui, of: &Item) -> Vec<MaterialMenuItem> {
    let media = of.media();
    let in_playlist = matches!(
        of.select,
        Some(Select::PlaylistSongs | Select::PlaylistVideos)
    );
    let item = |symbol: &'static str, label: &'static str| {
        MaterialMenuItem::new(label).leading(menu_icon(icon(symbol)))
    };
    let itself = Items::new(vec![media.clone()]);
    let one = |action: Action| {
        let action = action.fitting(&itself, &ui.library, &ui.downloads)?;
        let items = itself.clone();
        Some(
            item(action.symbol(), action.label())
                .on_click(ui.act(move |app, _, cx| app.act(action, items.clone(), cx))),
        )
    };
    let all = |actions: &[Action]| {
        let actions = actions.iter().copied();
        let actions = actions.filter(|action| *action != Action::Remove || in_playlist);
        actions.filter_map(one).collect::<Vec<_>>()
    };
    let artists = || {
        let named = |page: Page| {
            MaterialMenuItem::new(texts::open_page(page.name()))
                .leading(menu_icon(icon("person")))
                .on_click(ui.open(page))
        };
        media.artists().into_iter().map(named).collect::<Vec<_>>()
    };
    let channel = || {
        let page = media.channel()?.page()?;
        Some(item("account_circle", texts::collection_open_channel()).on_click(ui.open(page)))
    };
    let play_all = || item("play_arrow", texts::play_all()).on_click(ui.play_list(media, false));
    let shuffle = || item("shuffle", texts::shuffle()).on_click(ui.play_list(media, true));
    use Action::*;
    match media.kind() {
        Kind::Song => all(&[Like, Next, Queue, Add, Remove, AsMusic, AsVideo])
            .into_iter()
            .chain(artists())
            .chain(one(Share))
            .collect(),
        Kind::LocalSong => all(&[Like, Next, Queue, Add, Remove, Share, Delete]),
        Kind::Video => all(&[Like, Later, Add, Remove, AsVideo, AsMusic, Share]),
        Kind::LocalVideo => all(&[Like, Add, Remove, Share, Delete]),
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
        let mut items = media_items(&ui, &item);
        if item.select.is_some() {
            let from = item.clone();
            // Before sharing it, after which a file can also be deleted.
            let after = if item.media().file().is_some() { 2 } else { 1 };
            items.insert(
                items.len() - after,
                MaterialMenuItem::new(texts::select())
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
    button_menu(
        ui,
        key,
        IconButton::new(key, symbol, label),
        label,
        open,
        items,
    )
}

/// The same with a `button` of another look, which has no click handler.
pub fn button_menu(
    ui: &Ui,
    key: &'static str,
    button: IconButton,
    label: &'static str,
    open: bool,
    items: impl IntoIterator<Item = MaterialMenuItem>,
) -> MenuPopup {
    MenuPopup::new(
        (ElementId::from(key), "popup"),
        div()
            .debug_selector(move || key.into())
            .child(tip(button, key, label)),
        MaterialMenu::new((ElementId::from(key), "menu")).items(items),
    )
    .anchor(Anchor::TopRight)
    .open(open)
    .on_open_change(ui.on(move |app, open: &bool, _, _| app.open_menu = open.then_some(key)))
}

/// An icon button that shows `content` under it, which is only looked at. While that is open, a press
/// anywhere closes it.
pub fn info_button(
    ui: &Ui,
    key: &'static str,
    symbol: Icon,
    label: &'static str,
    open: bool,
    content: Div,
) -> gpui_base::Popover {
    let popup = content
        .p(rem(16.))
        .max_w(rem(320.))
        .rounded(rem(16.))
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
        .shadow_md();
    let button = IconButton::new(key, symbol, label)
        .on_click(ui.act(move |app, _, _| app.open_menu = Some(key)));
    gpui_base::Popover::new((ElementId::from(key), "popup"))
        .anchor(Anchor::TopRight)
        .offset(px(4.))
        .trigger_with(move |_, _, _| {
            div()
                .debug_selector(move || key.into())
                .child(tip(button, key, label))
                .into_any_element()
        })
        .content(move |_, _, _| popup)
        .open(open)
        .on_open_change(ui.on(move |app, open: &bool, _, _| app.open_menu = open.then_some(key)))
}

/// A button that names the `picked` one of `labels` and lets another be picked from a menu.
pub fn choice_menu(
    app: &SomeApp,
    ui: &Ui,
    key: &'static str,
    labels: impl IntoIterator<Item = SharedString>,
    picked: usize,
    pick: fn(&mut SomeApp, usize, &mut Window, &mut Context<SomeApp>),
) -> MenuPopup {
    let labels: Vec<SharedString> = labels.into_iter().collect();
    MenuPopup::new(
        (ElementId::from(key), "popup"),
        div().debug_selector(move || key.into()).child(
            material_button((ElementId::from(key), "button"), ButtonVariant::Tonal)
                .icon(icon("arrow_drop_down"))
                .icon_position(ButtonIconPosition::Trailing)
                .child(labels[picked].clone()),
        ),
        MaterialMenu::new((ElementId::from(key), "menu")).items(
            labels.into_iter().enumerate().map(|(index, label)| {
                MaterialMenuItem::new(label)
                    .selected(index == picked)
                    .on_click(ui.act(move |app, window, cx| {
                        pick(app, index, window, cx);
                        app.open_menu = None;
                    }))
            }),
        ),
    )
    .anchor(Anchor::TopRight)
    .open(app.open_menu == Some(key))
    .on_open_change(ui.on(move |app, open: &bool, _, _| app.open_menu = open.then_some(key)))
}

/// Picks the order of `list`. Picking the current one again turns it around.
pub fn sort_button(app: &SomeApp, ui: &Ui, list: &'static Listing) -> MenuPopup {
    let button = IconButton::new(list.key, icon("sort"), texts::list_sort());
    sort_menu(app, ui, list, button)
}

/// The same among the buttons of a page about one thing.
pub fn wide_sort_button(app: &SomeApp, ui: &Ui, list: &'static Listing) -> MenuPopup {
    let button = big_icon_button(list.key, icon("sort"), texts::list_sort()).w_full();
    sort_menu(app, ui, list, button)
}

fn sort_menu(app: &SomeApp, ui: &Ui, list: &'static Listing, button: IconButton) -> MenuPopup {
    let order = app.views.order(list);
    let arrow = if order.descends() {
        "arrow_downward"
    } else {
        "arrow_upward"
    };
    button_menu(
        ui,
        list.key,
        button,
        texts::list_sort(),
        app.open_menu == Some(list.key),
        list.sorts.iter().map(|sort| {
            let selected = *sort == order.sort;
            let next = if selected {
                order.turned()
            } else {
                Order::by(*sort)
            };
            let item = MaterialMenuItem::new(sort.label())
                .leading(menu_icon(icon(if selected {
                    "radio_button_checked"
                } else {
                    "radio_button_unchecked"
                })))
                .on_click(ui.act(move |app, _, _| {
                    app.set_order(list, next);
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
