//! The lists the pages show, which come a part at a time. A page asks for its list by drawing it.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{prelude::*, *};
use some_core::Result;

use crate::{
    app::SomeApp,
    media::{Items, Media},
    source::{About, Part, Query, Shelf},
};

/// How many lists are kept to show them at once when their page comes back.
const KEPT: usize = 40;
/// How long a list is shown again as it was, before a page that comes back asks for a new one.
const FRESH: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Loading,
    Failed,
    Ready,
}

/// A list as far as it is there.
#[derive(Clone)]
pub struct Feed {
    /// What the list is of, for a page that says something about it.
    pub about: Option<Rc<About>>,
    pub items: Items,
    pub shelves: Rc<Vec<Shelf>>,
    /// How it is with the part asked for last.
    pub state: State,
    /// Whether more follows what is there.
    pub more: bool,
}

struct Entry {
    about: Option<Rc<About>>,
    items: Items,
    shelves: Rc<Vec<Shelf>>,
    state: State,
    next: Option<String>,
    asked: Instant,
    /// The frame it was drawn in last.
    drawn: u64,
    /// Gone with the entry, which cancels what it waits for.
    task: Option<Task<()>>,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            about: None,
            items: Items::default(),
            shelves: Rc::default(),
            state: State::Loading,
            next: None,
            asked: Instant::now(),
            drawn: 0,
            task: None,
        }
    }
}

#[derive(Default)]
pub struct Feeds {
    entries: RefCell<HashMap<Query, Entry>>,
    /// Counts the frames.
    frame: u64,
}

impl Feeds {
    /// The list for `query`, which is asked for after this frame unless it is there.
    pub fn get(&self, query: &Query) -> Feed {
        let mut entries = self.entries.borrow_mut();
        if let Some(entry) = entries.get(query) {
            let back = entry.drawn + 1 < self.frame;
            let old = entry.state == State::Failed || entry.asked.elapsed() > FRESH;
            if back && old && entry.task.is_none() {
                entries.remove(query);
            }
        }
        let entry = entries.entry(query.clone()).or_default();
        entry.drawn = self.frame;
        Feed {
            about: entry.about.clone(),
            items: entry.items.clone(),
            shelves: entry.shelves.clone(),
            state: entry.state,
            more: entry.next.is_some(),
        }
    }

    /// The list for `query` as far as it is there, to go on from there without asking again.
    pub fn known(&self, query: &Query) -> Option<Part> {
        let entries = self.entries.borrow();
        let entry = entries.get(query).filter(|entry| !entry.items.is_empty())?;
        Some(Part {
            items: entry.items.to_vec(),
            next: entry.next.clone(),
            ..Part::default()
        })
    }

    /// Puts `answer` at the end of the list for `query`.
    fn receive(&mut self, query: &Query, answer: Result<Part>) {
        let Some(entry) = self.entries.get_mut().get_mut(query) else {
            return;
        };
        entry.task = None;
        let part = match answer {
            Ok(part) => part,
            Err(error) => {
                log::warn!("couldn't get {query:?}: {error}");
                entry.state = State::Failed;
                return;
            }
        };
        if let Some(about) = part.about {
            entry.about = Some(Rc::new(about));
        }
        let about = entry.about.clone();
        // Parts can overlap.
        let mut known: HashSet<String> = entry
            .items
            .iter()
            .map(|item| item.id().to_owned())
            .collect();
        let new = part
            .items
            .into_iter()
            .filter(|item: &Media| known.insert(item.id().to_owned()))
            .map(|mut item| {
                if let Some(about) = &about {
                    about.complete(&mut item);
                }
                item
            });
        let shelf = |shelf: Shelf<_>| Shelf {
            title: shelf.title,
            items: Items::new(shelf.items),
        };
        Rc::make_mut(&mut entry.shelves).extend(part.shelves.into_iter().map(shelf));
        let count = entry.items.len();
        Items::make_mut(&mut entry.items).extend(new);
        // A part with nothing new would be asked for again and again.
        entry.next = part.next.filter(|_| entry.items.len() > count);
        entry.state = State::Ready;
    }
}

