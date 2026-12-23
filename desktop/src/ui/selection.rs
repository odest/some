use std::collections::BTreeSet;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::music::Collection;

use super::*;
use crate::{
    actions::Action,
    media::{Items, Kind, Media},
};

/// A list whose items can be selected, which decides what can be done with them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Select {
    Songs,
    Videos,
    DeviceSongs,
    DeviceVideos,
    LikedSongs,
    LikedVideos,
    WatchLater,
    PlaylistSongs,
    PlaylistVideos,
    /// Albums and playlists of others, as a channel or a search shows them
    Lists,
    /// Those kept in the library
    Saved,
    Subscriptions,
}

/// Item `index` of `list`, which shows `items`.
#[derive(Clone)]
pub struct Item {
    pub list: &'static str,
    pub index: usize,
    pub items: Items,
    /// How its list is selected from, where it can be.
    pub select: Option<Select>,
    pub then: Then,
}

/// What plays after a song that is pressed.
#[derive(Clone, Default)]
pub enum Then {
    /// Songs like it
    #[default]
    Radio,
    /// The same, after a music video, of which only the sound plays
    Sound,
    /// The rest of its list, which can be an album or a playlist
    Rest(Option<Collection>),
}

impl Item {
    pub fn new(list: &'static str, index: usize, items: &Items) -> Self {
        Self {
            list,
            index,
            items: items.clone(),
            select: None,
            then: Then::default(),
        }
    }

    pub fn then(self, then: Then) -> Self {
        Self { then, ..self }
    }

    pub fn of(self, select: Select) -> Self {
        Self {
            select: Some(select),
            ..self
        }
    }

    pub fn id(&self) -> ElementId {
        (self.list, self.index).into()
    }

    pub fn media(&self) -> &Media {
        &self.items[self.index]
    }

    pub fn kind(&self) -> Kind {
        self.media().kind()
    }
}

/// The items picked from one list.
#[derive(Clone)]
pub struct Selection {
    list: &'static str,
    select: Select,
    items: Items,
    picked: BTreeSet<usize>,
    /// Where a range picked with Shift starts.
    last: usize,
}

impl Selection {
    /// Starts with `item`, if its list can be selected from.
    pub fn start(item: &Item) -> Option<Self> {
        Some(Self {
            list: item.list,
            select: item.select?,
            items: item.items.clone(),
            picked: BTreeSet::from([item.index]),
            last: item.index,
        })
    }

    pub fn is_from(&self, item: &Item) -> bool {
        self.list == item.list
    }

    pub fn holds(&self, item: &Item) -> bool {
        self.is_from(item) && self.picked.contains(&item.index)
    }

    /// Whether it is from a list of what is on this computer.
    pub fn is_on_device(&self) -> bool {
        matches!(self.select, Select::DeviceSongs | Select::DeviceVideos)
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    /// Picks everything from the item pressed last to `item`.
    pub fn pick_to(&mut self, item: &Item) {
        self.items = item.items.clone();
        let ends = (self.last.min(item.index), self.last.max(item.index));
        self.picked.extend(ends.0..=ends.1);
    }

    pub fn toggle(&mut self, item: &Item) {
        self.items = item.items.clone();
        self.last = item.index;
        if !self.picked.remove(&item.index) {
            self.picked.insert(item.index);
        }
    }

    /// What is picked, in the order of the list.
    fn picked(&self) -> Items {
        let picked = self.picked.iter();
        Items::new(
            picked
                .filter_map(|index| self.items.get(*index).cloned())
                .collect(),
        )
    }

    pub fn pick_all(&mut self) {
        self.picked = (0..self.items.len()).collect();
    }

    /// What can be picked.
    pub fn items(&self) -> &Items {
        &self.items
    }

    /// Goes on in `items`, which took the place of the list it is from. What is picked stays, as far as
    /// it is still there.
    pub fn follow(&mut self, items: Items) {
        let place = |index: usize| {
            let id = self.items.get(index)?.id();
            // Mostly the list only got longer.
            let same = items.get(index).is_some_and(|item| item.id() == id);
            let found = || items.iter().position(|item| item.id() == id);
            if same { Some(index) } else { found() }
        };
        self.picked = self.picked.iter().filter_map(|&at| place(at)).collect();
        self.last = place(self.last).unwrap_or(0);
        self.items = items;
    }
}

impl Select {
    /// What can be done with the selected items.
    fn actions(self) -> &'static [Action] {
        use Action::*;
        match self {
            Self::Songs => &[Like, Next, Queue, Add, AsVideo, Share],
            Self::Videos => &[Like, Later, Add, AsMusic, Share],
            Self::DeviceSongs => &[Like, Next, Queue, Add, Share],
            Self::DeviceVideos => &[Like, Add, Share],
            Self::LikedSongs => &[Next, Queue, Add, AsMusic, Share],
            Self::PlaylistSongs => &[Like, Next, Queue, Add, AsMusic, Share],
            Self::LikedVideos => &[Later, Add, AsVideo, Share],
            Self::WatchLater => &[Like, Add, AsVideo, Share],
            Self::PlaylistVideos => &[Like, Later, Add, AsVideo, Share],
            Self::Lists | Self::Saved => &[Share],
            Self::Subscriptions => &[],
        }
    }

