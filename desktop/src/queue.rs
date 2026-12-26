//! The songs that play one after the other.

use std::{collections::HashSet, rc::Rc};

use some_core::music::{Collection, Song};

use crate::media::Media;

/// A song in the queue.
#[derive(Clone, Debug)]
pub struct Queued {
    pub media: Media,
    /// The album or the playlist it was played from
    pub from: Option<Rc<Collection>>,
}

impl Queued {
    pub fn new(song: Song, from: Option<Rc<Collection>>) -> Self {
        Self {
            media: Media::Song(song),
            from,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Default)]
pub struct Queue {
    /// In the order of the list they are from
    songs: Vec<Queued>,
    /// The order they play in, by their places in `songs`
    order: Vec<usize>,
    /// Which of `order` plays
    at: usize,
    shuffled: bool,
    pub repeat: Repeat,
}

impl Queue {
    /// Puts `songs` in place of what is there, to play from the one at `index`. While it is
    /// shuffled, all others play after that one.
    pub fn replace(&mut self, songs: Vec<Queued>, index: usize) {
        self.order = (0..songs.len()).collect();
        self.at = index.min(songs.len().saturating_sub(1));
        self.songs = songs;
        if self.shuffled {
            self.shuffle();
        }
    }

    /// Puts what `newer` has for a song in its place.
    pub fn correct(&mut self, newer: impl Fn(&Media) -> Option<Media>) {
        for song in &mut self.songs {
            if let Some(media) = newer(&song.media) {
                song.media = media;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The place of the current song in the order they play in.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The song at `place` in the order they play in.
    pub fn get(&self, place: usize) -> Option<&Queued> {
        self.songs.get(*self.order.get(place)?)
    }

    pub fn current(&self) -> Option<&Queued> {
        self.get(self.at)
    }

    pub fn song(&self) -> Option<&Song> {
        self.current()?.media.song()
    }

    pub fn is_shuffled(&self) -> bool {
        self.shuffled
    }

    /// How many songs follow the current one.
    pub fn left(&self) -> usize {
        self.len().saturating_sub(self.at + 1)
    }

    pub fn go_to(&mut self, place: usize) {
        self.at = place.min(self.len().saturating_sub(1));
    }

    /// The place of the song a button leads to, if there is one that way.
    pub fn beside(&self, forward: bool) -> Option<usize> {
        let round = self.repeat == Repeat::All && !self.is_empty();
        match (forward, self.at) {
            (true, at) if at + 1 < self.len() => Some(at + 1),
            (true, _) => round.then_some(0),
            (false, 0) => round.then(|| self.len() - 1),
            (false, at) => Some(at - 1),
        }
    }

    /// The place of the song that plays by itself once the current one ends.
    pub fn after(&self) -> Option<usize> {
        if self.repeat == Repeat::One {
            return Some(self.at);
        }
        self.beside(true)
    }

    /// Adds `songs` to play right after the current one.
    pub fn play_next(&mut self, songs: Vec<Queued>) {
        let Some(current) = self.order.get(self.at).copied() else {
            return self.replace(songs, 0);
        };
        let count = songs.len();
        for place in &mut self.order {
            if *place > current {
                *place += count;
            }
        }
        self.songs.splice(current + 1..current + 1, songs);
        self.order
            .splice(self.at + 1..self.at + 1, current + 1..=current + count);
    }

    /// Adds `songs` to the end, or anywhere after the current one while it is shuffled.
    pub fn append(&mut self, songs: Vec<Queued>) {
        for song in songs {
            let place = if self.shuffled && !self.is_empty() {
                fastrand::usize(self.at + 1..=self.len())
            } else {
                self.len()
            };
            self.order.insert(place, self.songs.len());
            self.songs.push(song);
        }
    }

    /// Those of `songs` that aren't in it yet: lists and radios can bring some twice.
    pub fn without_known(&self, songs: Vec<Queued>) -> Vec<Queued> {
        let queued = self.songs.iter().map(|queued| queued.media.id().to_owned());
        let mut known: HashSet<String> = queued.collect();
        let new = |song: &Queued| known.insert(song.media.id().to_owned());
        songs.into_iter().filter(new).collect()
    }

    /// Plays the others in a random order after the current song, or all in their own order again.
    pub fn set_shuffled(&mut self, shuffled: bool) {
        self.shuffled = shuffled;
        if shuffled {
            self.shuffle();
        } else {
            self.at = self.order.get(self.at).copied().unwrap_or_default();
            self.order.sort();
        }
    }

    fn shuffle(&mut self) {
        if self.is_empty() {
            return;
        }
        let current = self.order.remove(self.at);
        fastrand::shuffle(&mut self.order);
        self.order.insert(0, current);
        self.at = 0;
    }

    /// Goes on to the next way of repeating.
    pub fn turn_repeat(&mut self) {
        self.repeat = match self.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs(ids: &str) -> Vec<Queued> {
        let song = |id: char| Song {
            id: id.into(),
            title: String::new(),
            artists: Vec::new(),
            album: None,
            cover: None,
            seconds: None,
            file: None,
        };
        ids.chars().map(|id| Queued::new(song(id), None)).collect()
    }

    fn queue(ids: &str, at: usize) -> Queue {
        let mut queue = Queue::default();
        queue.replace(songs(ids), at);
        queue
    }

    fn order(queue: &Queue) -> String {
        let id = |place| queue.get(place).unwrap().media.id();
        (0..queue.len()).map(id).collect()
    }

    fn current(queue: &Queue) -> &str {
        queue.current().unwrap().media.id()
    }

    #[test]
    fn songs_come_after_the_current_one_or_at_the_end() {
        let mut queue = queue("abc", 1);
        queue.play_next(songs("xy"));
        queue.append(songs("z"));
        assert_eq!(order(&queue), "abxycz");
        assert_eq!((current(&queue), queue.left()), ("b", 4));

        let mut empty = Queue::default();
        empty.play_next(songs("ab"));
        assert_eq!((order(&empty).as_str(), current(&empty)), ("ab", "a"));
        let mut empty = Queue::default();
        empty.append(songs("ab"));
        assert_eq!((order(&empty).as_str(), current(&empty)), ("ab", "a"));
    }

    #[test]
    fn shuffling_starts_at_the_current_song_and_can_be_undone() {
        let mut queue = queue("abcdefgh", 3);
        queue.set_shuffled(true);
        assert_eq!((current(&queue), queue.at()), ("d", 0));
        let mut all: Vec<char> = order(&queue).chars().collect();
        all.sort();
        assert_eq!(String::from_iter(all), "abcdefgh");

        // What is added is never lost before the current song.
        queue.go_to(4);
        let playing = current(&queue).to_owned();
        queue.append(songs("123"));
        assert_eq!(current(&queue), playing);
        assert!((0..=4).all(|place| !"123".contains(queue.get(place).unwrap().media.id())));
        queue.play_next(songs("x"));
        assert_eq!(queue.get(5).unwrap().media.id(), "x");

        queue.set_shuffled(false);
        assert_eq!(current(&queue), playing);
        let sorted = order(&queue).replace('x', "");
        assert_eq!(sorted, "abcdefgh123");
    }

    #[test]
    fn a_new_list_stays_shuffled() {
        let mut queue = queue("ab", 0);
        queue.set_shuffled(true);
        queue.replace(songs("abcdefgh"), 5);
        assert_eq!((current(&queue), queue.left()), ("f", 7));
    }

    #[test]
    fn it_ends_goes_round_or_stays() {
        let mut queue = queue("abc", 2);
        assert_eq!((queue.beside(true), queue.after()), (None, None));
        assert_eq!(queue.beside(false), Some(1));
        queue.turn_repeat();
        assert_eq!((queue.beside(true), queue.after()), (Some(0), Some(0)));
        queue.go_to(0);
        assert_eq!(queue.beside(false), Some(2));
        queue.turn_repeat();
        assert_eq!((queue.repeat, queue.after()), (Repeat::One, Some(0)));
        // The buttons still lead on.
        assert_eq!(queue.beside(true), Some(1));
        assert_eq!(queue.beside(false), None);
        assert_eq!(Queue::default().after(), None);
    }

    #[test]
    fn what_is_queued_already_is_told_apart() {
        let queue = queue("abc", 0);
        let left = queue.without_known(songs("bxxc"));
        let left: Vec<&str> = left.iter().map(|song| song.media.id()).collect();
        assert_eq!(left, ["x"]);
    }
}
