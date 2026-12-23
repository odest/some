//! Plays and queues whole lists, which come a part at a time.

use std::rc::Rc;

use gpui_kit::*;
use some_core::{
    Error, Result,
    music::{Collection, Watch},
};

use crate::{
    app::SomeApp,
    deck::queued,
    feeds::away,
    language::t,
    media::{Items, Media},
    source::{Part, Query, Source},
};

/// The most songs of an album or a playlist that are queued.
const MOST_SONGS: usize = 200;
/// The most videos of a playlist that play after each other.
const MOST_VIDEOS: usize = 1000;

fn most(query: &Query) -> usize {
    match query {
        Query::Playlist(_) => MOST_VIDEOS,
        _ => MOST_SONGS,
    }
}

/// `part` of the list for `query` with all that follows it, up to the most of its kind.
fn whole(source: &dyn Source, query: &Query, mut part: Part) -> Result<Vec<Media>> {
    let most = most(query);
    let mut items = std::mem::take(&mut part.items);
    while items.len() < most
        && let Some(next) = &part.next
    {
        part = source.part(query, Some(next))?;
        if part.items.is_empty() {
            break;
        }
        items.append(&mut part.items);
    }
    items.truncate(most);
    Ok(items)
}

impl SomeApp {
    /// Plays what is in the album or the playlist `list`: its first part as soon as it is there,
    /// while the rest follows. In a random order it has to be there whole first.
    pub fn play_list(&mut self, list: &Media, shuffle: bool, cx: &mut Context<Self>) {
        let Some(query) = list.query() else {
            let Media::Own(own) = list else { return };
            return self.play_all(&self.kept_items(own.kept), shuffle, cx);
        };
        // Its page may have it already.
        let known = self.feeds.known(&query);
        let source = self.services.source.clone();
        let list = list.clone();
        self.gathering = Some(cx.spawn(async move |app, cx| {
            let asked = query.clone();
            let answer = away(cx, move || {
                let mut part = match known {
                    Some(part) => part,
                    None => source.part(&asked, None)?,
                };
                if shuffle {
                    let mut items = whole(&*source, &asked, part)?;
                    fastrand::shuffle(&mut items);
                    part = Part {
                        items,
                        ..Part::default()
                    };
                }
                Ok(part)
            });
            let answer = answer.await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(part) if !part.items.is_empty() => {
                        app.start_list(&list, part.items, cx);
                        if let Some(next) = part.next {
                            app.join_rest(list, query, next, cx);
                        }
                    }
                    answer => app.failed_to_gather(answer.err(), cx),
                }
                cx.notify();
            });
        }));
    }

    /// Plays the songs among `items` from the one at `index` on, and after them what the page of
    /// `from` hasn't loaded yet.
    pub fn play_from(
        &mut self,
        items: &Items,
        index: usize,
        from: Option<Collection>,
        cx: &mut Context<Self>,
    ) {
        self.play_songs(items, index, from.clone(), cx);
        if let Some(from) = from {
            let query = Query::Songs(from.clone());
            let next = self.feeds.known(&query).and_then(|part| part.next);
            if let Some(next) = next {
                self.join_rest(Media::Music(from), query, next, cx);
            }
        }
    }

    /// Plays what a button of YouTube Music starts, as far as it comes at once.
    pub fn play_watch(&mut self, watch: Watch, cx: &mut Context<Self>) {
        let source = self.services.source.clone();
        self.gathering = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || source.queue(&watch, None)).await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(page) if !page.items.is_empty() => {
                        let songs: Vec<_> = page.items.into_iter().map(Media::Song).collect();
                        app.play_songs(&songs, 0, None, cx);
                    }
                    answer => app.failed_to_gather(answer.err(), cx),
                }
                cx.notify();
            });
        }));
    }

    /// Plays `items`, the start of `list`.
    fn start_list(&mut self, list: &Media, items: Vec<Media>, cx: &mut Context<Self>) {
        if let Media::Music(from) = list {
            self.play_songs(&items, 0, Some(from.clone()), cx);
        } else {
            self.play_all(&Items::new(items), false, cx);
        }
    }

    /// Adds what follows `next` in `list` to what plays, a part at a time.
    fn join_rest(&mut self, list: Media, query: Query, next: String, cx: &mut Context<Self>) {
        let source = self.services.source.clone();
        let from = match list {
            Media::Music(list) => Some(Rc::new(list)),
            _ => None,
        };
        let songs = from.is_some();
        let task = cx.spawn(async move |app, cx| {
            let mut next = Some(next);
            while let Some(after) = next {
                let (source, asked) = (source.clone(), query.clone());
                let part = match away(cx, move || source.part(&asked, Some(&after))).await {
                    Ok(part) => part,
                    // What is there still plays.
                    Err(error) => {
                        return log::warn!("couldn't get the rest of the list: {error}");
                    }
                };
                next = part.next;
                let more = app.update(cx, |app, cx| {
                    let room = most(&query);
                    let more = if songs {
                        app.deck.join(part.items, &from, room)
                    } else {
                        app.film.join(part.items, room)
                    };
                    cx.notify();
                    more
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        });
        if songs {
            self.deck.joining = Some(task);
        } else {
            self.joining = Some(task);
        }
    }

    fn failed_to_gather(&mut self, error: Option<Error>, cx: &mut Context<Self>) {
        if let Some(error) = error {
            log::warn!("couldn't get the list: {error}");
        }
        self.say(
            t("Couldn't load it. Check your connection and try again."),
            cx,
        );
    }

    /// Puts `items`, which are songs or lists of them, after the current song or at the end.
    pub fn enqueue(&mut self, items: Items, next: bool, cx: &mut Context<Self>) {
        let done = if next {
            t("Playing next")
        } else {
            t("Added to queue")
        };
        let source = self.services.source.clone();
        // Songs by themselves, and lists with what their pages have of them already.
        let mut lists = Vec::new();
        for media in items.iter() {
            match media {
                Media::Song(_) => lists.push((None, None, vec![media.clone()])),
                Media::Own(own) => {
                    lists.push((None, None, self.kept_items(own.kept).to_vec()));
                }
                Media::Music(list) => {
                    let query = Query::Songs(list.clone());
                    let known = self.feeds.known(&query);
                    lists.push((Some(list.clone()), Some((query, known)), Vec::new()));
                }
                _ => {}
            }
        }
        if lists.iter().all(|(_, query, _)| query.is_none()) {
            let songs = lists.into_iter().flat_map(|(.., songs)| songs);
            self.enqueue_songs(queued(songs, &None), next, cx);
            return self.say(done, cx);
        }
        self.gathering = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || {
                for (_, query, songs) in &mut lists {
                    if let Some((query, known)) = query.take() {
                        let start = match known {
                            Some(part) => part,
                            None => source.part(&query, None)?,
                        };
                        *songs = whole(&*source, &query, start)?;
                    }
                }
                Ok(lists)
            });
            let answer = answer.await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(lists) => {
                        let songs = lists
                            .into_iter()
                            .flat_map(|(from, _, songs)| queued(songs, &from.map(Rc::new)))
                            .collect();
                        app.enqueue_songs(songs, next, cx);
                        app.say(done, cx);
                    }
                    Err(error) => app.failed_to_gather(Some(error), cx),
                }
                cx.notify();
            });
        }));
    }
}
