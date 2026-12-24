//! The orders and the layouts lists are in, as the user left them.

use std::{cell::RefCell, cmp::Ordering, collections::HashMap, rc::Rc};

use serde::{Deserialize, Serialize};
use some_core::Store;

use crate::{
    app::SomeApp,
    language::texts,
    media::{Items, Media, artists},
    system,
};

/// What they are kept as.
const VIEWS: &str = "views";

/// What a list can be put in order by.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sort {
    Added,
    Title,
    Name,
    Artist,
    Channel,
    Length,
    Size,
    /// When a channel uploaded something last
    Upload,
}

impl Sort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => texts::list_sort_recent(),
            Self::Title => texts::list_sort_title(),
            Self::Name => texts::name(),
            Self::Artist => texts::artist(),
            Self::Channel => texts::channel(),
            Self::Length => texts::list_sort_length(),
            Self::Size => texts::list_sort_size(),
            Self::Upload => texts::list_sort_last_upload(),
        }
    }

    /// Whether the latest, the longest, or the largest comes first, rather than what starts with A.
    fn starts_high(self) -> bool {
        matches!(self, Self::Added | Self::Length | Self::Size | Self::Upload)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Order {
    pub sort: Sort,
    /// Whether it was turned around
    pub reversed: bool,
}

impl Order {
    pub const fn by(sort: Sort) -> Self {
        Self {
            sort,
            reversed: false,
        }
    }

    pub const fn turned(self) -> Self {
        Self {
            reversed: !self.reversed,
            ..self
        }
    }

    /// Whether it runs from high to low.
    pub fn descends(self) -> bool {
        self.sort.starts_high() != self.reversed
    }
}

/// A list the user can put in another order, and in another layout where it has two.
pub struct Listing {
    /// Tells it apart
    pub key: &'static str,
    pub sorts: &'static [Sort],
    /// Its order until another is picked.
    pub order: Order,
    /// Whether it starts as a grid.
    pub grid: bool,
}

impl Listing {
    /// A list that starts with what was added last.
    pub const fn new(key: &'static str, sorts: &'static [Sort]) -> Self {
        Self {
            key,
            sorts,
            order: Order::by(sorts[0]),
            grid: false,
        }
    }
}

/// How one list is shown, as far as the user picked it.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct View {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    order: Option<Order>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grid: Option<bool>,
}

/// A list as it was, and as it is in this order.
struct Sorted {
    from: Items,
    order: Order,
    items: Items,
}

pub struct Views {
    /// By the keys of the lists
    picked: HashMap<String, View>,
    /// What was put in order last for each list, which stays the same while the list does.
    sorted: RefCell<HashMap<&'static str, Sorted>>,
}

impl Views {
    pub fn new(store: &Store) -> Self {
        Self {
            picked: store.read(VIEWS),
            sorted: RefCell::default(),
        }
    }

    fn view(&self, list: &Listing) -> View {
        self.picked.get(list.key).copied().unwrap_or_default()
    }

    pub fn order(&self, list: &Listing) -> Order {
        let picked = self.view(list).order;
        picked
            .filter(|order| list.sorts.contains(&order.sort))
            .unwrap_or(list.order)
    }

    pub fn is_grid(&self, list: &Listing) -> bool {
        self.view(list).grid.unwrap_or(list.grid)
    }

    /// The `items` of `list` in its order. They come in the order they were added in.
    pub fn sorted(&self, list: &Listing, items: &Items) -> Items {
        let order = self.order(list);
        let mut sorted = self.sorted.borrow_mut();
        if let Some(known) = sorted.get(list.key)
            && known.order == order
            && Rc::ptr_eq(&known.from, items)
        {
            return known.items.clone();
        }
        let known = Sorted {
            from: items.clone(),
            order,
            items: Items::new(in_order(items, order)),
        };
        let items = known.items.clone();
        sorted.insert(list.key, known);
        items
    }
}

impl SomeApp {
    pub fn set_order(&mut self, list: &Listing, order: Order) {
        // What was selected is at other places then.
        self.selection = None;
        self.change_view(list, |view| view.order = Some(order));
    }

    pub fn toggle_grid(&mut self, list: &Listing) {
        self.selection = None;
        let grid = !self.views.is_grid(list);
        self.change_view(list, |view| view.grid = Some(grid));
    }

    fn change_view(&mut self, list: &Listing, change: impl FnOnce(&mut View)) {
        change(self.views.picked.entry(list.key.to_owned()).or_default());
        self.services.store.write(VIEWS, &self.views.picked);
    }
}

