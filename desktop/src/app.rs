//! What the app shows and where: the navigation, the open pages, and the player over them.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_base::{
    input::{InputEvent, InputState, TextareaState},
    slider::SliderState,
};
use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};
use some_core::{
    library::Uuid,
    music::{Artist, Collection},
    nearby,
    youtube::{self, Channel, Playlist, Video},
};

use crate::{
    bench::{Bench, Grip, Tool},
    controls::Controls,
    deck::{self, Deck},
    dimens::*,
    downloads::{Asking, Downloads},
    feeds::{Feeds, away},
    film::{self, Film},
    library::{Library, positions},
    local::Device,
    media::{self, Items, Media},
    pictures::{self, logo},
    recognition::Recognizing,
    screens,
    settings::Settings,
    source::Services,
    subscriptions::Subscriptions,
    sync::Syncing,
    system, theme,
    transfers::Transfers,
    ui::*,
    updates::Updates,
    views::Views,
    zoom::Zoom,
};

/// What the past searches are kept as.
const SEARCHES: &str = "searches";
/// The window around the panes, which are [`ColorRole::SURFACE`].
const WINDOW: ColorRole = ColorRole::SURFACE_CONTAINER;
/// The room for the rail and the page together from which the rail is open by itself.
const RAIL_FROM: f32 = 1100.;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    #[default]
    Home,
    Search,
    Library,
    Tools,
    Settings,
}

impl Tab {
    /// Each tab with its key, label, and icon.
    pub const ALL: [(Self, &'static str, TextFn, &'static str); 5] = [
        (Self::Home, "home", texts::tab_home, "home"),
        (Self::Search, "search", texts::tab_search, "search"),
        (Self::Library, "library", texts::tab_library, "folder"),
        (
            Self::Tools,
            "tools",
            texts::tab_tools,
            "home_repair_service",
        ),
        (Self::Settings, "settings", texts::tab_settings, "settings"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Section {
    #[default]
    Video,
    Music,
}

/// A page opened over a tab, with what the list it was opened from says about it.
#[derive(Clone, Debug)]
pub enum Page {
    Subscriptions,
    Channel(Channel),
    /// An album or a playlist of songs
    Collection(Collection),
    Artist(Artist),
    VideoPlaylist(Playlist),
    /// Every playlist in the library.
    Playlists,
    /// Everything saved to the library.
    Saved,
    Kept(Kept),
    /// Sending files to devices nearby.
    Transfer,
    /// What was picked to be sent.
    PickedFiles,
    /// The transfer with this ID, from here or to here.
    Moving(u64),
    /// Making a new file of a song or a video.
    Bench(Tool),
}

impl Page {
    /// The name of what it is about.
    pub fn name(&self) -> &str {
        match self {
            Self::Subscriptions => texts::subscriptions(),
            Self::Channel(channel) => &channel.name,
            Self::Collection(collection) => &collection.title,
            Self::Artist(artist) => &artist.name,
            Self::VideoPlaylist(playlist) => &playlist.title,
            Self::Playlists => texts::playlists(),
            Self::Saved => texts::library_saved(),
            Self::Kept(_) => "",
            Self::Transfer => texts::transfer_title(),
            Self::PickedFiles => texts::transfer_picked(),
            Self::Moving(_) => texts::transfer_title(),
            Self::Bench(tool) => tool.name(),
        }
    }
}

impl PartialEq for Page {
    /// Whether both are about the same thing: one list can say more about it than another.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Channel(a), Self::Channel(b)) => a.id == b.id,
            (Self::Collection(a), Self::Collection(b)) => a.id == b.id,
            (Self::Artist(a), Self::Artist(b)) => a.id == b.id,
            (Self::VideoPlaylist(a), Self::VideoPlaylist(b)) => a.id == b.id,
            (Self::Kept(a), Self::Kept(b)) => a == b,
            (Self::Moving(a), Self::Moving(b)) => a == b,
            (Self::Bench(a), Self::Bench(b)) => a == b,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// A list kept in the library or on the computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kept {
    LikedSongs,
    LikedVideos,
    WatchLater,
    /// The user's own playlist of songs with this ID
    Songs(Uuid),
    /// The same of videos
    Videos(Uuid),
    /// Songs on this computer that are of the same album
    Album(u64),
    Artist(u64),
    Folder(u64),
}

impl Kept {
    /// What its cover shows: a symbol for one of the app's own lists and for what has no picture,
    /// and otherwise the pictures at `covers`.
    pub fn face(self, covers: &[Option<String>]) -> Face {
        match self {
            Self::LikedSongs | Self::LikedVideos => Face::Icon("favorite"),
            Self::WatchLater => Face::Icon("schedule"),
            Self::Folder(_) => Face::Icon("folder"),
            Self::Videos(_) if covers.is_empty() => Face::Icon("playlist_play"),
            _ if covers.is_empty() => Face::Icon("queue_music"),
            _ => match covers {
                [None] => Face::Icon(match self {
                    Self::Album(_) => "album",
                    Self::Artist(_) => "person",
                    _ => "queue_music",
                }),
                [one] => Face::Picture(one.clone()),
                covers => Face::Mosaic(covers.to_vec()),
            },
        }
    }

    /// Whether it is a list of videos rather than of songs.
    pub fn holds_videos(self) -> bool {
        matches!(self, Self::LikedVideos | Self::WatchLater | Self::Videos(_))
    }

    /// Whether it is made of the songs on this computer.
    pub fn is_on_device(self) -> bool {
        matches!(self, Self::Album(_) | Self::Artist(_) | Self::Folder(_))
    }

    /// The list `media` goes in once it is liked.
    pub fn likes(media: &Media) -> Option<Self> {
        match media {
            Media::Song(_) => Some(Self::LikedSongs),
            Media::Video(_) => Some(Self::LikedVideos),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Player {
    Music,
    Video,
    Shorts,
}

/// What is beside the playing video.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    Options,
    Speed,
    Quality,
    Audio,
    Subtitles,
    Chapters,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialog {
    /// Names a playlist of videos, or else of songs, for what it is asked about
    NewPlaylist {
        videos: bool,
    },
    RenamePlaylist(Kept),
    DeletePlaylist(Kept),
    AddToPlaylist,
    /// Asks in which quality videos are downloaded
    Quality,
    DeleteFiles,
    Unsubscribe,
    RemoveSubscriptions,
    ClearHistory,
    /// Corrects another song though something of the open one isn't saved
    DiscardDetails,
    Recognition,
    /// Picks something to send
    AddFiles,
    /// Writes a text to send, or changes the one at this place among what is picked
    WriteText(Option<usize>),
    /// Asks whether the transfer with this ID is to be stopped
    StopTransfer(u64),
    /// Says why a file didn't arrive
    WhyFailed(nearby::Failure),
    /// Opens the file at the place `index` that came with the transfer `id`
    OpenReceived {
        id: u64,
        index: usize,
    },
    /// Says how a problem with the app is reported
    Report,
    /// Asks whether a paired device is to be forgotten
    Unpair,
}

/// Where the button on a message leads.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Lead {
    /// To the transfer with this ID
    Transfer(u64),
    /// To the page of a new version, at this address
    Page(String),
}

/// What the wheel or the touchpad did last over the Shorts. One turn of either is one Short.
#[derive(Default)]
struct ShortsWheel {
    last: Option<Instant>,
    turned: Option<Instant>,
    /// How far the fingers went since they last rested, in dp.
    distance: f32,
}

impl ShortsWheel {
    /// Fingers that rest this long start anew. What a touchpad sends as it runs out comes faster.
    const REST: Duration = Duration::from_millis(120);
    /// A wheel's notches that come faster than this count as one.
    const NOTCH: Duration = Duration::from_millis(200);
    const FAR_ENOUGH: f32 = 40.;

    /// Which way to go for `delta`, if anywhere: 1 is the next Short.
    fn turn(&mut self, delta: ScrollDelta, now: Instant) -> Option<isize> {
        let since = |at: Option<Instant>| at.map_or(Duration::MAX, |at| now.duration_since(at));
        let rested = since(self.last.replace(now)) > Self::REST;
        let way = match delta {
            ScrollDelta::Lines(lines) => {
                if lines.y == 0. || since(self.turned) < Self::NOTCH {
                    return None;
                }
                lines.y
            }
            ScrollDelta::Pixels(distance) => {
                if rested {
                    self.distance = 0.;
                    self.turned = None;
                }
                self.distance += f32::from(distance.y);
                if self.turned.is_some() || self.distance.abs() < Self::FAR_ENOUGH {
                    return None;
                }
                self.distance
            }
        };
        self.turned = Some(now);
        Some(if way < 0. { 1 } else { -1 })
    }
}

/// Where the queue is when it is open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum QueuePlace {
    /// Beside the page
    Docked,
    /// Over the page's end
    Floating,
    /// Over the player of a phone's layout
    Sheet,
}

/// How long typing rests before suggestions are fetched.
const SUGGEST_AFTER: Duration = Duration::from_millis(250);
/// How many past searches are kept.
const PAST_SEARCHES: usize = 50;

pub struct SomeApp {
    pub services: Services,
    pub sync: Syncing,
    pub feeds: Feeds,
    pub subscriptions: Subscriptions,
    pub library: Rc<Library>,
    pub device: Device,
    pub downloads: Downloads,
    /// What the dialog about their quality is asked for
    pub asking: Option<Asking>,
    pub transfers: Transfers,
    pub bench: Bench,
    /// While it shows that the page is refreshed
    pub refreshing: Option<Task<()>>,
    pub tab: Tab,
    pub section: Section,
    /// The pages that are open over the tab.
    pub pages: Vec<Page>,
    /// The pages that were open over the other tabs when they were left.
    left: HashMap<Tab, Vec<Page>>,
    /// Whether the pages were opened from the rail. They aren't the tab's own then, which are
    /// still in `left`.
    shortcut: bool,
    /// The player over the pages. It stays set while the player slides away.
    pub player: Option<Player>,
    pub player_open: bool,
    pub playing: bool,
    pub queue_open: bool,
    /// Whether the queue was open before the player opened, which shows it beside itself.
    queue_was_open: bool,
    /// The queue is to open once the window has room for it beside the page.
    queue_waits: bool,
    /// How the last frame laid out the queue.
    queue_place: QueuePlace,
    /// Asks for songs or videos that are to be played or queued
    pub gathering: Option<Task<()>>,
    /// Asks for the rest of the playlist whose videos play
    pub joining: Option<Task<()>>,
    /// The songs that play, one after the other.
    pub deck: Deck,
    /// The video or the Short that is open.
    pub film: Film,
    /// The Shorts that may be opened next.
    pub ahead: Vec<film::Asked>,
    /// Where videos were left, the last one first.
    pub positions: HashMap<String, f64>,
    /// The connection's speed, in bits a second.
    pub rate: f64,
    /// How many lines the screen has.
    pub lines: u32,
    pub zoom: Zoom,
    /// What Windows shows of what plays, if anything is really played.
    pub controls: Option<Controls>,
    /// The graphics card the window is drawn with, if anything is really played.
    pub adapter: Option<String>,
    pub window: AnyWindowHandle,
    pub shorts: Items,
    /// Which Short plays.
    pub short: usize,
    /// How many times a Short was opened: each time starts at its Short rather than scrolling
    /// there from the last one.
    pub shorts_opened: usize,
    shorts_wheel: ShortsWheel,
    /// Whether the video covers the whole screen, which a wide window does for it.
    pub full: bool,
    /// Whether the window was last told to. It only does it a moment later.
    pub full_screen: bool,
    /// Whether the pointer is hidden, as it is over a video that nothing else lies on.
    pointer_hidden: bool,
    /// The files that are being dragged over the window
    pub dragged: Option<Rc<ExternalPaths>>,
    /// The window's width when it was last drawn.
    width: f32,
    pub panel: Option<Panel>,
    pub selection: Option<Selection>,
    pub dialog: Option<Dialog>,
    /// What the dialog asks about.
    pub subject: Items,
    /// The song that is listened to, while that dialog is open.
    pub recognizing: Option<Recognizing>,
    /// The field in the dialog that just opened, if it is typed in.
    typing: Option<FocusHandle>,
    /// The user closed the rail where the window's width would have it open.
    rail_closed: bool,
    /// The user opened the rail where the window's width would have it closed. It lasts until the
    /// window is wider or narrower than that.
    rail_opened: bool,
    /// The user closed the chapters beside the video.
    pub chapters_closed: bool,
    pub settings: Settings,
    pub updates: Updates,
    /// The lists picked on the pages of channels, by the channels' IDs. Others show their first.
    pub channel_tabs: HashMap<String, youtube::Tab>,
    /// The picked item of each group of chips, tabs, or choices.
    picks: HashMap<&'static str, usize>,
    /// How the lists are shown.
    pub views: Views,
    /// Everything that is turned on.
    switches: HashSet<&'static str>,
    pub open_menu: Option<&'static str>,
    pub message: Option<SharedString>,
    message_timer: Option<Task<()>>,
    message_leads: Option<Lead>,
    /// The search whose results show.
    pub query: Option<SharedString>,
    /// The past searches, the last one first.
    pub searches: Vec<String>,
    /// What others search for that starts like what is typed.
    pub suggestions: Vec<String>,
    suggesting: Option<Task<()>>,
    /// Whether the past searches and suggestions are over the page.
    pub searching: bool,
    pub search: Entity<InputState>,
    pub channel_search: Entity<InputState>,
    pub name_input: Entity<InputState>,
    /// A text that is written to be sent
    pub text_input: Entity<TextareaState>,
    pub music_position: Entity<SliderState>,
    pub video_position: Entity<SliderState>,
    /// Has the keyboard while nothing else does.
    focus: FocusHandle,
    ui: Ui,
}

impl SomeApp {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input =
            |hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let (search, channel_search, name_input) = (
            input(texts::search_hint()),
            input(texts::search_hint()),
            input(""),
        );
        for state in [&search, &channel_search, &name_input] {
            // What is typed decides what can be pressed beside it.
            cx.observe(state, |_, _, cx| cx.notify()).detach();
        }
        let text_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(5, 12));
        cx.observe(&text_input, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(
            &search,
            window,
            |app, search, event, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    let query = search.read(cx).value();
                    app.search_for(query, window, cx);
                }
                InputEvent::Focus => {
                    app.searching = true;
                    app.suggest(cx);
                    cx.notify();
                }
                InputEvent::Change => app.suggest(cx),
                _ => {}
            },
        )
        .detach();
        cx.subscribe(&name_input, |app, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                app.finish_name(cx);
            }
        })
        .detach();
        pictures::watch(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // What had the focus is gone, such as with its page.
        cx.on_focus_lost(window, |app, window, cx| window.focus(&app.focus, cx))
            .detach();
        cx.on_release(|app, _| app.keep_position()).detach();
        let kept = &services.library.library;
        let positions = positions(kept);
        let rate = film::known_rate(&services.store);
        let lines = window.display(cx).map_or(1080, |display| {
            (f32::from(display.bounds().size.height) * window.scale_factor()) as u32
        });
        let adapter = window.gpu_specs().filter(|_| services.plays);
        let adapter = adapter.map(|specs| specs.device_name);
        let settings = Settings::new(&services.store);
        let updates = Updates::new(&services.store);
        let plays = services.plays;
        let mut app = Self {
            searches: services.store.read(SEARCHES),
            suggestions: Vec::new(),
            suggesting: None,
            sync: Syncing::default(),
            subscriptions: Subscriptions::new(kept),
            library: Rc::new(Library::new(kept)),
            device: Device::default(),
            downloads: Downloads::default(),
            asking: None,
            transfers: Transfers::default(),
            bench: Bench::new(window, cx),
            views: Views::new(&services.store),
            services,
            feeds: Feeds::default(),
            refreshing: None,
            tab: Tab::default(),
            section: Section::default(),
            pages: Vec::new(),
            left: HashMap::new(),
            shortcut: false,
            player: None,
            player_open: false,
            playing: true,
            queue_open: false,
            queue_was_open: false,
            queue_waits: false,
            queue_place: QueuePlace::Docked,
            gathering: None,
            joining: None,
            deck: Deck::default(),
            film: Film::new(Video::default()),
            ahead: Vec::new(),
            positions,
            rate,
            lines,
            zoom: Zoom::default(),
            controls: None,
            adapter,
            window: window.window_handle(),
            shorts: Items::default(),
            short: 0,
            shorts_opened: 0,
            shorts_wheel: ShortsWheel::default(),
            full: false,
            full_screen: false,
            pointer_hidden: false,
            dragged: None,
            width: design_width(window),
            panel: None,
            selection: None,
            query: None,
            searching: false,
            dialog: None,
            recognizing: None,
            subject: Items::default(),
            typing: None,
            rail_closed: false,
            rail_opened: false,
            chapters_closed: false,
            settings,
            updates,
            channel_tabs: HashMap::new(),
            picks: HashMap::new(),
            switches: HashSet::new(),
            open_menu: None,
            message: None,
            message_timer: None,
            message_leads: None,
            search,
            channel_search,
            name_input,
            text_input,
            music_position: deck::seek_slider(cx),
            video_position: film::seek_slider(cx),
            focus,
            ui: Ui::new(cx.weak_entity()),
        };
        if plays {
            app.use_controls(window, cx);
        }
        app.rejoin_nearby(cx);
        app.follow_sync(cx);
        app.look_for_updates(cx);
        app
    }