/// Runs `work`, which waits for the network or the disk, away from the window's thread.
pub async fn away<T: Send + 'static>(
    cx: &AsyncApp,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    if cfg!(test) {
        // Where a test waits for it.
        return cx.background_spawn(async move { work() }).await;
    }
    blocking::unblock(work).await
}

impl SomeApp {
    /// Asks for the lists that were drawn and aren't there yet. Called once in every frame.
    pub fn load_feeds(&mut self, cx: &mut Context<Self>) {
        self.feeds.frame += 1;
        let entries = self.feeds.entries.get_mut();
        if entries.len() > KEPT {
            let mut drawn: Vec<u64> = entries.values().map(|entry| entry.drawn).collect();
            drawn.sort();
            let limit = drawn[drawn.len() - KEPT];
            entries.retain(|_, entry| entry.drawn >= limit);
        }
        let new: Vec<Query> = entries
            .iter()
            .filter(|(_, entry)| entry.state == State::Loading && entry.task.is_none())
            .map(|(query, _)| query.clone())
            .collect();
        for query in new {
            self.load(query, cx);
        }
    }

    /// Asks for the part of the list for `query` that follows what is there.
    fn load(&mut self, query: Query, cx: &mut Context<Self>) {
        let Some(entry) = self.feeds.entries.get_mut().get_mut(&query) else {
            return;
        };
        entry.state = State::Loading;
        entry.asked = Instant::now();
        let after = entry.next.clone();
        let source = self.services.source.clone();
        entry.task = Some(cx.spawn(async move |app, cx| {
            let asked = query.clone();
            let answer = away(cx, move || source.part(&asked, after.as_deref())).await;
            let _ = app.update(cx, |app, cx| {
                app.feeds.receive(&query, answer);
                cx.notify();
            });
        }));
    }

    /// Asks for more of a list as its end comes into view.
    pub fn load_more(&mut self, query: &Query, cx: &mut Context<Self>) {
        let entry = self.feeds.entries.get_mut().get(query);
        if entry.is_some_and(|entry| entry.state == State::Ready && entry.next.is_some()) {
            self.load(query.clone(), cx);
            cx.notify();
        }
    }

    /// Asks again for what didn't come.
    pub fn retry(&mut self, query: &Query, cx: &mut Context<Self>) {
        let entry = self.feeds.entries.get_mut().get(query);
        if entry.is_some_and(|entry| entry.state == State::Failed) {
            self.load(query.clone(), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;
    use some_core::{Error, youtube::Search};

    fn part(videos: std::ops::Range<usize>, next: Option<&str>) -> Result<Part> {
        Ok(Part {
            items: videos
                .map(|index| Media::Video(sample::a_video(index)))
                .collect(),
            next: next.map(str::to_owned),
            ..Part::default()
        })
    }

    #[test]
    fn parts_follow_each_other_without_repeating() {
        let query = Query::Videos("words".into(), Search::All);
        let mut feeds = Feeds::default();
        let feed = feeds.get(&query);
        assert_eq!((feed.items.len(), feed.state), (0, State::Loading));
        feeds.receive(&query, part(0..3, Some("a")));
        feeds.receive(&query, part(2..5, Some("b")));
        let feed = feeds.get(&query);
        assert_eq!(
            (feed.items.len(), feed.state, feed.more),
            (5, State::Ready, true)
        );

        // What is there stays when the next part doesn't come.
        feeds.receive(&query, Err(Error::Status(500)));
        let feed = feeds.get(&query);
        assert_eq!(
            (feed.items.len(), feed.state, feed.more),
            (5, State::Failed, true)
        );

        // A part that brings nothing new is the last.
        feeds.receive(&query, part(1..4, Some("c")));
        assert!(!feeds.get(&query).more);
    }

    #[test]
    fn a_page_that_comes_back_tries_again() {
        let query = Query::Videos("words".into(), Search::All);
        let mut feeds = Feeds::default();
        feeds.get(&query);
        feeds.receive(&query, Err(Error::Status(500)));
        feeds.frame += 1;
        assert_eq!(
            feeds.get(&query).state,
            State::Failed,
            "not while it is shown"
        );
        feeds.frame += 5;
        assert_eq!(feeds.get(&query).state, State::Loading);
    }
}
