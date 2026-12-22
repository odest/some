//! The music: loading the queue's song, playing it, and what comes after it.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::{prelude::*, *};
use some_core::{
    Error, Page, Result,
    music::{Collection, Song, Watch},
};

use crate::{
    app::{Player as Open, SomeApp},
    feeds::away,
    film::{Phase, rest_before},
    media::{Items, Media},
    player::{self, Player, State, Status},
    queue::{Queue, Queued},
    source::Source,
};

/// How long the address of a song's sound is used. YouTube takes it for six hours.
const ADDRESS_LASTS: Duration = Duration::from_secs(5 * 3600);
/// How many of those are kept.
const MOST_ADDRESSES: usize = 16;
/// The most songs of an album or a playlist that are queued.
const MOST_SONGS: usize = 200;
/// How few songs are left when more of the radio is asked for.
const RADIO_LEFT: usize = 3;
/// How far into a song the button to the one before goes back to its start instead.
const STARTS_OVER: f64 = 3.;

/// What follows the queue's songs, once they come to an end.
struct Radio {
    watch: Watch,
    /// What to ask for the next part with, or `None` before the first.
    next: Option<String>,
}

pub struct Deck {
    pub queue: Queue,
    pub phase: Phase,
    pub status: Status,
    /// Where the seek bar is being dragged to, in percent
    scrub: Option<f32>,
    /// Where the song starts, or `None` for its beginning
    start: Option<f64>,
    tries: u32,
    /// Where the last try went on from
    tried_at: f64,
    radio: Option<Radio>,
    /// Asks for songs that join the queue
    joining: Option<Task<()>>,
    /// Asks for songs that are to be played or queued
    gathering: Option<Task<()>>,
    /// Where the songs' sound is, by their IDs, and when that was asked. The last one is first.
    addresses: Vec<(String, Instant, String)>,
    player: Option<Player>,
    changes: Option<Task<()>>,
    loading: Option<Task<()>>,
    /// Asks for the address of the next song
    ahead: Option<Task<()>>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            queue: Queue::default(),
            phase: Phase::Loading,
            status: Status::default(),
            scrub: None,
            start: None,
            tries: 0,
            tried_at: 0.,
            radio: None,
            joining: None,
            gathering: None,
            addresses: Vec::new(),
            player: None,
            changes: None,
            loading: None,
            ahead: None,
        }
    }
}

impl Deck {
    /// How long the song is, in seconds.
    pub fn length(&self) -> f64 {
        let known = self.queue.song().and_then(|song| song.seconds);
        self.status
            .length
            .or(known.map(|seconds| seconds as f64))
            .unwrap_or(0.)
    }

    /// Where it is, or where the seek bar is dragged to, in percent.
    pub fn at(&self) -> f32 {
        let length = self.length();
        let at = if length > 0. {
            (100. * self.status.position / length).clamp(0., 100.) as f32
        } else {
            0.
        };
        self.scrub.unwrap_or(at)
    }

    /// The same in seconds.
    pub fn time(&self) -> f64 {
        match self.scrub {
            Some(percent) => self.length() * f64::from(percent) / 100.,
            None => self.status.position,
        }
    }

    /// The playing song, to do something with it.
    pub fn items(&self) -> Items {
        let current = self.queue.current().map(|queued| queued.media.clone());
        Items::new(current.into_iter().collect())
    }

    /// Where the sound of `song` is, unless that has to be asked.
    fn address(&self, song: &Song) -> Option<String> {
        if let Some(file) = &song.file {
            return Some(file.path.to_string_lossy().into_owned());
        }
        let known = self
            .addresses
            .iter()
            .find(|(id, asked, _)| *id == song.id && asked.elapsed() < ADDRESS_LASTS)?;
        Some(known.2.clone())
    }

    fn remember(&mut self, id: String, address: String) {
        self.addresses.retain(|(known, ..)| *known != id);
        self.addresses.insert(0, (id, Instant::now(), address));
        self.addresses.truncate(MOST_ADDRESSES);
    }
}

/// Where the sound of the song `id` is.
fn sound(source: &dyn Source, id: &str) -> Result<String> {
    let stream = source.stream(id)?;
    let address = stream.tracks.sound_url(None).map(str::to_owned);
    address.ok_or_else(|| Error::Unavailable("it has no sound of its own".into()))
}