/// `items`, which come in the order they were added in, put in `order`.
pub fn in_order(items: &[Media], order: Order) -> Vec<Media> {
    let text = |key: fn(&Media) -> Option<String>| {
        sorted_by(items, order, key, |a, b| system::compare(a, b))
    };
    // By the title where the maker is the same, or there is none.
    let maker = |key: fn(&Media) -> Option<String>| {
        sorted_by(
            &in_order(items, Order::by(Sort::Title)),
            order,
            |item| Some((key(item)?, item.title())),
            |(a, title), (b, other)| {
                system::compare(a, b).then_with(|| system::compare(title, other))
            },
        )
    };
    let number = |key: fn(&Media) -> Option<u64>| sorted_by(items, order, key, u64::cmp);
    match order.sort {
        Sort::Added | Sort::Upload if order.descends() => items.iter().rev().cloned().collect(),
        Sort::Added | Sort::Upload => items.to_vec(),
        Sort::Title | Sort::Name => text(|item| match item {
            Media::Own(list) if !list.named => None,
            item => Some(item.title().to_string()),
        }),
        Sort::Artist => maker(|item| {
            let song = item.song()?;
            (!song.artists.is_empty()).then(|| artists(song).to_string())
        }),
        Sort::Channel => maker(|item| Some(item.channel()?.name.to_string())),
        Sort::Length => number(|item| match item {
            Media::Song(song) => song.seconds,
            Media::Video(video) => video.seconds,
            _ => None,
        }),
        Sort::Size => number(|item| Some(item.file()?.size)),
    }
}

/// The items with a `key` in the order of them, then the others.
fn sorted_by<K>(
    items: &[Media],
    order: Order,
    key: impl Fn(&Media) -> Option<K>,
    compare: impl Fn(&K, &K) -> Ordering,
) -> Vec<Media> {
    let mut items: Vec<_> = items.iter().map(|item| (key(item), item)).collect();
    items.sort_by(|(one, _), (other, _)| match (one, other) {
        (Some(one), Some(other)) if order.descends() => compare(other, one),
        (Some(one), Some(other)) => compare(one, other),
        (one, other) => one.is_none().cmp(&other.is_none()),
    });
    items.into_iter().map(|(_, item)| item.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use some_core::music::{Link, Song};

    fn song(title: &str, artist: Option<&str>, seconds: Option<u64>) -> Media {
        let artists = artist.iter().map(|name| Link {
            id: None,
            name: (*name).into(),
        });
        Media::Song(Song {
            title: title.into(),
            artists: artists.collect(),
            seconds,
            ..crate::sample::a_song(1)
        })
    }

    #[test]
    fn what_is_not_known_stays_last() {
        let songs = [
            song("one", Some("Beta"), None),
            song("two", None, Some(20)),
            song("Three", Some("alpha"), Some(30)),
        ];
        let titles = |order| {
            let items = in_order(&songs, order);
            let titles = items.iter().map(|item| item.title().to_string());
            titles.collect::<Vec<_>>().join(" ")
        };
        let both = |sort| {
            let order = Order::by(sort);
            (titles(order), titles(order.turned()))
        };
        let pair = |one: &str, other: &str| (one.to_owned(), other.to_owned());
        assert_eq!(both(Sort::Added), pair("Three two one", "one two Three"));
        assert_eq!(both(Sort::Title), pair("one Three two", "two Three one"));
        assert_eq!(both(Sort::Artist), pair("Three one two", "one Three two"));
        assert_eq!(both(Sort::Length), pair("Three two one", "two Three one"));
    }

    #[test]
    fn what_is_by_the_same_artist_is_in_the_order_of_the_titles() {
        let songs = [
            song("d", Some("One"), None),
            song("b", None, None),
            song("c", Some("One"), None),
            song("a", None, None),
            song("e", Some("Another"), None),
        ];
        let titles = |order| -> Vec<String> {
            let items = in_order(&songs, order);
            items.iter().map(|item| item.title().to_string()).collect()
        };
        let order = Order::by(Sort::Artist);
        assert_eq!(titles(order), ["e", "c", "d", "a", "b"]);
        assert_eq!(titles(order.turned()), ["d", "c", "e", "a", "b"]);
    }

    #[test]
    fn a_list_is_only_put_in_order_once() {
        const LIST: Listing = Listing::new("list", &[Sort::Title, Sort::Added]);
        let views = Views::new(&Store::default());
        let songs = Items::new(vec![song("b", None, None), song("a", None, None)]);
        let sorted = views.sorted(&LIST, &songs);
        assert_eq!(sorted[0].title(), "a");
        assert!(Rc::ptr_eq(&sorted, &views.sorted(&LIST, &songs)));
        let others = Items::new(songs[..1].to_vec());
        assert_eq!(views.sorted(&LIST, &others).len(), 1);
    }
}