    #[cfg(feature = "capture")]
    pub fn open_rail(&mut self, open: bool) {
        self.rail_closed = !open;
        self.rail_opened = open;
    }

    /// Whether the window is laid out for a pointer rather than as on a phone.
    fn is_wide(&self) -> bool {
        self.width >= MEDIUM
    }

    pub fn open(&mut self, page: Page) {
        self.close_player();
        self.selection = None;
        if self.pages.last() != Some(&page) {
            if let Page::Channel(channel) = &page {
                self.channel_tabs.remove(&channel.id);
            }
            self.pages.push(page);
            self.ui.forget_scroll(self.spot());
        }
    }

    /// Opens `page` straight from the navigation, over `tab`, whose own pages are kept.
    pub fn go_to(&mut self, tab: Tab, page: Page) {
        self.leave_tab();
        self.tab = tab;
        self.shortcut = true;
        self.open(page);
        self.searching = false;
    }

    /// Which page is shown.
    fn spot(&self) -> Spot {
        Spot::new(self.tab, self.shortcut, self.pages.len())
    }

    /// Whether `page` is open, in any tab.
    pub fn has_page(&self, page: &Page) -> bool {
        self.pages.contains(page) || self.left.values().any(|pages| pages.contains(page))
    }

    /// Closes the pages that don't pass `keep`, in every tab.
    pub fn retain_pages(&mut self, keep: impl Fn(&Self, &Page) -> bool) {
        let mut pages = std::mem::take(&mut self.pages);
        pages.retain(|page| keep(self, page));
        self.pages = pages;
        let mut left = std::mem::take(&mut self.left);
        for pages in left.values_mut() {
            pages.retain(|page| keep(self, page));
        }
        self.left = left;
    }

    pub fn open_player(&mut self) {
        if self.player_open {
            return;
        }
        self.player_open = true;
        self.queue_was_open = self.queue_open || self.queue_waits;
        self.show_queue(self.player == Some(Player::Music));
    }

    /// Shows the queue beside the page, once there is room for it.
    fn show_queue(&mut self, show: bool) {
        let fits = self.width >= SIDE_PANE_FITS;
        self.queue_open = show && fits;
        self.queue_waits = show && !fits;
    }

    /// Opens the queue whatever the window's width is, or closes it.
    pub fn toggle_queue(&mut self) {
        self.queue_open = !self.queue_open;
        self.queue_waits = false;
    }

    /// Closes the queue when the window gets too narrow to have it beside the page, rather than
    /// laying it over the page or the player. It comes back with the room for it.
    fn fit_queue(&mut self) {
        let place = match self.width {
            SIDE_PANE_FITS.. => QueuePlace::Docked,
            MEDIUM.. => QueuePlace::Floating,
            _ => QueuePlace::Sheet,
        };
        if std::mem::replace(&mut self.queue_place, place) != place {
            self.show_queue(self.queue_open || self.queue_waits);
        }
    }

    pub fn close_player(&mut self) {
        if self.player_open {
            self.player_open = false;
            self.full = false;
            self.zoom = Zoom::default();
            self.panel = None;
            self.show_queue(self.queue_was_open);
        }
    }

    /// Opens the player of what the bar shows, or closes it.
    pub fn toggle_player(&mut self) {
        if self.player_open {
            self.close_player();
        } else {
            self.open_player();
        }
    }

    /// Whether the back button leads anywhere.
    fn can_go_back(&self) -> bool {
        self.player_open || !self.pages.is_empty() || self.selection.is_some()
    }

    pub fn back(&mut self) {
        self.selection = None;
        self.pages.pop();
        if self.pages.is_empty() && self.shortcut {
            self.shortcut = false;
            self.left.remove(&self.tab);
        }
    }