/// The songs of `list` from the start, all of them or the first [`MOST_SONGS`].
fn whole(source: &dyn Source, list: &Collection) -> Result<Vec<Song>> {
    let mut page = source.songs(list, None)?;
    let mut songs = std::mem::take(&mut page.items);
    while songs.len() < MOST_SONGS
        && let Some(next) = &page.next
    {
        page = source.songs(list, Some(next))?;
        if page.items.is_empty() {
            break;
        }
        songs.append(&mut page.items);
    }
    songs.truncate(MOST_SONGS);
    Ok(songs)
}

fn queued(songs: Vec<Song>, from: &Option<Rc<Collection>>) -> Vec<Queued> {
    let mut known = std::collections::HashSet::new();
    songs
        .into_iter()
        .filter(|song| known.insert(song.id.clone()))
        .map(|song| Queued::new(song, from.clone()))
        .collect()
}

/// A slider for the seek bar, which goes from 0 to 100.
pub fn seek_slider(cx: &mut Context<SomeApp>) -> Entity<SliderState> {
    let slider = cx.new(|_| SliderState::new().min(0.).max(100.).step(0.1));
    cx.subscribe(&slider, |app, _, event, cx| {
        let percent = |value: &SliderValue| match value {
            SliderValue::Single(at) | SliderValue::Range(at, _) => *at,
        };
        match event {
            SliderEvent::Change(value) => app.deck.scrub = Some(percent(value)),
            SliderEvent::Release(value) => {
                app.deck.scrub = None;
                let second = app.deck.length() * f64::from(percent(value)) / 100.;
                app.seek_song(second, cx);
            }
        }
        cx.notify();
    })
    .detach();
    slider
}

impl SomeApp {
    /// Plays `song`, and songs like it after it.
    pub fn play_song(&mut self, song: Song, cx: &mut Context<Self>) {
        let radio = song.file.is_none().then(|| Radio {
            watch: Watch::radio(&song.id),
            next: None,
        });
        self.start_queue(vec![Queued::new(song, None)], 0, cx);
        self.deck.radio = radio;
        self.continue_radio(cx);
    }

    /// Plays the songs among `items` one after the other, starting with the one at `index`. They
    /// are `from` an album or a playlist, or from a list of the user's.
    pub fn play_songs(
        &mut self,
        items: &[Media],
        index: usize,
        from: Option<Collection>,
        cx: &mut Context<Self>,
    ) {
        let from = from.map(Rc::new);
        let before = items.iter().take(index).filter_map(Media::song).count();
        let songs = items.iter().filter_map(Media::song).cloned().collect();
        self.start_queue(queued(songs, &from), before, cx);
    }

    /// Puts `songs` in place of the queue and plays the one at `index`.
    fn start_queue(&mut self, songs: Vec<Queued>, index: usize, cx: &mut Context<Self>) {
        if songs.is_empty() {
            return;
        }
        self.deck.radio = None;
        self.deck.joining = None;
        self.deck.gathering = None;
        self.deck.queue.replace(songs, index);
        self.play(Open::Music, cx);
        self.open_song(cx);
    }

