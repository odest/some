use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::app::{Kept, Page, Tab};

pub const RAIL_WIDTH: f32 = 96.;
pub const RAIL_OPEN_WIDTH: f32 = 240.;

/// The app's tabs down the side of the window: icons over their labels, and beside them once
/// `open`, with the library's lists and the `subscriptions` that uploaded last under them. The search isn't here: a
/// wide window has it at the top.
pub fn rail(
    ui: &Ui,
    selected: Tab,
    page: Option<&Page>,
    subscriptions: &Items,
    open: bool,
    width: f32,
) -> Stateful<Div> {
    /// How many of the subscriptions are in it.
    const CHANNELS: usize = 8;
    // A closing rail keeps its labels until it is about as narrow as without them.
    let open = open || width > RAIL_WIDTH + 40.;
    let is_shortcut = open && page.is_some_and(|page| SHORTCUTS.iter().any(|(at, ..)| at == page));
    let item = |(tab, key, label, symbol): (Tab, &'static str, TextFn, &'static str)| {
        let selected = tab == selected && !is_shortcut;
        let press = ui.act(move |app, window, cx| app.press_tab(tab, window, cx));
        if open {
            let symbol = if selected {
                filled(symbol)
            } else {
                icon(symbol)
            };
            let symbol = |ink| {
                Badge::small((ElementId::from(key), "news"))
                    .visible(tab == Tab::Settings && ui.has_update)
                    .anchor(glyph(symbol, 24., ink))
                    .into_any_element()
            };
            wide_item(key, label(), symbol, selected, press).into_any_element()
        } else {
            NavigationItem::new(key, nav_item(ui, tab))
                .selected(selected)
                .on_click(press)
                .into_any_element()
        }
    };
    let (settings, tabs): (Vec<_>, Vec<_>) = Tab::ALL
        .into_iter()
        .filter(|(tab, ..)| *tab != Tab::Search)
        .partition(|(tab, ..)| *tab == Tab::Settings);
    let title = |title: &'static str| {
        text(TypeRole::TitleSmall, ColorRole::ON_SURFACE_VARIANT, title)
            .px(rem(16.))
            .pt(rem(20.))
            .pb(rem(8.))
    };
    let lists = open.then(|| {
        column()
            .w_full()
            .child(title(texts::playlists()))
            .children(SHORTCUTS.into_iter().map(|(at, key, label, symbol)| {
                let selected = page == Some(&at);
                let symbol = |ink| glyph(icon(symbol), 24., ink).into_any_element();
                let press = ui.act(move |app, _, _| app.go_to(Tab::Library, at.clone()));
                wide_item(key, label(), symbol, selected, press)
            }))
            .children((!subscriptions.is_empty()).then(|| title(texts::subscriptions())))
            .children(subscriptions.iter().take(CHANNELS).enumerate().filter_map(
                |(index, channel)| {
                    let at = channel.page()?;
                    Some(wide_item(
                        ("rail-channel", index),
                        channel.title(),
                        |_| shaped(channel, 24.).into_any_element(),
                        page == Some(&at),
                        ui.act(move |app, _, _| app.go_to(Tab::Home, at.clone())),
                    ))
                },
            ))
    });
    column()
        .id("rail")
        .debug_selector(|| "rail".into())
        .role(Role::Navigation)
        .aria_label(texts::navigation())
        .relative()
        .w(rem(width))
        .h_full()
        .flex_shrink_0()
        .overflow_hidden()
        .gap(rem(4.))
        .pt(rem(4.))
        .pb(rem(8.))
        .when(open, |items| items.px(rem(12.)))
        .when(!open, |items| items.items_center())
        .children(tabs.into_iter().map(&item))
        .child(match lists {
            Some(lists) => scroll_area(ui, "rail-lists", lists).w_full().mb(rem(8.)),
            None => div().flex_1(),
        })
        .children(settings.into_iter().map(&item))
}

/// The lists of the library that an open rail leads to.
const SHORTCUTS: [(Page, &str, TextFn, &str); 5] = [
    (
        Page::Kept(Kept::LikedSongs),
        "rail-songs",
        texts::library_liked_songs,
        "favorite",
    ),
    (
        Page::Kept(Kept::LikedVideos),
        "rail-videos",
        texts::library_liked_videos,
        "thumb_up",
    ),
    (
        Page::Kept(Kept::WatchLater),
        "rail-later",
        texts::library_watch_later,
        "schedule",
    ),
    (
        Page::Playlists,
        "rail-playlists",
        texts::playlists_all,
        "queue_music",
    ),
    (Page::Saved, "rail-saved", texts::library_saved, "bookmark"),
];

fn wide_item(
    key: impl Into<ElementId>,
    label: impl Into<SharedString>,
    leading: impl FnOnce(ColorRole) -> AnyElement,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    const HEIGHT: f32 = 44.;
    let label = label.into();
    let ink = if selected {
        ColorRole::ON_SECONDARY_CONTAINER
    } else {
        ColorRole::ON_SURFACE_VARIANT
    };
    row()
        .relative()
        .w_full()
        .h(rem(HEIGHT))
        .flex_shrink_0()
        .px(rem(16.))
        .gap(rem(12.))
        .rounded_full()
        .when(selected, |item| {
            item.bg(color(ColorRole::SECONDARY_CONTAINER))
        })
        .child(tap(key, label.clone(), all(HEIGHT / 2.), on_click))
        .child(leading(ink))
        .child(text(TypeRole::LabelLarge, ink, label).truncate())
}

/// `tab` as the library's navigation components take it.
pub fn nav_item(ui: &Ui, tab: Tab) -> NavItem {
    let (_, key, label, symbol) = Tab::ALL
        .into_iter()
        .find(|(item, ..)| *item == tab)
        .expect("every tab is listed");
    let symbol = gpui_kit_material::icons::Symbol::named(symbol).expect("a Material Symbol");
    let item = NavItem::new(key, label(), NavIcon::symbol(symbol));
    if tab == Tab::Settings && ui.has_update {
        item.badge(NavBadge::Small)
    } else {
        item
    }
}