    /// Closes what is on top, as Escape and the mouse's back button do. Menus and dialogs close
    /// themselves.
    pub fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_addressed() {
            // It wants an answer rather than to be left.
        } else if self.open_menu.is_some() {
            self.open_menu = None;
        } else if self.dialog.is_some() {
            self.dialog = None;
        } else if self.panel.is_some() {
            self.panel = None;
        } else if self.searching {
            self.close_search(window, cx);
        } else if self.full {
            self.full = false;
        } else if self.player_open && self.queue_open && !self.is_wide() {
            self.toggle_queue();
        } else if self.player_open {
            self.close_player();
        } else if self.selection.is_some() {
            self.selection = None;
        } else if !self.leave_transfer() {
            self.back();
        }
        cx.notify();
    }

    /// Opens `tab` as it was left. If it is open, leaves its pages, then goes back to its top, and
    /// refreshes it from there.
    pub fn press_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let is_shown = self.tab == tab && !self.shortcut && !self.searching && !self.player_open;
        if is_shown {
            if !self.pages.is_empty() {
                self.go_to_root(tab);
            } else if self.ui.is_at_top() {
                self.refresh(cx);
            } else {
                self.ui.to_top(cx.entity_id(), window, cx);
            }
        } else {
            self.go(tab);
        }
    }

    /// Plays `item`, or opens its page.
    pub fn run(&mut self, item: &Item, cx: &mut Context<Self>) {
        match item.media() {
            Media::Song(song) => match item.then.clone() {
                Then::Radio | Then::Sound => self.play_song(song.clone(), cx),
                Then::Rest(from) => self.play_from(&item.items, item.index, from, cx),
            },
            Media::Video(video) if matches!(item.then, Then::Sound) => {
                self.play_song(media::sound_of(video), cx)
            }
            Media::Video(video) => self.play_video(video.clone(), cx),
            media => {
                if let Some(page) = media.page() {
                    self.open(page);
                }
            }
        }
    }

    pub fn play_video(&mut self, video: Video, cx: &mut Context<Self>) {
        self.play(Player::Video, cx);
        self.open_film(video, Vec::new(), false, cx);
    }

    /// Plays all of `items`, which are songs or videos, in their order or a random one.
    pub fn play_all(&mut self, items: &Items, shuffle: bool, cx: &mut Context<Self>) {
        let mut items = items.to_vec();
        if shuffle {
            fastrand::shuffle(&mut items);
        }
        match items.first() {
            Some(Media::Song(_)) => self.play_songs(&items, 0, None, cx),
            Some(Media::Video(_)) => {
                let mut videos = items.iter().filter_map(Media::video).cloned();
                if let Some(first) = videos.next() {
                    self.play(Player::Video, cx);
                    self.open_film(first, videos.collect(), false, cx);
                }
            }
            _ => {}
        }
    }

    /// Opens `player` and plays what it has, in place of the music or the video that played.
    pub fn play(&mut self, player: Player, cx: &mut Context<Self>) {
        self.gathering = None;
        self.joining = None;
        if player != Player::Music {
            self.play_music(false, cx);
        } else if self.has_film() {
            self.leave_film();
        }
        self.player = Some(player);
        self.playing = true;
        self.full = false;
        self.panel = None;
        if player != Player::Music {
            // It is of the music that has made way.
            self.queue_was_open = false;
            self.show_queue(false);
        }
        // A wide window plays music in the bar at its foot, and leaves the page as it is.
        if player != Player::Music || !self.is_wide() {
            self.close_player();
            self.open_player();
        }
        self.dialog = None;
    }

    /// Plays or pauses what is open.
    pub fn toggle_play(&mut self, cx: &mut Context<Self>) {
        let Some(player) = self.player else {
            return;
        };
        self.playing = !self.playing;
        if player == Player::Music {
            self.play_music(self.playing, cx);
        } else {
            self.play_film(self.playing, cx);
        }
    }

    /// Plays the Short `item`, with the others of its list above and below it.
    pub fn play_short(&mut self, item: &Item, cx: &mut Context<Self>) {
        self.shorts = item.items.clone();
        self.short = item.index;
        self.shorts_opened += 1;
        self.play(Player::Shorts, cx);
        self.open_short(cx);
    }

    fn open_short(&mut self, cx: &mut Context<Self>) {
        if let Some(video) = self.shorts.get(self.short).and_then(Media::video) {
            self.open_film(video.clone(), Vec::new(), true, cx);
        }
    }

    /// Goes to the next Short, or the one before with a `step` of -1.
    pub fn turn_short(&mut self, step: isize, cx: &mut Context<Self>) {
        let next = self.short.checked_add_signed(step);
        if let Some(short) = next.filter(|short| *short < self.shorts.len()) {
            self.short = short;
            self.playing = true;
            self.open_short(cx);
        }
    }

    pub fn scroll_shorts(&mut self, delta: ScrollDelta, cx: &mut Context<Self>) {
        if let Some(step) = self.shorts_wheel.turn(delta, Instant::now()) {
            self.turn_short(step, cx);
        }
    }

    /// Selects or unselects `item` if its list is being selected from, or if Ctrl or Shift asks
    /// for it, and says whether it did.
    pub fn select(&mut self, item: &Item, held: Modifiers, cx: &App) -> bool {
        let Some(selection) = self.selection.as_mut().filter(|list| list.is_from(item)) else {
            if (held.secondary(cx) || held.shift) && item.select.is_some() {
                self.selection = Selection::start(item);
                return true;
            }
            return false;
        };
        if held.shift {
            selection.pick_to(item);
        } else {
            selection.toggle(item);
        }
        if selection.is_empty() {
            self.selection = None;
        }
        true
    }

    /// Shows what `query` finds, or the empty page without one.
    pub fn search_for(
        &mut self,
        query: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let words: SharedString = query.into();
        let words: Vec<&str> = words.split_whitespace().collect();
        let query = Some(SharedString::from(words.join(" "))).filter(|query| !query.is_empty());
        let shown = query.clone().unwrap_or_default();
        self.search
            .update(cx, |search, cx| search.set_value(shown, window, cx));
        if query != self.query {
            // Other results start at their top, with all of them.
            self.ui.forget_lists(&screens::search::RESULTS);
            for group in screens::search::FILTERS {
                self.picks.remove(group);
            }
        }
        if let Some(query) = &query {
            self.remember_search(query);
            // From whatever page it was asked for.
            self.go_to_root(Tab::Search);
        }
        self.query = query;
        self.searching = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Puts `query` first among the past searches.
    fn remember_search(&mut self, query: &str) {
        let known = query.to_lowercase();
        self.searches.retain(|past| past.to_lowercase() != known);
        self.searches.insert(0, query.to_owned());
        self.searches.truncate(PAST_SEARCHES);
        self.services.store.write(SEARCHES, &self.searches);
    }

    pub fn forget_search(&mut self, query: &str) {
        self.searches.retain(|past| past != query);
        self.services.store.write(SEARCHES, &self.searches);
    }

    pub fn forget_searches(&mut self) {
        self.searches.clear();
        self.services.store.write(SEARCHES, &self.searches);
    }

    /// Fetches suggestions for what is typed, once typing rests.
    pub fn suggest(&mut self, cx: &mut Context<Self>) {
        let words = self.search.read(cx).value().trim().to_owned();
        if words.is_empty() {
            self.suggestions.clear();
            self.suggesting = None;
            return;
        }
        let source = self.services.source.clone();
        self.suggesting = Some(cx.spawn(async move |app, cx| {
            cx.background_executor().timer(SUGGEST_AFTER).await;
            let found = away(cx, move || source.suggestions(&words)).await;
            let _ = app.update(cx, |app, cx| {
                // The field works without them too.
                app.suggestions = found.unwrap_or_else(|error| {
                    log::warn!("couldn't get suggestions: {error}");
                    Vec::new()
                });
                cx.notify();
            });
        }));
    }

    /// Leaves the open search without searching.
    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query.clone().filter(|_| self.tab == Tab::Search);
        self.search.update(cx, |search, cx| {
            search.set_value(query.unwrap_or_default(), window, cx)
        });
        self.searching = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Empties the search field, to type something else.
    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.focus_search(window, cx);
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_wide() {
            self.go_to_root(Tab::Search);
        }
        self.searching = true;
        let field = self.search.read(cx).focus_handle(cx);
        window.focus(&field, cx);
        cx.notify();
    }

    /// The keys that work wherever the focus is, but not while something is typed.
    fn press_key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        let held = stroke.modifiers;
        let video = self.player_open && self.player == Some(Player::Video);
        let shorts = self.player_open && self.player == Some(Player::Shorts);
        match stroke.key.as_str() {
            "escape" => self.step_back(window, cx),
            "left" if held.alt => self.step_back(window, cx),
            "f" if held.secondary(cx) => self.focus_search(window, cx),
            "f5" => self.refresh(cx),
            "r" if held.secondary(cx) => self.refresh(cx),
            "o" if held.secondary(cx) && self.picks_files() => self.pick_files(false, cx),
            "v" if held.secondary(cx) && self.picks_files() => self.paste(cx),
            "o" if held.secondary(cx) && self.shows_bench() => self.pick_media(cx),
            "s" if held.secondary(cx) && self.shows_bench() => self.make(cx),
            "a" if held.secondary(cx) => {
                if let Some(selection) = &mut self.selection {
                    selection.pick_all();
                }
            }
            _ if held.modified() || !self.focus.is_focused(window) => return,
            "/" => self.focus_search(window, cx),
            "space" if self.cuts() => self.toggle_preview(cx),
            "i" if self.cuts() => self.cut_here(Grip::Start),
            "o" if self.cuts() => self.cut_here(Grip::End),
            "left" if self.cuts() => self.step_preview(-1.),
            "right" if self.cuts() => self.step_preview(1.),
            "home" if self.cuts() => self.go_to_grip(Grip::Start),
            "end" if self.cuts() => self.go_to_grip(Grip::End),
            "space" => self.toggle_play(cx),
            "down" | "pagedown" if shorts => self.turn_short(1, cx),
            "up" | "pageup" if shorts => self.turn_short(-1, cx),
            "left" if video => self.step(-film::STEP, cx),
            "right" if video => self.step(film::STEP, cx),
            "f" if video && self.is_wide() => self.full = !self.full,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub fn show_section(&mut self, section: Section) {
        self.section = section;
        self.selection = None;
    }

    /// Picks item `index` of `group`, or clears it when it was the picked one.
    pub fn pick(&mut self, group: &'static str, index: usize) {
        if self.picks.insert(group, index) == Some(index) && group.ends_with("-filter") {
            self.picks.remove(group);
        }
    }

    pub fn picked(&self, group: &'static str) -> Option<usize> {
        self.picks.get(group).copied()
    }

    pub fn is_on(&self, switch: &'static str) -> bool {
        self.switches.contains(switch)
    }

    pub fn toggle(&mut self, switch: &'static str) {
        if !self.switches.remove(switch) {
            self.switches.insert(switch);
        }
    }

    pub fn ask(&mut self, dialog: Dialog) {
        self.ask_about(dialog, Items::default());
    }

    /// Asks something about `items`.
    pub fn ask_about(&mut self, dialog: Dialog, items: Items) {
        self.dialog = Some(dialog);
        self.subject = items;
    }

    /// Asks for the name of a playlist, which is `name` until now.
    pub fn ask_name(
        &mut self,
        dialog: Dialog,
        items: Items,
        name: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name_input
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.ask_about(dialog, items);
        self.type_in(self.name_input.focus_handle(cx));
    }

    /// Gives the keyboard to `field` once the dialog it is in is open.
    pub fn type_in(&mut self, field: FocusHandle) {
        self.typing = Some(field);
    }

    /// What is typed as a name, unless it is blank.
    pub fn typed_name(&self, cx: &App) -> Option<SharedString> {
        let name = self.name_input.read(cx).value();
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_owned().into())
    }

    /// Gives a playlist the name that is typed.
    pub fn finish_name(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.typed_name(cx) else {
            return;
        };
        match self.dialog.take() {
            Some(Dialog::NewPlaylist { videos }) => {
                let items = std::mem::take(&mut self.subject);
                self.make_playlist(videos, name, &items);
            }
            Some(Dialog::RenamePlaylist(kept)) => self.rename_playlist(kept, name),
            other => self.dialog = other,
        }
        cx.notify();
    }

    /// Shows `message` at the bottom for a moment.
    pub fn say(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.say_for(Duration::from_secs(4), message, None, cx);
    }

    /// Shows `message` for this long, with a button if it leads somewhere.
    pub fn say_for(
        &mut self,
        long: Duration,
        message: impl Into<SharedString>,
        leads: Option<Lead>,
        cx: &mut Context<Self>,
    ) {
        self.message = Some(message.into());
        self.message_leads = leads;
        self.message_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(long).await;
            let _ = this.update(cx, |app, cx| {
                app.message = None;
                cx.notify();
            });
        }));
    }

    /// As [`Self::say`], with a button that opens the transfer `id`.
    pub fn say_of_transfer(
        &mut self,
        message: impl Into<SharedString>,
        id: u64,
        cx: &mut Context<Self>,
    ) {
        let leads = Some(Lead::Transfer(id));
        self.say_for(Duration::from_secs(4), message, leads, cx);
    }

    /// Whether the message that shows has a button that opens the transfer `id`.
    pub fn message_leads_to(&self, id: u64) -> bool {
        self.message.is_some() && self.message_leads == Some(Lead::Transfer(id))
    }

    #[cfg(feature = "capture")]
    pub fn scroll_all(&self, distance: Pixels) {
        self.ui.scroll_all(distance);
    }

    /// Opens `tab` with the pages that were open over it when it was left.
    pub fn go(&mut self, tab: Tab) {
        self.close_player();
        if self.tab != tab || self.shortcut {
            self.leave_tab();
            self.tab = tab;
            self.pages = self.left.remove(&tab).unwrap_or_default();
        }
        self.selection = None;
        self.searching = false;
    }

    /// Opens `tab` without any page over it.
    pub fn go_to_root(&mut self, tab: Tab) {
        self.go(tab);
        self.pages.clear();
    }

    /// Puts the tab's pages away. Those opened from the rail are found there again.
    fn leave_tab(&mut self) {
        let pages = std::mem::take(&mut self.pages);
        if !std::mem::take(&mut self.shortcut) {
            self.left.insert(self.tab, pages);
        }
    }

    /// The room for the rail and the page, which the queue may take some of.
    fn rail_room(&self, width: f32) -> f32 {
        width - if self.queue_open { SIDE_PANE } else { 0. }
    }

    /// Whether the rail is open by itself. It makes room for the video and for the queue.
    fn has_open_rail(&self, width: f32) -> bool {
        width >= LARGE && self.rail_room(width) >= RAIL_FROM && !self.shows_video()
    }

    /// Whether the page is still wide enough beside an open rail, so that it can be opened.
    fn fits_open_rail(&self, width: f32) -> bool {
        self.rail_room(width) >= EXPANDED
    }

    /// Whether the rail shows its labels beside its icons.
    fn rail_open(&self, width: f32) -> bool {
        if self.has_open_rail(width) {
            !self.rail_closed
        } else {
            self.rail_opened && self.fits_open_rail(width)
        }
    }

    fn toggle_rail(&mut self) {
        if self.has_open_rail(self.width) {
            self.rail_closed = !self.rail_closed;
        } else {
            self.rail_opened = !self.rail_opened;
        }
    }

    /// Whether a video or a Short is the page.
    fn shows_video(&self) -> bool {
        self.player_open && self.has_film()
    }

    /// The rail of a wide window, beside the page.
    fn rail(&self, width: f32, ui: &Ui, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let open = self.rail_open(width);
        let page = self.pages.last();
        let bar_width = motion::token_value(
            "rail-width",
            if open { RAIL_OPEN_WIDTH } else { RAIL_WIDTH },
            MotionToken::FastSpatial,
            window,
            cx,
        )
        // The spring swings past the end, which would shake the icons.
        .max(RAIL_WIDTH);
        let channels = &self.subscriptions.channels;
        rail(&ui.beside(), self.tab, page, channels, open, bar_width)
    }

    fn page(&mut self, ui: &Ui, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let page = match self.pages.last() {
            Some(Page::Subscriptions) => screens::subscriptions::page(self, ui, cx),
            Some(Page::Channel(channel)) => screens::channel::page(self, ui, channel),
            Some(Page::Collection(list)) => screens::collection::music(self, ui, list),
            Some(Page::VideoPlaylist(list)) => screens::collection::videos(self, ui, list),
            Some(Page::Artist(artist)) => screens::artist::page(self, ui, artist),
            Some(Page::Playlists) => screens::library::all_playlists(self, ui),
            Some(Page::Saved) => screens::library::all_saved(self, ui),
            Some(Page::Kept(kept)) => screens::kept::page(self, ui, *kept),
            Some(Page::Transfer) => screens::transfer::page(self, ui),
            Some(Page::PickedFiles) => screens::transfer::picked(self, ui),
            Some(Page::Moving(id)) => screens::transfer::moving(self, ui, *id),
            Some(Page::Bench(_)) => screens::bench::page(self, ui, window, cx),
            None => {
                let mut bar = |title: &'static str| {
                    let switcher = section_switcher(ui, self.section, window, cx);
                    page_bar(ui, title, Some(switcher), None)
                };
                match self.tab {
                    Tab::Home => under_bar(bar(texts::tab_home()), screens::home::page(self, ui)),
                    Tab::Search => screens::search::page(self, ui, window, cx),
                    Tab::Library => {
                        under_bar(bar(texts::tab_library()), screens::library::page(self, ui))
                    }
                    Tab::Tools => screens::tools::page(ui),
                    Tab::Settings => screens::settings::page(self, ui),
                }
            }
        };
        div()
            .size_full()
            .relative()
            .child(page)
            .children(self.refreshing.as_ref().map(|_| {
                let refreshing =
                    LoadingIndicator::new("refreshing", texts::refreshing()).contained(true);
                row()
                    .absolute()
                    .top(rem(PAGE_BAR + ITEM_GAP))
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(refreshing)
            }))
            .children(self.selection.as_ref().map(|selection| {
                let more = self.open_menu == Some("selected-more");
                row()
                    .absolute()
                    // Under what is selected from rather than over it.
                    .bottom(rem(if ui.has_mini { MINI_PLAYER_AREA } else { 16. }))
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(selection_toolbar(
                        ui,
                        selection,
                        more,
                        self.feeds.has_more_than(selection.items()),
                    ))
            }))
    }

    /// The page, or the open player in its place, which rises into it.
    fn main_pane(&mut self, ui: &Ui, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let target = if self.player_open { 1. } else { 0. };
        let shown =
            motion::token_value("player-page", target, MotionToken::FastEffects, window, cx)
                .clamp(0., 1.);
        let Some(player) = self.player.filter(|_| self.player_open) else {
            return self.page(ui, window, cx);
        };
        let player = match player {
            Player::Music => screens::music_player::now_playing(self, ui),
            Player::Video => screens::video_player::watch(self, ui),
            Player::Shorts => screens::video_player::shorts_page(self, ui, window, cx),
        };
        div().size_full().relative().child(
            div()
                .absolute()
                .left_0()
                .size_full()
                .top(rem((1. - shown) * 24.))
                .opacity(shown)
                .child(player),
        )
    }

    /// Has the window cover the screen while the video does, and the pointer out of its way.
    fn fit_screen(&mut self, window: &Window) {
        if self.full != self.full_screen {
            self.full_screen = self.full;
            window.toggle_fullscreen();
        }
        let alone = self.full && !screens::video_player::has_controls(self);
        if self.services.plays && alone != self.pointer_hidden {
            self.pointer_hidden = alone;
            system::show_pointer(!alone);
        }
    }

    /// The window's own bar on a wide window: the navigation's button, the way back, and refreshing
    /// at its start, and the search in its middle.
    fn top_bar(&self, ui: &Ui, width: f32, cx: &App) -> Div {
        /// The window's own buttons, and the bar's padding before them.
        const CAPTION: f32 = 162.;
        let rail_open = self.rail_open(width);
        let (symbol, label) = if rail_open {
            ("menu_open", texts::navigation_collapse())
        } else {
            ("menu", texts::navigation_expand())
        };
        let menu = IconButton::new("menu", icon(symbol), label)
            .on_click(ui.act(|app, _, _| app.toggle_rail()));
        let menu = self.fits_open_rail(width).then(|| tip(menu, "menu", label));
        let back = IconButton::new("back", icon("arrow_back"), texts::back())
            .disabled(!self.can_go_back())
            .on_click(ui.act(|app, window, cx| app.step_back(window, cx)));
        let start = row()
            .flex_1()
            .min_w_0()
            // The first of them over the rail's icons.
            .pl(rem(12.))
            .gap(rem(8.))
            .when(width >= EXPANDED, |start| {
                start
                    .child(logo().size(rem(24.)).flex_shrink_0())
                    .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, "Some").mr(rem(8.)))
            })
            .children(menu.map(|menu| title_bar_control(div()).child(menu)))
            .child(title_bar_control(div()).child(tip(back, "back", texts::back())))
            .child(title_bar_control(div()).child(self.refresh_button(ui)));
        let field = (width * 0.4).clamp(200., 520.);
        row()
            .size_full()
            .gap(rem(8.))
            .child(start)
            .child(screens::search::bar(self, ui, field, cx))
            // As much as at the start, so that the search is in the window's middle.
            .child(div().flex_1().mr(rem(-CAPTION)))
    }

    /// Refreshes the page, as F5 does.
    fn refresh_button(&self, ui: &Ui) -> impl IntoElement {
        let button = IconButton::new("refresh", icon("refresh"), texts::refresh())
            .disabled(!self.can_refresh())
            .on_click(ui.act(|app, _, cx| app.refresh(cx)));
        let button = div().debug_selector(|| "refresh".into()).child(button);
        tip(button, "refresh", format!("{} (F5)", texts::refresh()))
    }

    /// The full-window player of a phone's layout, sliding up as it opens and down as it closes,
    /// and whether it hides all that is under it. A wide window has only a video as large.
    fn player_layer(
        &mut self,
        width: f32,
        height: f32,
        ui: &Ui,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<Div>, bool) {
        if ui.wide {
            let ui = ui.sized(width, height);
            let video = self.full.then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .child(screens::video_player::full(self, &ui))
            });
            return (video, self.full);
        }
        let shown = if self.player_open { 1. } else { 0. };
        let shown = motion::token_value(
            "player-shown",
            shown,
            MotionToken::DefaultSpatial,
            window,
            cx,
        );
        let covers = self.player_open && shown > 0.999;
        let Some(player) = self.player.filter(|_| self.player_open || shown > 0.01) else {
            return (None, false);
        };
        let ui = ui.sized(width, height);
        let content = match player {
            Player::Music => screens::music_player::player(self, &ui, window, cx),
            Player::Video => screens::video_player::player(self, &ui),
            Player::Shorts => screens::video_player::shorts(self, &ui, window, cx),
        };
        let layer = div()
            .absolute()
            .left_0()
            .w_full()
            .h_full()
            .top(rem((1. - shown) * height))
            .occlude()
            .child(content);
        (Some(layer), covers)
    }
}

