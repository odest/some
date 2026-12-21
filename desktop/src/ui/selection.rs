use std::collections::BTreeSet;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::app::Dialog;

/// What an item in a list is, which decides its menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Song,
    LocalSong,
    Video,
    LocalVideo,
    /// An album or a playlist of songs.
    Music,
    /// A playlist of videos.
    Videos,
}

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
    Saved,
    Subscriptions,
}

/// Item `index` of `list`.
#[derive(Clone, Copy)]
pub struct Item {
    pub list: &'static str,
    pub index: usize,
    pub kind: Kind,
    /// How its list is selected from and how many items that holds, where it can be.
    pub select: Option<(Select, usize)>,
}

impl Item {
    pub fn new(list: &'static str, index: usize, kind: Kind) -> Self {
        Self {
            list,
            index,
            kind,
            select: None,
        }
    }

    pub fn of(self, select: Select, count: usize) -> Self {
        Self {
            select: Some((select, count)),
            ..self
        }
    }

    pub fn id(self) -> ElementId {
        (self.list, self.index).into()
    }
}

/// The items picked from one list.
#[derive(Clone)]
pub struct Selection {
    list: &'static str,
    select: Select,
    count: usize,
    picked: BTreeSet<usize>,
    /// Where a range picked with Shift starts.
    last: usize,
}

impl Selection {
    /// Starts with `item`, if its list can be selected from.
    pub fn start(item: Item) -> Option<Self> {
        let (select, count) = item.select?;
        Some(Self {
            list: item.list,
            select,
            count,
            picked: BTreeSet::from([item.index]),
            last: item.index,
        })
    }

    pub fn is_from(&self, item: Item) -> bool {
        self.list == item.list
    }

    pub fn holds(&self, item: Item) -> bool {
        self.is_from(item) && self.picked.contains(&item.index)
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    /// Picks everything from the item pressed last to `item`.
    pub fn pick_to(&mut self, item: Item) {
        let ends = (self.last.min(item.index), self.last.max(item.index));
        self.picked.extend(ends.0..=ends.1);
    }

    pub fn toggle(&mut self, item: Item) {
        self.last = item.index;
        if !self.picked.remove(&item.index) {
            self.picked.insert(item.index);
        }
    }

    pub fn pick_all(&mut self) {
        self.picked = (0..self.count).collect();
    }
}

impl Select {
    /// The icons and labels of what can be done with the selected items.
    fn actions(self) -> Vec<(&'static str, &'static str)> {
        const LIKE: (&str, &str) = ("favorite", "Like");
        const NEXT: (&str, &str) = ("playlist_play", "Play next");
        const QUEUE: (&str, &str) = ("queue_music", "Add to queue");
        const ADD: (&str, &str) = ("library_add", ADD_TO_PLAYLIST);
        const LATER: (&str, &str) = ("schedule", "Save to Watch later");
        const AS_MUSIC: (&str, &str) = ("music_note", "Download as music");
        const AS_VIDEO: (&str, &str) = ("smart_display", "Download as video");
        const SHARE: (&str, &str) = ("share", "Share");
        match self {
            Self::Songs => vec![LIKE, NEXT, QUEUE, ADD, AS_VIDEO, SHARE],
            Self::Videos => vec![LIKE, LATER, ADD, AS_MUSIC, SHARE],
            Self::DeviceSongs => vec![LIKE, NEXT, QUEUE, ADD, SHARE],
            Self::DeviceVideos => vec![LIKE, ADD, SHARE],
            Self::LikedSongs => vec![NEXT, QUEUE, ADD, AS_MUSIC, SHARE],
            Self::PlaylistSongs => vec![LIKE, NEXT, QUEUE, ADD, AS_MUSIC, SHARE],
            Self::LikedVideos => vec![LATER, ADD, AS_VIDEO, SHARE],
            Self::WatchLater => vec![LIKE, ADD, AS_VIDEO, SHARE],
            Self::PlaylistVideos => vec![LIKE, LATER, ADD, AS_VIDEO, SHARE],
            Self::Saved => vec![SHARE],
            Self::Subscriptions => vec![],
        }
    }

    /// The action that stays in view on a narrow window too.
    fn primary(self) -> (&'static str, &'static str) {
        match self {
            Self::Songs => ("download", "Download as music"),
            Self::Videos => ("download", "Download as video"),
            Self::DeviceSongs | Self::DeviceVideos => ("delete", "Delete"),
            Self::LikedSongs | Self::LikedVideos => ("do_not_disturb_on", "Remove like"),
            Self::WatchLater => ("do_not_disturb_on", "Remove from Watch later"),
            Self::PlaylistSongs | Self::PlaylistVideos => {
                ("do_not_disturb_on", "Remove from this playlist")
            }
            Self::Saved => ("do_not_disturb_on", "Remove from saved"),
            Self::Subscriptions => ("person_remove", "Unsubscribe"),
        }
    }
}

const ADD_TO_PLAYLIST: &str = "Add to playlist";

/// The bar that takes the place of a page's top control while items are selected.
pub fn selection_toolbar(ui: &Ui, selection: &Selection, more_open: bool) -> Div {
    let wide = ui.width >= MEDIUM;
    let everything = selection.picked.len() == selection.count;
    let end = |label: &'static str| {
        ui.act(move |app, _, cx| {
            app.selection = None;
            app.open_menu = None;
            match label {
                ADD_TO_PLAYLIST => app.ask(Dialog::AddToPlaylist),
                "Unsubscribe" => app.ask(Dialog::Unsubscribe),
                "Delete" => app.ask(Dialog::DeleteFiles),
                _ => app.say(label, cx),
            }
        })
    };
    let actions = selection.select.actions();
    let inline = wide || actions.len() <= 1;
    let (symbol, label) = selection.select.primary();
    let danger = symbol == "delete";
    let bar = row()
        .block_mouse_except_scroll()
        .h(rem(56.))
        .p(rem(4.))
        .gap(rem(4.))
        .rounded_full()
        .shadow_lg()
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(
            IconButton::new("end-selection", icon("close"), "Close")
                .on_click(ui.act(|app, _, _| app.selection = None)),
        )
        .child(
            text(
                TypeRole::TitleMedium,
                ColorRole::ON_SURFACE,
                format!("{} selected", selection.picked.len()),
            )
            .px(rem(ITEM_GAP))
            .whitespace_nowrap(),
        )
        .child(
            IconButton::new(
                "select-all",
                icon(if everything { "deselect" } else { "select_all" }),
                if everything {
                    "Clear selection"
                } else {
                    "Select all"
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
            bar.children(actions.iter().enumerate().map(|(index, (symbol, label))| {
                IconButton::new(("selected", index), icon(symbol), *label).on_click(end(label))
            }))
        })
        .child(
            IconButton::new(
                "primary-action",
                if danger {
                    icon(symbol).color(color(ColorRole::ERROR))
                } else {
                    icon(symbol)
                },
                label,
            )
            .on_click(end(label)),
        );
    if inline {
        return bar;
    }
    bar.child(menu_button(
        ui,
        "selected-more",
        icon("more_vert"),
        "Options",
        more_open,
        actions.iter().map(|(symbol, label)| {
            MaterialMenuItem::new(*label)
                .leading(menu_icon(icon(symbol)))
                .on_click(end(label))
        }),
    ))
}

/// What a selected picture is covered with.
pub fn checked_overlay(corner: f32) -> Div {
    row()
        .absolute()
        .inset_0()
        .justify_center()
        .rounded(rem(corner))
        .bg(black().opacity(0.5))
        .child(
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