    /// The action that stays in view on a narrow window too.
    fn primary(self) -> Action {
        match self {
            Self::Songs => Action::AsMusic,
            Self::Videos => Action::AsVideo,
            Self::DeviceSongs | Self::DeviceVideos => Action::Delete,
            Self::LikedSongs | Self::LikedVideos => Action::Unlike,
            Self::WatchLater => Action::NotLater,
            Self::PlaylistSongs | Self::PlaylistVideos => Action::Remove,
            Self::Lists => Action::Save,
            Self::Saved => Action::Forget,
            Self::Subscriptions => Action::Unsubscribe,
        }
    }
}

/// The bar that takes the place of a page's top control while items are selected from a list, which may
/// be there only in part.
pub fn selection_toolbar(
    ui: &Ui,
    selection: &Selection,
    more_open: bool,
    partly_loaded: bool,
) -> Div {
    let wide = ui.width >= MEDIUM;
    let everything = selection.picked.len() == selection.items.len();
    let end = |action: Action| {
        ui.act(move |app, _, cx| {
            if let Some(selection) = app.selection.take() {
                app.act(action, selection.picked(), cx);
            }
        })
    };
    let picked = selection.picked();
    let actions = selection.select.actions().iter();
    let actions: Vec<Action> = actions
        .filter_map(|action| action.fitting(&picked, &ui.library, &ui.downloads))
        .collect();
    let inline = wide || actions.len() <= 1;
    // What can't be done with any of them stays in view, but can't be pressed.
    let usual = selection.select.primary();
    let fitting = usual.fitting(&picked, &ui.library, &ui.downloads);
    let primary = fitting.unwrap_or(usual);
    let symbol = match primary {
        Action::AsMusic | Action::AsVideo => "download",
        _ => primary.symbol(),
    };
    let danger = primary == Action::Delete;
    let bar = row()
        .block_mouse_except_scroll()
        .h(rem(SELECTION_TOOLBAR))
        .p(rem(4.))
        .gap(rem(4.))
        .rounded_full()
        .shadow_lg()
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGHEST))
        .child(
            IconButton::new("end-selection", icon("close"), t("Close"))
                .on_click(ui.act(|app, _, _| app.selection = None)),
        )
        .child(
            text(
                TypeRole::TitleMedium,
                ColorRole::ON_SURFACE,
                phrase("{} selected", selection.picked.len().to_string()),
            )
            .px(rem(ITEM_GAP))
            .whitespace_nowrap(),
        )
        .child(
            IconButton::new(
                "select-all",
                icon(if everything { "deselect" } else { "select_all" }),
                if everything {
                    t("Clear selection")
                } else if partly_loaded {
                    t("Select all loaded")
                } else {
                    t("Select all")
                },
            )
            .on_click(ui.act(move |app, _, _| {
                if everything {
                    app.selection = None;
                } else if let Some(selection) = &mut app.selection {
                    selection.pick_all();
                }
            })),
        )
        .when(inline, |bar| {
            bar.children(actions.iter().enumerate().map(|(index, action)| {
                IconButton::new(("selected", index), icon(action.symbol()), action.label())
                    .on_click(end(*action))
            }))
        })
        .child(
            div().debug_selector(|| "primary-action".into()).child(
                IconButton::new(
                    "primary-action",
                    if danger {
                        icon(symbol).color(color(ColorRole::ERROR))
                    } else {
                        icon(symbol)
                    },
                    primary.label(),
                )
                .disabled(fitting.is_none())
                .on_click(end(primary)),
            ),
        );
    if inline {
        return bar;
    }
    bar.child(menu_button(
        ui,
        "selected-more",
        icon("more_vert"),
        t("Options"),
        more_open,
        actions.iter().map(|action| {
            MaterialMenuItem::new(action.label())
                .leading(menu_icon(icon(action.symbol())))
                .on_click(end(*action))
        }),
    ))
}

/// Darkens a cover, with corners of `corner` dp, for what is shown on it.
pub fn shade(corner: f32) -> Div {
    row()
        .absolute()
        .inset_0()
        .justify_center()
        .rounded(rem(corner))
        .bg(black().opacity(0.5))
}

/// What a selected picture is covered with.
pub fn checked_overlay(corner: f32) -> Div {
    shade(corner).child(
        div()
            .p(rem(ITEM_GAP))
            .rounded_full()
            .bg(color(ColorRole::SECONDARY_CONTAINER))
            .child(glyph(
                filled("check_circle"),
                24.,
                ColorRole::ON_SECONDARY_CONTAINER,
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;

    #[test]
    fn what_is_picked_stays_when_its_list_changes() {
        let videos = sample::videos(5);
        let item = |index| Item::new("video", index, &videos).of(Select::Videos);
        let mut selection = Selection::start(&item(1)).unwrap();
        selection.toggle(&item(3));
        let ids = |selection: &Selection| -> Vec<String> {
            let picked = selection.picked();
            picked.iter().map(|item| item.id().to_owned()).collect()
        };
        let before = ids(&selection);
        selection.follow(sample::videos(8));
        assert_eq!(ids(&selection), before);
        // The next part belongs to it too.
        selection.pick_all();
        assert_eq!(ids(&selection).len(), 8);

        let mut selection = Selection::start(&item(1)).unwrap();
        selection.toggle(&item(3));
        // Another video came, and one that was picked is gone.
        let left = [7, 0, 2, 3].map(|index| Media::Video(sample::a_video(index)));
        selection.follow(Items::new(left.into()));
        assert_eq!(ids(&selection), before[1..]);
        assert!(selection.holds(&item(3)));
        selection.follow(Items::default());
        assert!(selection.is_empty());
    }
}