/// Covers the pane's square corners with the window's colour. GPUI clips content to rectangles
/// only, so what scrolls past would show in the corners otherwise.
fn pane_corners() -> impl IntoElement {
    let ink = color(WINDOW);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let radius = px(CONTAINER_CORNER);
            // How far a cubic's handles reach to follow a quarter of a circle.
            let handle = radius * 0.447_7;
            let corners = [
                (bounds.origin, 1., 1.),
                (bounds.top_right(), -1., 1.),
                (bounds.bottom_left(), 1., -1.),
                (bounds.bottom_right(), -1., -1.),
            ];
            for (corner, side, down) in corners {
                let at = |x: Pixels, y: Pixels| point(corner.x + x * side, corner.y + y * down);
                let mut path = PathBuilder::fill();
                path.move_to(at(px(0.), px(0.)));
                path.line_to(at(radius, px(0.)));
                path.cubic_bezier_to(at(px(0.), radius), at(handle, px(0.)), at(px(0.), handle));
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// A rounded part of the window that a page fills.
fn pane(content: impl IntoElement, rounded: bool) -> Div {
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .when(rounded, |pane| pane.rounded(rem(CONTAINER_CORNER)))
        .bg(color(ColorRole::SURFACE))
        .child(content)
        .when(rounded, |pane| pane.child(pane_corners()))
}

impl Render for SomeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply(self.settings.theme, window, cx);
        self.follow_device(window, cx);
        self.follow_bench(window, cx);

        let width = design_width(window);
        // In dp too, which are larger where Windows makes text larger.
        let height = window.viewport_size().height / rem(1.).to_pixels(window.rem_size());
        self.width = width;
        self.fit_queue();
        if !self.shows_video() {
            self.film.hide();
        }
        self.fit_screen(window);
        let wide = self.is_wide();
        let bar = if wide { TOP_BAR } else { TITLE_BAR };
        // A video has its controls on it.
        let has_bar = wide && self.player.is_some() && !self.shows_video();
        let foot = if has_bar {
            PLAYER_BAR
        } else if wide {
            PANE_GAP
        } else {
            0.
        };
        if self.has_open_rail(width) || !self.fits_open_rail(width) {
            // It was only for a window of that size.
            self.rail_opened = false;
        }
        let rail_width = match self.rail_open(width) {
            _ if !wide => 0.,
            true => RAIL_OPEN_WIDTH,
            false => RAIL_WIDTH,
        };
        let edge = if wide { PANE_GAP } else { 0. };
        let queue = wide && self.queue_open && !self.shows_video();
        // Beside the page, or over its end.
        let docked = self.queue_place == QueuePlace::Docked;
        let side = if queue && docked {
            SIDE_PANE + PANE_GAP
        } else {
            0.
        };

        if self.dialog != Some(Dialog::Recognition) {
            // Nobody waits for the song any more.
            self.recognizing = None;
        }

        if !matches!(self.dialog, Some(Dialog::AddFiles | Dialog::WriteText(_))) {
            // Nothing is picked for it any more.
            self.transfers.waiting = None;
        }

        let mut ui = self.ui.sized(width, height);
        ui.wide = wide;
        ui.has_mini = !wide && self.player.is_some();
        let menu = self.open_menu.is_some() || ui.has_open_menu(cx);
        // The queue of a narrower window lies over the page.
        let pointer = window.mouse_position().x / window.viewport_size().width * width;
        let under_queue = queue && !docked && pointer > width - SIDE_PANE - PANE_GAP - FLOATING_GAP;
        let asked = self.dialog.is_some() || self.is_addressed();
        ui.quiet = asked || menu || self.searching || under_queue;
        if !cx.has_active_drag() && !cfg!(feature = "capture") {
            // They were dropped, or taken out of the window again.
            self.dragged = None;
        }
        ui.dragged = self.dragged.clone();
        ui.has_update = self.news().is_some();
        ui.playing = self.playing_song().map(|id| id.to_owned().into());
        ui.selection = self.selection.clone().map(Rc::new);
        ui.library = self.library.clone();
        ui.downloads = self.downloads.running.clone();
        ui.spot = self.spot();
        ui.window = window.viewport_size();
        let page_ui = ui.sized(width - rail_width - edge - side, height - bar - foot);
        if wide
            && self.panel == Some(Panel::Chapters)
            && screens::video_player::fits_chapters(self, page_ui.width)
        {
            // They were opened over the video, which has room for them at its side now.
            self.panel = None;
            self.chapters_closed = false;
        }

        let (player, covers) = self.player_layer(width, height, &ui, window, cx);
        let panes = (!covers).then(|| {
            let page = if wide {
                self.main_pane(&page_ui, window, cx)
            } else {
                self.page(&page_ui, window, cx)
            };
            let rail = wide.then(|| self.rail(width, &ui, window, cx));
            let mini = ui
                .has_mini
                .then(|| screens::music_player::mini(self, &page_ui));
            let queue = queue.then(|| {
                let ui = ui.sized(SIDE_PANE, page_ui.height);
                let queue = screens::music_player::queue_pane(self, &ui.beside());
                if docked {
                    let pane = pane(queue, true);
                    div().w(rem(SIDE_PANE)).h_full().flex_shrink_0().child(pane)
                } else {
                    div()
                        .absolute()
                        .top(rem(FLOATING_GAP))
                        .bottom(rem(FLOATING_GAP))
                        .right(rem(PANE_GAP + FLOATING_GAP))
                        .w(rem(SIDE_PANE))
                        .occlude()
                        // Ends what scrolls before the round corners.
                        .pb(rem(12.))
                        .rounded(rem(CONTAINER_CORNER))
                        .shadow_lg()
                        .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
                        .child(queue)
                }
            });
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .gap(rem(if docked { PANE_GAP } else { 0. }))
                .pr(rem(edge))
                .children(rail)
                .child(div().flex_1().min_w_0().h_full().child(pane(
                    div().size_full().children([page]).children(mini),
                    wide,
                )))
                .children(queue)
        });
        self.load_feeds(cx);
        self.look_nearby();
        self.look_synced();
        self.watch_subscriptions(cx);
        // After the page, which says what there is to refresh.
        let top = (wide && !covers).then(|| self.top_bar(&ui, width, cx));
        let player_bar = (has_bar && !covers).then(|| screens::music_player::bar(self, &ui));

        // A video over the whole screen has no window's buttons over it, but its own.
        let has_title_bar = !(wide && covers);
        let title_bar = TitleBar::new(
            "title-bar",
            px(bar),
            CaptionLabels {
                minimize: texts::window_minimize().into(),
                maximize: texts::window_maximize().into(),
                restore: texts::window_restore().into(),
                close: texts::close().into(),
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .text_color(color(ColorRole::ON_SURFACE))
        .children(top)
        .when(!wide && !self.player_open, |title| {
            let back = (!self.pages.is_empty()).then(|| {
                let back = IconButton::new("back", icon("arrow_back"), texts::back())
                    .on_click(ui.act(|app, window, cx| app.step_back(window, cx)));
                title_bar_control(div())
                    .ml(rem(-12.))
                    .child(tip(back, "back", texts::back()))
            });
            title.child(
                row()
                    .h_full()
                    .gap(rem(8.))
                    .children(back)
                    .child(logo().size(rem(20.)))
                    .child(text(TypeRole::LabelLarge, ColorRole::ON_SURFACE, "Some"))
                    .child(title_bar_control(div()).child(self.refresh_button(&ui))),
            )
        });
        // Over the video player's black the window's own colours don't read. A phone
        // layout's panel lies under the buttons in those colours.
        let over_video = self.shows_video() && !wide && self.panel.is_none();
        let title_bar = if over_video {
            theme::over_video("title-bar-colors", title_bar).into_any_element()
        } else {
            title_bar.into_any_element()
        };

        // For the whole window, whatever the pointer is over.
        let app = cx.weak_entity();
        let mouse_back = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && event.button == MouseButton::Navigate(NavigationDirection::Back)
                    {
                        let _ = app.update(cx, |app, cx| app.step_back(window, cx));
                    }
                });
            },
        )
        .absolute();

        if let Some(field) = self.typing.take() {
            // After the dialog, which takes the keyboard as it opens.
            window.defer(cx, move |window, cx| {
                window.defer(cx, move |window, cx| window.focus(&field, cx));
            });
        }
        type_role(div(), TypeRole::BodyMedium)
            .relative()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                app.press_key(&event.keystroke, window, cx);
            }))
            .on_drag_move(
                cx.listener(|app, dragged: &DragMoveEvent<ExternalPaths>, window, cx| {
                    if app.dragged.is_none() {
                        app.dragged = Some(Rc::new(dragged.drag(cx).clone()));
                        cx.notify();
                    }
                    // Nothing is under the pointer for GPUI after a key was pressed, until the mouse moves.
                    // Files that are dragged over the window don't count as that by themselves.
                    if window.last_input_was_keyboard() {
                        let moved = dragged.event.clone();
                        window.defer(cx, move |window, cx| {
                            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
                        });
                    }
                }),
            )
            .bg(color(WINDOW))
            .text_color(color(ColorRole::ON_SURFACE))
            .child(mouse_back)
            .child(
                column()
                    .size_full()
                    .pt(rem(bar))
                    .children(panes)
                    .children(player_bar)
                    .when(wide && foot == PANE_GAP, |body| body.pb(rem(PANE_GAP)))
                    .when(!wide, |body| {
                        body.child(
                            NavigationBar::new("bar", texts::navigation())
                                .items(Tab::ALL.map(|(tab, ..)| nav_item(&ui, tab)))
                                .selected(nav_item(&ui, self.tab).value().clone())
                                .on_change(ui.on(|app, key: &SharedString, window, cx| {
                                    if let Some((tab, ..)) = Tab::ALL
                                        .into_iter()
                                        .find(|(_, tab, ..)| *tab == key.as_ref())
                                    {
                                        app.press_tab(tab, window, cx);
                                    }
                                })),
                        )
                    }),
            )
            .children(player)
            .child(screens::video_player::panel(self, &ui))
            .child(screens::dialogs::dialog(self, &ui, cx))
            .child(screens::sync::dialog(self, &ui))
            // Over all of it, as somebody waits for the answer.
            .child(screens::transfer::addressed(self, &ui))
            // A press outside an open menu closes it, and shouldn't open what lies there too.
            .when(menu, |root| {
                root.child(div().absolute().inset_0().occlude())
            })
            .children(self.message.clone().map(|message| {
                let toolbar = match self.selection {
                    Some(_) => SELECTION_TOOLBAR + ITEM_GAP,
                    None => 0.,
                };
                let bottom = if wide { foot + 16. } else { MINI_PLAYER_AREA };
                let snackbar = Snackbar::new("message", message);
                let snackbar = match self.message_leads.clone() {
                    Some(Lead::Transfer(id)) => {
                        let open = ui.act(move |app, _, cx| {
                            app.open_transfer(id, cx);
                            app.message = None;
                        });
                        snackbar.action(texts::transfer_show(), open)
                    }
                    Some(Lead::Page(address)) => {
                        let open = ui.act(move |app, _, cx| {
                            cx.open_url(&address);
                            app.message = None;
                        });
                        snackbar.action(texts::update_open(), open)
                    }
                    None => snackbar,
                };
                row()
                    .absolute()
                    .bottom(rem(bottom + toolbar))
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(snackbar)
            }))
            .children(has_title_bar.then_some(title_bar))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::microphone::Failure;
    use crate::recognition::{Match, Recognition};
    use crate::sample;
    use crate::updates;
    use crate::views::{Order, Sort};
    use core::prelude::v1::test;
    use some_core::music::{Link, Watch};

    /// The app in a window with an open rail.
    fn open(cx: &mut TestAppContext) -> (Entity<SomeApp>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme::init(theme::Mode::Dark, cx);
            cx.set_reduce_motion(true);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        cx.simulate_resize(size(px(1280.), px(840.)));
        app.update(cx, |app, cx| {
            app.searches = sample::searches();
            sample::subscribe(app, cx);
            sample::keep(app);
        });
        cx.run_until_parked();
        (app, cx)
    }

    /// Clicks the middle of the [`tap`] with this id, or its left end where buttons lie on it.
    fn click(cx: &mut VisualTestContext, id: &'static str) {
        let bounds = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} is on screen"));
        let x = bounds.left() + bounds.size.width.min(px(100.)) / 2.;
        cx.simulate_click(point(x, bounds.center().y), Modifiers::default());
        cx.run_until_parked();
    }

    /// Plays made-up songs, one after the other.
    fn play(app: &Entity<SomeApp>, cx: &mut VisualTestContext) {
        app.update(cx, |app, cx| {
            app.play_songs(&sample::songs(20), 0, None, cx);
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn nothing_plays_until_something_is_picked(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        assert!(cx.debug_bounds("mini-player").is_none());
        play(&app, cx);
        assert!(cx.debug_bounds("mini-player").is_some());
    }

    #[gpui_kit::test]
    fn a_song_youtube_refuses_is_waited_for(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let mut songs = sample::songs(3).to_vec();
        if let Media::Song(song) = &mut songs[0] {
            song.id = sample::REFUSED.into();
        }
        app.update(cx, |app, cx| app.play_songs(&songs, 0, None, cx));
        cx.run_until_parked();
        // The songs after it would be refused as well.
        app.read_with(cx, |app, _| {
            assert_eq!(app.playing_song(), Some(sample::REFUSED));
            assert!(app.playing && app.message.is_none());
        });
        for _ in 0..80 {
            if app.read_with(cx, |app, _| app.playing) {
                cx.executor().advance_clock(Duration::from_secs(1));
                cx.run_until_parked();
            }
        }
        app.read_with(cx, |app, _| {
            assert_eq!(app.playing_song(), Some(sample::REFUSED));
            assert!(!app.playing);
            assert_eq!(app.message.as_deref(), Some(texts::track_refused()));
        });
    }

    #[gpui_kit::test]
    fn a_new_version_is_told_of_once(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let hear = |pressed, cx: &mut VisualTestContext| {
            app.update(cx, |app, cx| {
                app.message = None;
                app.hear(Ok(Some(sample::an_update())), pressed, cx);
            });
            cx.run_until_parked();
            app.read_with(cx, |app, _| app.message.is_some())
        };
        // Not over what is watched, but after it.
        app.update(cx, |app, _| app.player_open = true);
        assert!(!hear(false, cx));
        app.update(cx, |app, _| app.player_open = false);
        assert!(hear(false, cx));
        assert!(!hear(false, cx));

        app.update(cx, |app, cx| {
            app.tab = Tab::Settings;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("update").is_some());
        // Closing its card leaves it at the version.
        app.update(cx, |app, cx| {
            app.close_news();
            assert!(app.news().is_none() && app.updates.found().is_some());
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("update").is_none());
        assert!(!hear(true, cx));
        app.read_with(cx, |app, _| assert!(app.news().is_none()));
    }

    #[gpui_kit::test]
    fn who_wants_no_news_only_hears_when_asking(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.set_updates(false, cx);
            app.hear(Err(some_core::Error::Status(403)), true, cx);
            assert_eq!(app.updates.look, updates::Look::Failed);
            app.hear(Ok(Some(sample::an_update())), true, cx);
            assert_eq!(app.updates.look, updates::Look::Done);
            assert!(app.updates.found().is_some());
            assert!(app.news().is_none() && app.message.is_none());
        });
    }

    #[gpui_kit::test]
    fn an_empty_page_says_so_in_its_middle(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let mut fills = |change: fn(&mut SomeApp), top: f32| {
            app.update(cx, |app, cx| {
                change(app);
                cx.notify();
            });
            cx.run_until_parked();
            let bounds = cx.debug_bounds("empty-state").expect("it is on screen");
            let unit = cx.update(|window, _| window.rem_size());
            let top = rem(top).to_pixels(unit);
            // Over the window's margin and the foot of what scrolls.
            let end = px(840.) - rem(PANE_GAP + 24.).to_pixels(unit);
            assert!((bounds.top() - top).abs() <= px(1.), "{bounds:?}");
            assert!((bounds.bottom() - end).abs() <= px(1.), "{bounds:?}");
        };
        // The search, a page under a bar, and a list beside what it is of.
        fills(|app| app.tab = Tab::Search, TOP_BAR);
        fills(
            |app| {
                app.library = Rc::default();
                app.open(Page::Saved);
            },
            TOP_BAR + PAGE_BAR,
        );
        fills(|app| app.open(Page::Kept(Kept::LikedSongs)), TOP_BAR + 24.);
    }

    #[gpui_kit::test]
    fn a_song_brings_songs_like_it(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| app.play_song(sample::a_song(3), cx));
        cx.run_until_parked();
        let queue = |app: &Entity<SomeApp>, cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| {
                let queue = &app.deck.queue;
                let song = app.playing_song().unwrap_or_default().to_owned();
                (song, queue.at(), queue.len())
            })
        };
        assert_eq!(queue(&app, cx), ("song-3".into(), 0, 20));
        app.update(cx, |app, cx| app.skip(true, cx));
        assert_eq!(queue(&app, cx), ("song-0".into(), 1, 20));
        // Back to the start of a song that has played for a while, and then to the one before.
        app.update(cx, |app, cx| {
            app.seek_song(20., cx);
            app.skip(false, cx);
            assert_eq!(app.deck.time(), 0.);
        });
        assert_eq!(queue(&app, cx).1, 1);
        app.update(cx, |app, cx| app.skip(false, cx));
        assert_eq!(queue(&app, cx).1, 0);
    }

    #[gpui_kit::test]
    fn an_album_plays_and_joins_the_queue(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let album = Media::Music(sample::a_collection(1));
        app.update(cx, |app, cx| app.play_list(&album, false, cx));
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            assert_eq!(
                (app.playing_song(), app.deck.queue.len()),
                (Some("song-0"), 24)
            );
            app.act(Action::Next, Items::new(vec![album]), cx);
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!((app.deck.queue.at(), app.deck.queue.len()), (0, 48));
        });
    }

    #[gpui_kit::test]
    fn a_playlist_plays_to_its_end(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let playlist = Media::Videos(sample::a_playlist(1));
        for shuffle in [false, true] {
            app.update(cx, |app, cx| app.play_list(&playlist, shuffle, cx));
            cx.run_until_parked();
            app.update(cx, |app, cx| {
                assert_eq!((app.player, app.film.rest.len()), (Some(Player::Video), 23));
                assert!(shuffle || app.film.video.id == "video-0");
                // Another video takes the place of all of it.
                app.play_video(sample::a_video(1), cx);
                assert!(app.film.rest.is_empty());
            });
        }
    }

    #[gpui_kit::test]
    fn a_channel_opens_with_its_first_list(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let open = |tab: Option<youtube::Tab>, cx: &mut VisualTestContext| {
            app.update(cx, |app, cx| {
                match tab {
                    None => app.open(Page::Channel(sample::a_channel(1))),
                    Some(tab) => _ = app.channel_tabs.insert("channel-1".into(), tab),
                }
                cx.notify();
            });
            cx.run_until_parked();
        };
        open(None, cx);
        assert!(cx.debug_bounds("channel-video-0").is_some());
        open(Some(youtube::Tab::Shorts), cx);
        assert!(cx.debug_bounds("channel-video-0").is_none());
        assert!(cx.debug_bounds("channel-short-0").is_some());
        // Not where it was left.
        app.update(cx, |app, _| app.back());
        open(None, cx);
        assert!(cx.debug_bounds("channel-video-0").is_some());
    }

    #[gpui_kit::test]
    fn a_video_pauses_the_music(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        play(&app, cx);
        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(1), cx);
            assert_eq!(app.playing_song(), None);
            assert_eq!(app.deck.queue.len(), 20, "what was queued stays");
            app.go_to_song(2, cx);
            assert_eq!(app.playing_song(), Some("song-2"));
            assert!(!app.has_film());
        });
    }

    #[gpui_kit::test]
    fn the_mini_player_opens_the_player(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        play(&app, cx);
        click(cx, "mini-player");
        assert!(app.read_with(cx, |app, _| app.player_open
            && app.player == Some(Player::Music)));
    }

    #[gpui_kit::test]
    fn its_play_button_does_not(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        play(&app, cx);
        click(cx, "mini-play");
        app.read_with(cx, |app, _| {
            assert!(!app.playing, "the button pauses");
            assert!(!app.player_open, "and the bar under it isn't pressed");
        });
    }

    #[gpui_kit::test]
    fn the_rail_follows_the_size_of_the_window(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        // In dp, of which a test's window has fewer than pixels.
        let scale = 1280. / app.read_with(cx, |app, _| app.width);
        let rail = |width: f32, cx: &mut VisualTestContext| {
            cx.simulate_resize(size(px(width * scale), px(840.)));
            for _ in 0..60 {
                cx.executor().advance_clock(Duration::from_millis(16));
                app.update(cx, |_, cx| cx.notify());
                cx.run_until_parked();
            }
            let rail = cx.debug_bounds("rail").expect("the rail");
            (f32::from(rail.size.width) / scale).round()
        };
        let toggle = |cx: &mut VisualTestContext| {
            app.update(cx, |app, cx| {
                app.toggle_rail();
                cx.notify();
            });
            cx.run_until_parked();
        };
        assert_eq!(rail(1280., cx), RAIL_OPEN_WIDTH);
        assert_eq!(rail(1100., cx), RAIL_WIDTH);
        assert_eq!(rail(1280., cx), RAIL_OPEN_WIDTH);
        // Opened where it isn't by itself, it lasts until the window is another one.
        rail(1100., cx);
        toggle(cx);
        assert_eq!(rail(1000., cx), RAIL_OPEN_WIDTH);
        assert_eq!(rail(800., cx), RAIL_WIDTH);
        assert_eq!(rail(1100., cx), RAIL_WIDTH);
        toggle(cx);
        assert_eq!(rail(1280., cx), RAIL_OPEN_WIDTH);
        assert_eq!(rail(1100., cx), RAIL_WIDTH);
        // Closed where there is room for it, it stays closed.
        rail(1280., cx);
        toggle(cx);
        rail(700., cx);
        assert_eq!(rail(1280., cx), RAIL_WIDTH);
    }

    #[gpui_kit::test]
    fn cards_under_the_queue_ignore_the_pointer(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.simulate_resize(size(px(760.), px(840.)));
        cx.run_until_parked();
        let mut buttons = |x: f32, queue: bool| {
            app.update(cx, |app, cx| {
                app.section = Section::Music;
                app.queue_open = queue;
                cx.notify();
            });
            cx.simulate_mouse_move(point(px(x), px(260.)), None, Modifiers::default());
            app.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            (0..12_usize).any(|index| {
                let id = ElementId::from(("music-shelf-0", index));
                cx.debug_bounds(format!("{id}-buttons").leak()).is_some()
            })
        };
        assert!(buttons(700., false), "a row at the end");
        assert!(!buttons(700., true), "under the queue");
        assert!(buttons(200., true), "a row at the start");
    }

    #[gpui_kit::test]
    fn a_narrow_windows_card_opens_its_video_and_its_channel(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| app.remove_subscriptions(cx));
        // Into the phone's layout, out of it, and back.
        for width in [500., 1000., 500.] {
            cx.simulate_resize(size(px(width), px(1000.)));
            cx.run_until_parked();
        }
        let item = ElementId::from(("live", 0_usize));
        let channel = ElementId::from((item.clone(), "channel"));
        click(cx, channel.to_string().leak());
        app.update(cx, |app, cx| {
            assert_eq!(app.pages, [Page::Channel(sample::a_channel(0))]);
            assert!(!app.player_open, "the card under it isn't pressed");
            app.pages.clear();
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, item.to_string().leak());
        app.read_with(cx, |app, _| {
            assert!(app.pages.is_empty());
            assert!(app.player_open && app.player == Some(Player::Video));
        });
    }

    #[gpui_kit::test]
    fn the_switcher_shows_music(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        click(cx, "music_note");
        assert_eq!(app.read_with(cx, |app, _| app.section), Section::Music);
    }

    #[gpui_kit::test]
    fn a_channel_in_the_strip_opens_its_page(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        click(cx, "strip-0");
        // The one that uploaded last.
        assert_eq!(
            app.read_with(cx, |app, _| app.pages.clone()),
            [Page::Channel(sample::a_channel(3))]
        );
    }

    #[gpui_kit::test]
    fn a_channel_is_followed_from_its_page_until_the_dialog_agrees(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let last = |app: &SomeApp| {
            let videos = &app.subscriptions.videos;
            let by_it = |item: &&Media| item.channel().unwrap().name == "Example Channel";
            (app.subscriptions.len(), videos.iter().filter(by_it).count())
        };
        let before = app.read_with(cx, |app, _| last(app));
        app.update(cx, |app, cx| {
            app.open(Page::Channel(sample::a_channel(0)));
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "subscribe");
        assert_eq!(
            app.read_with(cx, |app, _| (last(app), app.dialog)),
            (before, Some(Dialog::Unsubscribe))
        );
        app.update(cx, |app, cx| {
            app.dialog = None;
            app.unsubscribe(&app.subject.clone(), cx);
        });
        cx.run_until_parked();
        assert_eq!(
            app.read_with(cx, |app, _| last(app)),
            (before.0 - 1, before.1 - 1)
        );
        click(cx, "subscribe");
        assert_eq!(app.read_with(cx, |app, _| last(app)), before);
    }

    #[gpui_kit::test]
    fn the_open_tab_goes_to_its_top_and_then_refreshes(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let press = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                app.update(cx, |app, cx| {
                    app.press_tab(Tab::Home, window, cx);
                    cx.notify();
                })
            });
            app.read_with(cx, |app, _| app.refreshing.is_some())
        };
        app.update(cx, |app, cx| {
            let page = app.ui.scroll("home-video").handle;
            page.set_offset(point(px(0.), px(-50.)));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(!press(cx), "it scrolls");
        cx.run_until_parked();
        assert!(app.read_with(cx, |app, _| app.ui.is_at_top()));
        assert!(press(cx));
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        app.read_with(cx, |app, _| assert!(app.refreshing.is_none()));
        cx.simulate_keystrokes("f5");
        app.read_with(cx, |app, _| assert!(app.refreshing.is_some()));
    }

    #[gpui_kit::test]
    fn the_button_refreshes_what_can_be(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        for page in [None, Some(Page::Subscriptions)] {
            app.update(cx, |app, cx| {
                app.pages = page.into_iter().collect();
                cx.notify();
            });
            cx.run_until_parked();
            click(cx, "refresh");
            assert!(app.read_with(cx, |app, _| app.refreshing.is_some()));
            click(cx, "refresh");
            cx.executor().advance_clock(Duration::from_secs(2));
            cx.run_until_parked();
            assert!(app.read_with(cx, |app, _| app.can_refresh()));
        }
        app.update(cx, |app, cx| {
            app.go(Tab::Settings);
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "refresh");
        app.read_with(cx, |app, _| {
            assert!(!app.can_refresh() && app.refreshing.is_none());
        });
    }

    #[gpui_kit::test]
    fn the_page_of_subscriptions_finds_and_sorts_them(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, cx| {
            app.update(cx, |app, cx| {
                app.open(Page::Subscriptions);
                app.pick("channel-sort", 1);
                let search = app.channel_search.clone();
                search.update(cx, |search, cx| search.set_value("tech ", window, cx));
                cx.notify();
            })
        });
        cx.run_until_parked();
        // Two of the channels are called so.
        assert!(cx.debug_bounds("subscription-1").is_some());
        assert!(cx.debug_bounds("subscription-2").is_none());
        click(cx, "subscription-0");
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages.last().unwrap().name(), "Example Tech");
        });
    }

    #[gpui_kit::test]
    fn a_past_search_shows_its_results(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, _| window.activate_window());
        app.update(cx, |app, cx| {
            app.open(Page::Channel(sample::a_channel(0)));
            cx.notify();
        });
        cx.run_until_parked();
        // The middle of the field, in the window's bar.
        cx.simulate_click(point(px(600.), px(28.)), Modifiers::default());
        cx.run_until_parked();
        assert!(app.read_with(cx, |app, _| app.searching));
        click(cx, "search-0");
        app.read_with(cx, |app, _| {
            assert!(app.query.is_some());
            assert!(!app.searching, "the open search makes way for them");
            assert!(app.tab == Tab::Search && app.pages.is_empty());
        });
    }

    #[gpui_kit::test]
    fn an_open_search_shows_a_list_only_with_something_in_it(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, _| window.activate_window());
        app.update(cx, |app, _| app.searches.clear());
        let field = point(px(600.), px(28.));
        cx.simulate_click(field, Modifiers::default());
        cx.run_until_parked();
        assert!(app.read_with(cx, |app, _| app.searching));
        assert!(cx.debug_bounds("searches").is_none());
        // It closes like one with a list.
        cx.simulate_click(point(px(600.), px(90.)), Modifiers::default());
        cx.run_until_parked();
        assert!(!app.read_with(cx, |app, _| app.searching));
        cx.simulate_click(field, Modifiers::default());
        cx.simulate_input("words");
        cx.executor().advance_clock(SUGGEST_AFTER);
        cx.run_until_parked();
        assert!(cx.debug_bounds("searches").is_some(), "suggestions");
        cx.simulate_keystrokes("escape");
        app.update(cx, |app, _| app.searches = sample::searches());
        cx.simulate_click(field, Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("searches").is_some(), "past searches");
    }

    #[gpui_kit::test]
    fn a_video_has_the_screen_for_itself(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, _| window.activate_window());
        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(1), cx);
            cx.notify();
        });
        cx.run_until_parked();
        let covers = |cx: &mut VisualTestContext| cx.update(|window, _| window.is_fullscreen());
        assert!(!covers(cx));
        cx.simulate_keystrokes("f");
        cx.run_until_parked();
        assert!(covers(cx));
        assert!(cx.debug_bounds("refresh").is_none(), "no bar of the window");
        let point_at = |x: f32, cx: &mut VisualTestContext| {
            cx.simulate_mouse_move(point(px(x), px(400.)), None, Modifiers::default());
            cx.run_until_parked();
        };
        point_at(600., cx);
        for bar in ["leave-full", "full-window"] {
            assert!(cx.debug_bounds(bar).is_some(), "{bar} is there");
        }
        app.update(cx, |app, cx| {
            app.film.rest_pointer();
            cx.notify();
        });
        cx.run_until_parked();
        for bar in ["leave-full", "full-window"] {
            assert!(cx.debug_bounds(bar).is_none(), "{bar} is in the way");
        }
        point_at(610., cx);
        click(cx, "leave-full");
        assert!(!covers(cx));
        assert!(app.read_with(cx, |app, _| app.player_open));
        // The window comes back however the video goes.
        cx.simulate_keystrokes("f");
        cx.run_until_parked();
        assert!(covers(cx));
        play(&app, cx);
        assert!(!covers(cx));
    }

    /// Row `index` of the liked songs.
    fn kept_song(index: usize) -> Item {
        Item::new("kept-song", index, &sample::songs(16))
    }

    #[gpui_kit::test]
    fn pressing_a_row_selects_it_while_selecting(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open(Page::Kept(Kept::LikedSongs));
            app.selection = Selection::start(&kept_song(1).of(Select::LikedSongs));
            cx.notify();
        });
        cx.run_until_parked();
        let first = kept_song(0);
        let holds = |app: &SomeApp| app.selection.as_ref().is_some_and(|all| all.holds(&first));
        click(cx, "kept-song-0");
        app.read_with(cx, |app, _| {
            assert!(holds(app));
            assert!(app.playing_song().is_none(), "and it doesn't play");
        });
        click(cx, "kept-song-0");
        assert!(!app.read_with(cx, |app, _| holds(app)));
        click(cx, "kept-song-1");
        assert!(
            app.read_with(cx, |app, _| app.selection.is_none()),
            "nothing is left"
        );
    }

    fn scroll(cx: &mut VisualTestContext, at: Point<Pixels>, delta: ScrollDelta) {
        cx.simulate_event(ScrollEvent {
            position: at,
            delta,
            ..Default::default()
        });
        cx.run_until_parked();
    }

    fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, by: Pixels) {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        for step in 1..=4 {
            cx.simulate_mouse_move(
                from + point(by * step as f32 / 4., px(0.)),
                MouseButton::Left,
                Modifiers::default(),
            );
        }
        // Held still first, so it isn't flung.
        std::thread::sleep(Duration::from_millis(100));
        cx.simulate_mouse_up(
            from + point(by, px(0.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.run_until_parked();
    }

    fn middle(cx: &mut VisualTestContext, id: &'static str) -> Point<Pixels> {
        cx.debug_bounds(id).expect("it is on screen").center()
    }

    #[gpui_kit::test]
    fn the_switcher_stays_while_the_page_scrolls(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, cx| {
            app.update(cx, |app, cx| app.search_for("example", window, cx));
        });
        cx.run_until_parked();
        let before = middle(cx, "music_note");
        for lines in [3., -3.] {
            scroll(
                cx,
                point(px(600.), px(500.)),
                ScrollDelta::Lines(point(0., lines)),
            );
            assert_eq!(middle(cx, "music_note"), before);
        }
        assert!(app.read_with(cx, |app, _| offset(app, "video-results")) < 0.);
    }

    /// How far the list `key` of the page that is shown is scrolled.
    fn offset(app: &SomeApp, key: &'static str) -> f32 {
        let mut ui = app.ui.clone();
        ui.spot = app.spot();
        ui.scroll(key).offset()
    }

    fn show(app: &Entity<SomeApp>, page: Page, cx: &mut VisualTestContext) {
        app.update(cx, |app, cx| {
            app.open(page);
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_mood_brings_other_shelves(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.section = Section::Music;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("music-shelf-1-0").is_some());
        app.update(cx, |app, cx| {
            app.pick("mood-filter", 2);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("music-shelf-1-0").is_none());
        click(cx, "mood-shelf-2-1-0");
        app.read_with(cx, |app, _| {
            let list = sample::a_collection(3);
            assert_eq!(app.pages, [Page::Collection(list)], "what the mood has");
        });
    }

    #[gpui_kit::test]
    fn an_album_leads_to_those_it_is_by(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let mut album = sample::a_collection(0);
        show(&app, Page::Collection(album.clone()), cx);
        click(cx, "collection-artist");
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages.last(), Some(&Page::Artist(sample::an_artist(0))));
        });
        // Of more than one a menu lets one be picked.
        album.id = "by two".into();
        album.artists.push(Link {
            id: Some("artist-1".into()),
            name: "Another".into(),
        });
        show(&app, Page::Collection(album.clone()), cx);
        click(cx, "collection-artist");
        app.read_with(cx, |app, _| {
            assert_eq!(app.open_menu, Some("collection-artist"));
            assert_eq!(app.pages.last(), Some(&Page::Collection(album)));
        });
    }

    #[gpui_kit::test]
    fn an_artists_page_plays_songs(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        show(&app, Page::Artist(sample::an_artist(0)), cx);
        let queue = |app: &SomeApp| {
            let song = app.playing_song().map(str::to_owned);
            (song, app.deck.queue.at(), app.deck.queue.len())
        };
        click(cx, "artist-song-1");
        app.read_with(cx, |app, _| {
            // The others of the most played, and no radio.
            assert_eq!(queue(app), (Some("song-1".into()), 1, 5));
        });
        app.update(cx, |app, cx| {
            app.play_watch(Watch::radio("song-7"), cx);
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!(queue(app), (Some("song-0".into()), 0, 19));
        });
        // A music video plays as a song, with songs like it after it.
        app.update(cx, |app, cx| {
            let video = Item::new("artist-shelf-2", 0, &sample::videos(8)).then(Then::Sound);
            app.run(&video, cx);
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!(app.player, Some(Player::Music));
            assert_eq!(queue(app), (Some("video-0".into()), 0, 21));
        });
    }

    #[gpui_kit::test]
    fn a_song_plays_without_leaving_the_page(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        show(&app, Page::Collection(sample::a_collection(0)), cx);
        click(cx, "track-2");
        app.read_with(cx, |app, _| {
            assert_eq!(app.playing_song(), Some("song-2"));
            let queue = &app.deck.queue;
            assert_eq!((queue.at(), queue.len()), (2, 24));
            let from = queue.current().and_then(|song| song.from.as_deref());
            assert_eq!(from.expect("the collection").id, "collection-0");
            assert!(!app.player_open);
            assert_eq!(app.pages, [Page::Collection(sample::a_collection(0))]);
        });
    }

    #[gpui_kit::test]
    fn a_song_opens_the_player_in_a_narrow_window(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.simulate_resize(size(px(420.), px(1200.)));
        show(&app, Page::Collection(sample::a_collection(0)), cx);
        click(cx, "track-0");
        assert!(app.read_with(cx, |app, _| app.player_open));
    }

    #[gpui_kit::test]
    fn ctrl_and_shift_select(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        show(&app, Page::Kept(Kept::LikedSongs), cx);
        for (row, held) in [
            ("kept-song-1", Modifiers::control()),
            ("kept-song-4", Modifiers::shift()),
        ] {
            let at = middle(cx, row);
            cx.simulate_click(at, held);
            cx.run_until_parked();
        }
        app.read_with(cx, |app, _| {
            let selection = app.selection.as_ref().expect("songs are selected");
            let picked = |index| selection.holds(&kept_song(index));
            assert_eq!(
                [0, 1, 2, 3, 4, 5].map(picked),
                [false, true, true, true, true, false]
            );
            assert!(app.playing_song().is_none());
        });
    }

    #[gpui_kit::test]
    fn a_selection_goes_on_in_what_is_loaded_later(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let list = sample::a_playlist(1);
        show(&app, Page::VideoPlaylist(list.clone()), cx);
        let at = middle(cx, "playlist-video-1");
        cx.simulate_click(at, Modifiers::control());
        cx.run_until_parked();
        // How many there are to pick from, and whether that is all.
        let there = |cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| {
                let items = app.selection.as_ref().expect("a selection").items();
                (items.len(), app.feeds.has_more_than(items))
            })
        };
        assert_eq!(there(cx), (16, true));
        app.update(cx, |app, cx| {
            app.load_more(&crate::source::Query::Playlist(list.id), cx);
        });
        cx.run_until_parked();
        assert_eq!(there(cx), (24, false));
    }

    #[gpui_kit::test]
    fn a_rows_buttons_stay_under_the_pointer(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        show(&app, Page::Kept(Kept::LikedSongs), cx);
        const BUTTONS: &str = "kept-song-1-buttons";
        assert!(cx.debug_bounds(BUTTONS).is_none());
        let hover = |at, cx: &mut VisualTestContext| {
            cx.simulate_mouse_move(at, None, Modifiers::default());
            cx.run_until_parked();
        };
        hover(middle(cx, "kept-song-1"), cx);
        let buttons = cx.debug_bounds(BUTTONS).expect("they show over the row");
        let select = point(buttons.left() + px(16.), buttons.center().y);
        hover(select, cx);
        assert!(cx.debug_bounds(BUTTONS).is_some());
        cx.simulate_click(select, Modifiers::default());
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert!(app.selection.is_some());
            assert!(
                app.playing_song().is_none(),
                "the row under them isn't pressed"
            );
        });
    }

    #[gpui_kit::test]
    fn a_press_beside_a_menu_only_closes_it(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        show(&app, Page::Kept(Kept::LikedSongs), cx);
        let row = middle(cx, "kept-song-1");
        cx.simulate_mouse_down(row, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(row, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        // The menu is drawn closed for a frame before it opens.
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        let is_open =
            |cx: &mut VisualTestContext| app.read_with(cx, |app, cx| app.ui.has_open_menu(cx));
        assert!(is_open(cx));
        let beside = cx.debug_bounds("kept-song-0").expect("it is on screen");
        cx.simulate_click(
            beside.origin + point(px(40.), px(20.)),
            Modifiers::default(),
        );
        cx.run_until_parked();
        assert!(!is_open(cx));
        assert!(app.read_with(cx, |app, _| app.playing_song().is_none()));
        click(cx, "kept-song-0");
        assert!(app.read_with(cx, |app, _| app.playing_song().is_some()));
    }

    #[gpui_kit::test]
    fn the_hover_follows_the_pointer_at_once(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        show(&app, Page::Kept(Kept::LikedSongs), cx);
        cx.update(|window, cx| {
            app.update(cx, |app, cx| {
                app.focus_search(window, cx);
                app.search
                    .update(cx, |search, cx| search.set_value("example", window, cx));
            });
        });
        cx.run_until_parked();
        let (first, second) = (middle(cx, "search-0"), middle(cx, "search-1"));
        let draws = Rc::new(std::cell::Cell::new(0));
        let _watch = cx.update(|_, cx| {
            let draws = draws.clone();
            cx.observe(&app, move |_, _| draws.set(draws.get() + 1))
        });
        let mut draws_for = |to| {
            draws.set(0);
            cx.simulate_mouse_move(to, None, Modifiers::default());
            cx.run_until_parked();
            draws.get()
        };
        assert!(draws_for(first) > 0);
        assert!(draws_for(second) > 0, "the next row lights up");
        let within = second + point(px(5.), px(0.));
        assert_eq!(draws_for(within), 0, "nothing changes within a row");
    }

    #[gpui_kit::test]
    fn the_wheel_and_the_arrow_keys_turn_the_shorts(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, _| window.activate_window());
        app.update(cx, |app, cx| {
            app.play_short(&Item::new("short", 4, &sample::shorts(16)), cx);
            cx.notify();
        });
        cx.run_until_parked();
        let short = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| app.short);
        let over = middle(cx, "shorts");
        scroll(cx, over, ScrollDelta::Lines(point(0., -3.)));
        assert_eq!(short(cx), 5);
        cx.simulate_keystrokes("down");
        assert_eq!(short(cx), 6);
        cx.simulate_keystrokes("up up");
        assert_eq!(short(cx), 4);
    }

    #[test]
    fn one_swipe_turns_one_short() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let up = |y: f32| ScrollDelta::Pixels(point(px(0.), px(y)));
        let mut wheel = ShortsWheel::default();
        assert_eq!(wheel.turn(up(-25.), after(0)), None);
        assert_eq!(wheel.turn(up(-25.), after(10)), Some(1));
        // It runs out, however far.
        assert_eq!(wheel.turn(up(-90.), after(100)), None);
        assert_eq!(wheel.turn(up(60.), after(400)), Some(-1));
        // A notch of a wheel is one, and so are two in a hurry.
        let notch = ScrollDelta::Lines(point(0., -3.));
        assert_eq!(wheel.turn(notch, after(1000)), Some(1));
        assert_eq!(wheel.turn(notch, after(1050)), None);
        assert_eq!(wheel.turn(notch, after(1300)), Some(1));
    }

    /// Listens for a song from its card in Tools.
    fn recognize(app: &Entity<SomeApp>, cx: &mut VisualTestContext) {
        app.update(cx, |app, cx| {
            app.go(Tab::Tools);
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "recognize");
    }

    #[gpui_kit::test]
    fn a_song_in_the_room_is_recognized_and_played(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        recognize(&app, cx);
        app.read_with(cx, |app, _| {
            let found = Match::Found(Box::new(sample::a_song(0)));
            let found = Recognition::Found(sample::recognized(), found);
            assert_eq!(app.recognition(), Some(&found));
        });
        app.update(cx, |app, cx| {
            app.play_song(sample::a_song(0), cx);
            cx.notify();
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!(app.playing_song(), Some("song-0"));
            assert!(app.dialog.is_none() && app.recognition().is_none());
        });
    }

    #[gpui_kit::test]
    fn a_microphone_that_fails_is_told_about(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, _| {
            app.services.microphone = |_| Err(Failure::Missing);
        });
        recognize(&app, cx);
        app.read_with(cx, |app, _| {
            let missing = Recognition::Unheard(Failure::Missing);
            assert_eq!(app.recognition(), Some(&missing));
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        app.read_with(cx, |app, _| assert!(app.recognition().is_none()));
    }

    #[gpui_kit::test]
    fn keys_play_search_and_leave(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, _| window.activate_window());
        play(&app, cx);
        cx.simulate_keystrokes("space");
        assert!(!app.read_with(cx, |app, _| app.playing));
        cx.simulate_keystrokes("ctrl-f");
        assert!(app.read_with(cx, |app, _| app.searching));
        cx.simulate_keystrokes("space f");
        app.read_with(cx, |app, cx| {
            assert!(!app.playing, "typing plays nothing");
            assert_eq!(app.search.read(cx).value().as_ref(), " f");
        });
        cx.simulate_keystrokes("escape");
        assert!(!app.read_with(cx, |app, _| app.searching));
        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(1), cx);
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("f");
        assert!(app.read_with(cx, |app, _| app.full));
        cx.simulate_keystrokes("escape");
        assert!(app.read_with(cx, |app, _| !app.full && app.player_open));
        cx.simulate_keystrokes("escape");
        assert!(app.read_with(cx, |app, _| !app.player_open));
    }

    #[gpui_kit::test]
    fn the_player_brings_the_queue_and_takes_it_away(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        play(&app, cx);
        click(cx, "mini-player");
        assert!(app.read_with(cx, |app, _| app.queue_open));
        click(cx, "queued-3");
        assert_eq!(app.read_with(cx, |app, _| app.deck.queue.at()), 3);
        click(cx, "mini-player");
        assert!(app.read_with(cx, |app, _| !app.player_open && !app.queue_open));
    }

    #[gpui_kit::test]
    fn the_queue_leaves_with_its_room_and_its_music(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        play(&app, cx);
        app.update(cx, |app, _| app.toggle_queue());
        let is_open = |width: f32, cx: &mut VisualTestContext| {
            cx.simulate_resize(size(px(width), px(840.)));
            cx.run_until_parked();
            app.read_with(cx, |app, _| app.queue_open)
        };
        assert!(is_open(1280., cx));
        assert!(!is_open(900., cx), "over the page");
        assert!(!is_open(500., cx), "over the player");
        assert!(is_open(1280., cx));

        // Opened over the page, it is there until the window changes.
        is_open(900., cx);
        app.update(cx, |app, _| app.toggle_queue());
        assert!(is_open(880., cx));
        assert!(!is_open(500., cx));
        assert!(is_open(1280., cx));

        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(0), cx);
            assert!(!app.queue_open);
            app.close_player();
        });
        assert!(!is_open(1280., cx), "a video has no queue");
    }

    #[gpui_kit::test]
    fn chapters_are_beside_the_video_or_over_it(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(1), cx);
            app.toggle_play(cx);
        });
        let resize = |width: f32, cx: &mut VisualTestContext| {
            cx.simulate_resize(size(px(width), px(960.)));
            cx.run_until_parked();
        };
        let state = |cx: &mut VisualTestContext| {
            let panel = app.read_with(cx, |app, _| app.panel);
            (panel, cx.debug_bounds("watch-chapters").is_some())
        };
        resize(1400., cx);
        assert_eq!(state(cx), (None, true));
        click(cx, "chapters");
        assert_eq!(state(cx), (None, false));
        click(cx, "chapters");
        assert_eq!(state(cx), (None, true));
        // Without the room they are over the video, and go to its side with it.
        resize(900., cx);
        assert_eq!(state(cx), (None, false));
        click(cx, "chapters");
        assert_eq!(state(cx), (Some(Panel::Chapters), false));
        resize(1400., cx);
        assert_eq!(state(cx), (None, true));
    }

    #[gpui_kit::test]
    fn the_artist_of_the_playing_song_is_a_press_away(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        for (width, height) in [(480., 960.), (480., 600.), (1280., 840.)] {
            cx.simulate_resize(size(px(width), px(height)));
            play(&app, cx);
            app.update(cx, |app, cx| {
                app.open_player();
                cx.notify();
            });
            // Until it has risen into its place.
            for _ in 0..30 {
                cx.executor().advance_clock(Duration::from_millis(16));
                app.update(cx, |_, cx| cx.notify());
                cx.run_until_parked();
            }
            click(cx, "playing-artist");
            app.update(cx, |app, _| {
                assert!(!app.player_open, "{width}x{height}");
                assert!(matches!(app.pages.pop(), Some(Page::Artist(_))), "{width}");
            });
        }
    }

    #[gpui_kit::test]
    fn the_buttons_over_a_narrow_windows_video_are_pressed(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.simulate_resize(size(px(480.), px(960.)));
        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(1), cx);
            app.toggle_play(cx);
            cx.notify();
        });
        cx.run_until_parked();
        let chapter = cx.debug_bounds("chapters").expect("the chapter's name");
        let track = cx.debug_bounds("seek-bar").expect("the seek bar");
        assert!(chapter.bottom() <= track.top() && chapter.left() < track.left());
        click(cx, "video-options");
        app.update(cx, |app, cx| {
            assert_eq!(app.panel.take(), Some(Panel::Options));
            assert!(!app.playing, "and the picture under them isn't");
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "close-video");
        assert!(app.read_with(cx, |app, _| !app.player_open));
    }

    #[gpui_kit::test]
    fn the_wheel_over_a_shelf_scrolls_the_page(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let over = middle(cx, "strip-2");
        let offsets = |cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| {
                (
                    app.ui.scroll("home-video").offset(),
                    app.ui.shelf_scroll("subscriptions-strip").offset(),
                )
            })
        };
        scroll(cx, over, ScrollDelta::Lines(point(0., -1.)));
        let (page, shelf) = offsets(cx);
        assert!(page < 0. && shelf == 0.);
        // A sideways swipe moves only the shelf.
        cx.simulate_resize(size(px(700.), px(840.)));
        let over = middle(cx, "strip-2");
        scroll(cx, over, ScrollDelta::Pixels(point(px(-40.), px(0.))));
        assert_eq!(offsets(cx), (page, -40.));
    }

    #[gpui_kit::test]
    fn dragging_a_shelf_opens_nothing(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.simulate_resize(size(px(700.), px(840.)));
        cx.run_until_parked();
        let from = middle(cx, "strip-3");
        drag(cx, from, px(-100.));
        app.read_with(cx, |app, _| {
            assert!(app.pages.is_empty());
            let offset = app.ui.shelf_scroll("subscriptions-strip").offset();
            assert!(offset < 0.);
            assert_eq!(offset, -80., "it stops at a channel");
        });
        click(cx, "strip-3");
        assert_eq!(app.read_with(cx, |app, _| app.pages.len()), 1);
    }

    #[gpui_kit::test]
    fn quick_clicks_on_a_shelfs_button_open_nothing(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.simulate_resize(size(px(700.), px(840.)));
        cx.run_until_parked();
        let over = middle(cx, "strip-2");
        cx.simulate_mouse_move(over, None, Modifiers::default());
        cx.run_until_parked();
        let button = middle(cx, "subscriptions-strip-forward");
        cx.simulate_mouse_move(button, None, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            middle(cx, "subscriptions-strip-forward"),
            button,
            "it stays under the pointer"
        );
        for _ in 0..4 {
            cx.simulate_click(button, Modifiers::default());
            cx.run_until_parked();
        }
        app.read_with(cx, |app, _| {
            assert!(app.pages.is_empty());
            assert!(app.ui.shelf_scroll("subscriptions-strip").offset() < -300.);
        });
    }

    #[gpui_kit::test]
    fn a_menu_stays_open_until_something_is_picked(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open(Page::Playlists);
            cx.notify();
        });
        cx.run_until_parked();
        let open_menu = |cx: &mut VisualTestContext| app.read_with(cx, |app, _| app.open_menu);
        let button = middle(cx, "video-playlists");
        cx.simulate_click(button, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(open_menu(cx), Some("video-playlists"));
        // On the way to the menu's items.
        for step in 1..=5 {
            let at = button + point(px(-10. * step as f32), px(12. * step as f32));
            cx.simulate_mouse_move(at, None, Modifiers::default());
            cx.run_until_parked();
        }
        assert_eq!(open_menu(cx), Some("video-playlists"));
        cx.simulate_click(button + point(px(-50.), px(100.)), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(open_menu(cx), None);
        let order = |cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| {
                app.views.order(&screens::library::VIDEO_PLAYLISTS)
            })
        };
        assert_eq!(order(cx), Order::by(Sort::Title));
    }

    /// The songs or the videos in `kept`, by their IDs.
    fn kept(app: &Entity<SomeApp>, cx: &mut VisualTestContext, kept: Kept) -> Vec<String> {
        app.read_with(cx, |app, _| {
            let items = app.kept_items(kept);
            items.iter().map(|item| item.id().to_owned()).collect()
        })
    }

    #[gpui_kit::test]
    fn a_new_playlist_is_named_and_gets_what_it_is_for(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let songs = sample::songs(2);
        app.update(cx, |app, cx| {
            app.act(Action::Add, songs, cx);
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "new-playlist");
        // Its field has the keyboard at once.
        cx.simulate_input("  Morning ");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!(app.dialog, None);
            let lists = app.library.playlists(false);
            assert_eq!(
                lists.last().map(|list| list.title()),
                Some("Morning".into())
            );
        });
        let made = app.read_with(cx, |app, _| sample::playlist(app, false, 16));
        assert_eq!(kept(&app, cx, made), ["song-0", "song-1"]);
        // It is the first in the list the next time, and takes them out again.
        app.update(cx, |app, cx| {
            app.act(Action::Add, sample::songs(1), cx);
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "into-playlist-0");
        assert_eq!(kept(&app, cx, made), ["song-1"]);
        assert_eq!(app.read_with(cx, |app, _| app.dialog), None);
    }

    #[gpui_kit::test]
    fn a_blank_name_makes_no_playlist(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update_in(cx, |app, window, cx| {
            let dialog = Dialog::NewPlaylist { videos: true };
            app.ask_name(dialog, Items::default(), "".into(), window, cx);
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_input(" ");
        cx.simulate_keystrokes("enter");
        app.read_with(cx, |app, _| {
            assert!(app.dialog.is_some());
            assert_eq!(app.library.playlists(true).len(), 16);
        });
    }

    #[gpui_kit::test]
    fn a_deleted_playlists_page_closes(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let list = app.read_with(cx, |app, _| sample::playlist(app, true, 0));
        app.update_in(cx, |app, window, cx| {
            app.open(Page::Playlists);
            app.open(Page::Kept(list));
            app.ask_name(
                Dialog::RenamePlaylist(list),
                Items::default(),
                "Old".into(),
                window,
                cx,
            );
            app.finish_name(cx);
            assert_eq!(app.library.title(list), "Old");
            app.delete_playlist(list);
            assert_eq!(app.pages, [Page::Playlists]);
            assert_eq!(app.library.items(list), None);
        });
    }

    #[gpui_kit::test]
    fn what_is_selected_leaves_its_list(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let list = app.read_with(cx, |app, _| sample::playlist(app, false, 0));
        app.update(cx, |app, cx| {
            app.open(Page::Kept(list));
            let songs = app.kept_items(list);
            let item = |index| Item::new("kept-song", index, &songs).of(Select::PlaylistSongs);
            app.selection = Selection::start(&item(1));
            app.select(&item(3), Modifiers::shift(), cx);
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "primary-action");
        let left = kept(&app, cx, list);
        assert_eq!(left.len(), 21);
        assert_eq!(left[..2], ["song-0", "song-4"]);
        assert!(app.read_with(cx, |app, _| app.selection.is_none()));
    }

    #[gpui_kit::test]
    fn playlists_of_others_are_saved_rather_than_removed(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            let lists = Items::new(
                (20..23)
                    .map(|n| Media::Videos(sample::a_playlist(n)))
                    .collect(),
            );
            app.selection =
                Selection::start(&Item::new("channel-playlist", 0, &lists).of(Select::Lists));
            cx.notify();
            assert!(!app.library.has_saved(&lists[..1]));
        });
        cx.run_until_parked();
        click(cx, "primary-action");
        app.read_with(cx, |app, _| {
            assert!(
                app.library
                    .has_saved(&[Media::Videos(sample::a_playlist(20))])
            );
            assert!(app.selection.is_none());
        });
    }

    #[gpui_kit::test]
    fn what_is_liked_is_offered_to_be_unliked(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let liked = Kept::LikedSongs;
        app.update(cx, |app, cx| {
            let songs = sample::songs(20);
            let action = Action::Like.fitting(&songs[..2], &app.library, &app.downloads.running);
            assert_eq!(action, Some(Action::Unlike));
            // Not all of them are, so the others join them.
            let some = Items::new(songs[17..].to_vec());
            assert_eq!(
                Action::Like.fitting(&some, &app.library, &app.downloads.running),
                Some(Action::Like)
            );
            app.act(Action::Like, some, cx);
            app.act(Action::Unlike, Items::new(songs[..18].to_vec()), cx);
            let mut stream = sample::a_video(1);
            stream.live = true;
            let stream = [Media::Video(stream)];
            assert_eq!(
                Action::Later.fitting(&stream, &app.library, &app.downloads.running),
                None
            );
        });
        // The one liked last comes first.
        assert_eq!(kept(&app, cx, liked), ["song-19", "song-18"]);
    }

    #[gpui_kit::test]
    fn the_wheel_glides_and_notches_add_up(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|_, cx| cx.set_reduce_motion(false));
        let offset = |cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| app.ui.scroll("home-video").offset())
        };
        let over = point(px(700.), px(500.));
        scroll(cx, over, ScrollDelta::Lines(point(0., -3.)));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        let first = offset(cx);
        assert!(first < 0. && first > -99., "it is on its way: {first}");
        scroll(cx, over, ScrollDelta::Lines(point(0., -3.)));
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(4));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
        assert_eq!(offset(cx), -198.);
    }

    #[gpui_kit::test]
    fn a_page_that_fits_has_no_scrollbar(cx: &mut TestAppContext) {
        use gpui_base::ScrollbarHandle;
        let (app, cx) = open(cx);
        let length = |key: &'static str, cx: &mut VisualTestContext| {
            app.read_with(cx, |app, _| app.ui.scroll(key).content_size().height)
        };
        assert!(length("home-video", cx) > px(840.));
        app.update(cx, |app, cx| {
            app.open(Page::Transfer);
            cx.notify();
        });
        cx.run_until_parked();
        // The bar is shorter than the page, so even what fills the page exactly would be too long.
        assert_eq!(length("transfer", cx), px(0.));
    }

    #[gpui_kit::test]
    fn a_tab_is_come_back_to_as_it_was_left(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let over = point(px(700.), px(500.));
        let page = Page::Channel(sample::a_channel(0));
        show(&app, page.clone(), cx);
        scroll(cx, over, ScrollDelta::Lines(point(0., -3.)));
        let press = |tab, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                app.update(cx, |app, cx| {
                    app.press_tab(tab, window, cx);
                    cx.notify();
                });
            });
            cx.run_until_parked();
        };
        press(Tab::Library, cx);
        app.read_with(cx, |app, _| assert!(app.pages.is_empty()));
        app.update(cx, |app, _| app.open(Page::Channel(sample::a_channel(1))));
        press(Tab::Home, cx);
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages.as_slice(), std::slice::from_ref(&page));
            assert_eq!(offset(app, "channel"), -99.);
        });

        // What the rail leads to isn't among the tab's pages.
        app.update(cx, |app, _| {
            app.go_to(Tab::Library, Page::Kept(Kept::LikedSongs));
            assert_eq!(app.pages, [Page::Kept(Kept::LikedSongs)]);
        });
        press(Tab::Library, cx);
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages, [Page::Channel(sample::a_channel(1))]);
        });
        press(Tab::Library, cx);
        app.read_with(cx, |app, _| assert!(app.pages.is_empty()));
        press(Tab::Home, cx);
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages.as_slice(), std::slice::from_ref(&page));
        });
    }

    #[gpui_kit::test]
    fn a_page_opens_at_its_top_and_the_one_under_it_stays(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let over = point(px(700.), px(500.));
        let down = ScrollDelta::Lines(point(0., -3.));
        let show = |page: Page, cx: &mut VisualTestContext| {
            app.update(cx, |app, cx| {
                app.open(page);
                cx.notify();
            });
            cx.run_until_parked();
        };
        scroll(cx, over, down);
        show(Page::Channel(sample::a_channel(0)), cx);
        scroll(cx, over, down);
        show(Page::Channel(sample::a_channel(1)), cx);
        app.read_with(cx, |app, _| {
            assert_eq!(offset(app, "channel"), 0.);
        });
        cx.simulate_keystrokes("escape");
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages, [Page::Channel(sample::a_channel(0))]);
            assert_eq!(offset(app, "channel"), -99.);
        });
        cx.simulate_keystrokes("escape");
        app.read_with(cx, |app, _| {
            assert!(app.pages.is_empty());
            assert_eq!(app.ui.scroll("home-video").offset(), -99.);
        });
    }

    #[gpui_kit::test]
    fn what_scrolls_into_the_window_is_drawn(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        assert!(cx.debug_bounds("home-videos-0").is_some());
        assert!(
            cx.debug_bounds("home-videos-17").is_none(),
            "far away, it is left out"
        );
        app.update(cx, |app, cx| {
            let page = app.ui.scroll("home-video").handle;
            page.set_offset(point(px(0.), -page.max_offset().y));
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("home-videos-17").is_some());
    }

    #[gpui_kit::test]
    fn a_long_list_is_only_drawn_where_it_shows(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.play_songs(&sample::songs(500), 0, None, cx);
            app.queue_open = true;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("queued-0").is_some());
        assert!(cx.debug_bounds("queued-250").is_none());
        for (place, song) in [(0.5, "queued-250"), (1., "queued-499")] {
            // Its length is a guess until its end was near.
            for _ in 0..3 {
                app.update(cx, |app, cx| {
                    let list = app.ui.scroll("queue").handle;
                    list.set_offset(point(px(0.), -list.max_offset().y * place));
                    cx.notify();
                });
                cx.run_until_parked();
                cx.update(|window, cx| window.simulate_next_frame(cx));
                cx.run_until_parked();
            }
            assert!(cx.debug_bounds(song).is_some(), "{song} is there");
        }
    }

    #[gpui_kit::test]
    fn every_page_draws_at_every_size(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let (folder, songs, videos) = app.read_with(cx, |app, _| {
            let folder = app.device.groups(2)[0].page();
            let own = |videos, index| sample::playlist(app, videos, index);
            (folder, own(false, 0), own(true, 2))
        });
        for (width, height) in [
            (400., 480.),
            (700., 900.),
            (1000., 600.),
            (1280., 840.),
            (2000., 1200.),
        ] {
            cx.simulate_resize(size(px(width), px(height)));
            for section in [Section::Video, Section::Music] {
                for page in [
                    None,
                    Some(Page::Subscriptions),
                    Some(Page::Channel(sample::a_channel(0))),
                    Some(Page::Collection(sample::a_collection(0))),
                    Some(Page::Artist(sample::an_artist(0))),
                    Some(Page::VideoPlaylist(sample::a_playlist(0))),
                    Some(Page::Playlists),
                    Some(Page::Saved),
                    Some(Page::Kept(Kept::LikedSongs)),
                    Some(Page::Kept(Kept::WatchLater)),
                    Some(Page::Kept(songs)),
                    Some(Page::Kept(videos)),
                    folder.clone(),
                ] {
                    app.update(cx, |app, cx| {
                        app.section = section;
                        app.pages = page.into_iter().collect();
                        cx.notify();
                    });
                    cx.run_until_parked();
                }
            }
            for player in [Player::Music, Player::Video, Player::Shorts] {
                for full in [false, true] {
                    app.update(cx, |app, cx| {
                        app.close_player();
                        app.player = Some(player);
                        app.open_player();
                        app.full = full && app.is_wide() && player == Player::Video;
                        app.panel = full.then_some(Panel::Options);
                        cx.notify();
                    });
                    cx.run_until_parked();
                }
            }
            app.update(cx, |app, _| app.close_player());
        }
    }
}