    /// Plays the album or the playlist `list`: its first part as soon as it is there, while the
    /// rest follows. In a random order it has to be there whole first.
    pub fn play_collection(&mut self, list: Collection, shuffle: bool, cx: &mut Context<Self>) {
        let source = self.services.source.clone();
        self.deck.gathering = Some(cx.spawn(async move |app, cx| {
            let asked = list.clone();
            let answer = away(cx, move || {
                if shuffle {
                    let mut items = whole(&*source, &asked)?;
                    fastrand::shuffle(&mut items);
                    Ok(Page { items, next: None })
                } else {
                    source.songs(&asked, None)
                }
            });
            let answer = answer.await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(page) if !page.items.is_empty() => {
                        let from = Some(Rc::new(list.clone()));
                        app.start_queue(queued(page.items, &from), 0, cx);
                        if let Some(next) = page.next {
                            app.join_rest(list, next, cx);
                        }
                    }
                    answer => app.failed_to_gather(answer.err(), cx),
                }
                cx.notify();
            });
        }));
    }

    fn failed_to_gather(&mut self, error: Option<Error>, cx: &mut Context<Self>) {
        if let Some(error) = error {
            log::warn!("couldn't get the songs: {error}");
        }
        self.say("Couldn't load it. Check your connection and try again.", cx);
    }

    /// Adds the songs of `list` that follow `next`, a part at a time.
    fn join_rest(&mut self, list: Collection, next: String, cx: &mut Context<Self>) {
        let source = self.services.source.clone();
        let from = Some(Rc::new(list.clone()));
        self.deck.joining = Some(cx.spawn(async move |app, cx| {
            let mut next = Some(next);
            while let Some(after) = next {
                let (source, asked) = (source.clone(), list.clone());
                let page = match away(cx, move || source.songs(&asked, Some(&after))).await {
                    Ok(page) => page,
                    // What is there still plays.
                    Err(error) => {
                        return log::warn!("couldn't get the rest of the songs: {error}");
                    }
                };
                next = page.next;
                let more = app.update(cx, |app, cx| {
                    let queue = &mut app.deck.queue;
                    let mut songs = queue.without_known(page.items);
                    songs.truncate(MOST_SONGS.saturating_sub(queue.len()));
                    let more = !songs.is_empty() && queue.len() + songs.len() < MOST_SONGS;
                    queue.append(queued(songs, &from));
                    cx.notify();
                    more
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// Asks for more of the radio once few songs are left.
    fn continue_radio(&mut self, cx: &mut Context<Self>) {
        let deck = &mut self.deck;
        let Some(radio) = &deck.radio else {
            return;
        };
        if deck.joining.is_some() || deck.queue.left() > RADIO_LEFT {
            return;
        }
        let (watch, after) = (radio.watch.clone(), radio.next.clone());
        let source = self.services.source.clone();
        self.deck.joining = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || source.queue(&watch, after.as_deref())).await;
            let _ = app.update(cx, |app, cx| {
                app.deck.joining = None;
                match answer {
                    Ok(page) => {
                        let songs = app.deck.queue.without_known(page.items);
                        app.deck.queue.append(queued(songs, &None));
                        app.deck.radio = page.next.map(|next| Radio {
                            watch: app
                                .deck
                                .radio
                                .take()
                                .map(|radio| radio.watch)
                                .unwrap_or_default(),
                            next: Some(next),
                        });
                        app.look_ahead_of_song(cx);
                        cx.notify();
                    }
                    // The queue still plays what it has, and the next song asks again.
                    Err(error) => log::warn!("couldn't get the radio: {error}"),
                }
            });
        }));
    }

    /// Puts `items`, which are songs or lists of them, after the current song or at the end.
    pub fn enqueue(&mut self, items: Items, next: bool, cx: &mut Context<Self>) {
        let done = if next {
            "Playing next"
        } else {
            "Added to queue"
        };
        if items.iter().all(|media| media.song().is_some()) {
            let songs = items.iter().filter_map(Media::song).cloned().collect();
            self.enqueue_songs(queued(songs, &None), next, cx);
            return self.say(done, cx);
        }
        let source = self.services.source.clone();
        let items: Vec<Media> = items.to_vec();
        self.deck.gathering = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || {
                let mut lists = Vec::new();
                for media in items {
                    match media {
                        Media::Song(song) => lists.push((None, vec![song])),
                        Media::Music(list) => {
                            let songs = whole(&*source, &list)?;
                            lists.push((Some(list), songs));
                        }
                        _ => {}
                    }
                }
                Ok(lists)
            });
            let answer: Result<Vec<(Option<Collection>, Vec<Song>)>> = answer.await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(lists) => {
                        let songs = lists
                            .into_iter()
                            .flat_map(|(from, songs)| queued(songs, &from.map(Rc::new)))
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

    fn enqueue_songs(&mut self, songs: Vec<Queued>, next: bool, cx: &mut Context<Self>) {
        if self.deck.queue.is_empty() {
            self.start_queue(songs, 0, cx);
        } else if next {
            self.deck.queue.play_next(songs);
        } else {
            self.deck.queue.append(songs);
        }
        self.look_ahead_of_song(cx);
    }

    /// The ID of the song that plays, while the player has music.
    pub fn playing_song(&self) -> Option<&str> {
        if self.player != Some(Open::Music) {
            return None;
        }
        Some(self.deck.queue.current()?.media.id())
    }

    /// Plays the song at `place` in the queue.
    pub fn go_to_song(&mut self, place: usize, cx: &mut Context<Self>) {
        if self.has_film() {
            self.play(Open::Music, cx);
        }
        self.deck.queue.go_to(place);
        self.playing = true;
        self.open_song(cx);
    }

    /// Goes on to the next song, or back to the one before or to the start of this one.
    pub fn skip(&mut self, forward: bool, cx: &mut Context<Self>) {
        match self.deck.queue.beside(forward) {
            Some(place) if forward || self.deck.time() <= STARTS_OVER => {
                self.deck.queue.go_to(place);
                self.open_song(cx);
            }
            _ if forward => {}
            _ => self.seek_song(0., cx),
        }
    }

    pub fn shuffle_queue(&mut self, cx: &mut Context<Self>) {
        let shuffled = !self.deck.queue.is_shuffled();
        self.deck.queue.set_shuffled(shuffled);
        self.look_ahead_of_song(cx);
    }

    pub fn turn_repeat(&mut self, cx: &mut Context<Self>) {
        self.deck.queue.turn_repeat();
        self.look_ahead_of_song(cx);
    }

    /// Plays the current song from its start.
    fn open_song(&mut self, cx: &mut Context<Self>) {
        self.deck.start = None;
        self.deck.tries = 0;
        self.deck.scrub = None;
        self.load_song(cx);
        self.continue_radio(cx);
        cx.notify();
    }

    /// Finds out where the song is and plays it.
    fn load_song(&mut self, cx: &mut Context<Self>) {
        let deck = &mut self.deck;
        let Some(song) = deck.queue.song() else {
            return;
        };
        let id = song.id.clone();
        if deck.tries > 0 {
            // Where it was didn't work out.
            deck.addresses.retain(|(known, ..)| *known != id);
        }
        deck.loading = None;
        deck.ahead = None;
        deck.status = Status {
            state: State::Opening,
            position: deck.start.unwrap_or_default(),
            ..Status::default()
        };
        if let Some(address) = deck.queue.song().and_then(|song| deck.address(song)) {
            return self.start_song(address, cx);
        }
        // What played before shouldn't go on while the next is on its way.
        if let Some(player) = &deck.player {
            player.close();
        }
        deck.phase = Phase::Loading;
        let source = self.services.source.clone();
        self.deck.loading = Some(cx.spawn(async move |app, cx| {
            let asked = id.clone();
            let answer = away(cx, move || sound(&*source, &asked)).await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(address) => {
                        app.deck.remember(id, address.clone());
                        app.start_song(address, cx);
                    }
                    Err(error) => {
                        log::warn!("couldn't get the song {id}: {error}");
                        match error {
                            Error::Unavailable(_) => app.pass_song(cx),
                            _ => app.play_song_later(cx),
                        }
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Hands the song to the player.
    fn start_song(&mut self, source: String, cx: &mut Context<Self>) {
        self.deck.phase = Phase::Ready;
        if !self.services.plays {
            // Nothing plays in tests and pictures of the design.
            self.deck.status.state = State::Ready;
            return;
        }
        if self.deck.player.is_none() {
            let player = Player::sound();
            let changes = player.changes.clone();
            let window = self.window;
            self.deck.player = Some(player);
            self.deck.changes = Some(cx.spawn(async move |app, cx| {
                while changes.recv().await.is_ok() {
                    let updated = cx.update_window(window, |_, window, cx| {
                        app.update(cx, |app, cx| app.follow_song(window, cx))
                    });
                    if !matches!(updated, Ok(Ok(()))) {
                        break;
                    }
                }
            }));
        }
        if let Some(player) = &self.deck.player {
            player.open(player::Media {
                source,
                start: self.deck.start,
                paused: !self.playing || self.has_film(),
                speed: 1.,
                ..Default::default()
            });
        }
    }

    /// Takes over what the player has to tell.
    fn follow_song(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(player) = &self.deck.player else {
            return;
        };
        let status = player.status();
        // What is closed says nothing of the song that is on its way.
        if status.state != State::Idle {
            self.take_status(status, cx);
        }
        if self.deck.scrub.is_none() {
            let at = self.deck.at();
            self.music_position
                .update(cx, |slider, cx| slider.set_value(at, window, cx));
        }
        cx.notify();
    }

    fn take_status(&mut self, status: Status, cx: &mut Context<Self>) {
        let deck = &mut self.deck;
        let before = std::mem::replace(&mut deck.status, status);
        let status = &deck.status;
        if status.state == State::Ready && status.position > deck.tried_at + 10. {
            deck.tries = 0;
        }
        let started = status.state == State::Ready && before.state != State::Ready;
        let broken = status.broken.is_some_and(|at| status.position >= at - 1.);
        if status.state == State::Failed || broken {
            self.mend_song(cx);
        } else if status.state == State::Ended && before.state != State::Ended {
            self.end_song(cx);
        } else if started && self.deck.ahead.is_none() {
            self.look_ahead_of_song(cx);
        }
    }

    fn end_song(&mut self, cx: &mut Context<Self>) {
        match self.deck.queue.after() {
            Some(place) if place == self.deck.queue.at() => self.seek_song(0., cx),
            Some(place) => {
                self.deck.queue.go_to(place);
                self.open_song(cx);
            }
            None => self.playing = false,
        }
    }

    /// Finds out where the next song is, so that it starts at once.
    fn look_ahead_of_song(&mut self, cx: &mut Context<Self>) {
        let deck = &self.deck;
        let next = deck.queue.after().and_then(|place| deck.queue.get(place));
        let Some(song) = next.and_then(|queued| queued.media.song()) else {
            return;
        };
        if deck.phase != Phase::Ready || deck.address(song).is_some() {
            return;
        }
        let id = song.id.clone();
        let source = self.services.source.clone();
        self.deck.ahead = Some(cx.spawn(async move |app, cx| {
            let asked = id.clone();
            if let Ok(address) = away(cx, move || sound(&*source, &asked)).await {
                let _ = app.update(cx, |app, _| app.deck.remember(id, address));
            }
        }));
    }

    /// Plays on after the song broke off, once some time has passed.
    fn mend_song(&mut self, cx: &mut Context<Self>) {
        let deck = &mut self.deck;
        if deck.phase == Phase::Loading {
            return;
        }
        deck.tried_at = deck.status.position;
        deck.start = Some(deck.status.position).filter(|at| *at > 0.);
        if let Some(player) = &deck.player {
            player.close();
        }
        if deck.queue.song().is_some_and(|song| song.file.is_some()) {
            // Waiting doesn't mend a file.
            return self.pass_song(cx);
        }
        self.play_song_later(cx);
    }

    /// Loads the song again after a while, unless that was tried too often.
    fn play_song_later(&mut self, cx: &mut Context<Self>) {
        let playing = self.playing;
        let deck = &mut self.deck;
        let Some(wait) = rest_before(deck.tries + 1).filter(|_| playing) else {
            deck.phase = Phase::Failed;
            self.playing = false;
            return self.say("Couldn't play it. Check your connection and try again.", cx);
        };
        deck.phase = Phase::Loading;
        deck.tries += 1;
        log::info!("playing the song on from {:?} in {wait:?}", deck.start);
        deck.loading = Some(cx.spawn(async move |app, cx| {
            cx.background_executor().timer(wait).await;
            let _ = app.update(cx, |app, cx| app.load_song(cx));
        }));
    }

    /// Goes on to the next song in place of one that can't be played.
    fn pass_song(&mut self, cx: &mut Context<Self>) {
        self.say("This song can't be played", cx);
        // Never round and round through a list of which nothing plays.
        let queue = &self.deck.queue;
        let next = queue.beside(true).filter(|place| *place > queue.at());
        match next.filter(|_| self.playing) {
            Some(place) => {
                self.deck.queue.go_to(place);
                self.open_song(cx);
            }
            None => {
                self.deck.phase = Phase::Failed;
                self.playing = false;
            }
        }
    }

    /// Plays or pauses the song.
    pub fn play_music(&mut self, playing: bool, cx: &mut Context<Self>) {
        let deck = &mut self.deck;
        if playing && deck.phase == Phase::Failed {
            deck.start = Some(deck.status.position).filter(|at| *at > 0.);
            deck.tries = 0;
            // A player that couldn't start gets another chance.
            deck.player = None;
            deck.changes = None;
            return self.load_song(cx);
        }
        let known = deck.queue.song().and_then(|song| deck.address(song));
        if playing && deck.phase == Phase::Ready && known.is_none() {
            // Its address has run out.
            deck.start = Some(deck.status.position);
            return self.load_song(cx);
        }
        if playing && deck.status.state == State::Ended {
            self.seek_song(0., cx);
        }
        if let Some(player) = &self.deck.player {
            player.pause(!playing);
        }
    }

    /// Goes to `second` of the song.
    pub fn seek_song(&mut self, second: f64, cx: &mut Context<Self>) {
        let deck = &mut self.deck;
        let length = deck.length();
        let second = if length > 0. {
            second.clamp(0., length)
        } else {
            second.max(0.)
        };
        deck.status.position = second;
        if deck.phase == Phase::Loading {
            // Nothing is open yet that could go there.
            deck.start = Some(second);
        } else if let Some(player) = &deck.player {
            deck.status.state = State::Waiting;
            player.seek(second);
        }
        cx.notify();
    }
}
