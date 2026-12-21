//! What the app shows and where: the navigation, the open pages, and the player over them.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui_base::{
    input::{InputEvent, InputState},
    slider::SliderState,
};
use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};

use crate::{
    art::{Art, picture},
    dimens::*,
    screens,
    theme::{self, Mode},
    ui::*,
};

/// The window around the panes, which are [`ColorRole::SURFACE`].
const WINDOW: ColorRole = ColorRole::SURFACE_CONTAINER;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    #[default]
    Home,
    Search,
    Library,
    Settings,
}

impl Tab {
    /// Each tab with its key, label, and icon.
    pub const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Home, "home", "Home", "home"),
        (Self::Search, "search", "Search", "search"),
        (Self::Library, "library", "Library", "folder"),
        (Self::Settings, "settings", "Settings", "settings"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Section {
    #[default]
    Video,
    Music,
}

/// A page opened over a tab. The number picks its example content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Subscriptions,
    Channel(usize),
    Collection(usize),
    Artist(usize),
    VideoPlaylist(usize),
    /// Every playlist in the library.
    Playlists,
    /// Everything saved to the library.
    Saved,
    Kept(Kept),
}

/// A list kept in the library or on the computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kept {
    LikedSongs,
    LikedVideos,
    WatchLater,
    Songs(usize),
    Videos(usize),
    Album(usize),
    Artist(usize),
    Folder(usize),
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
    Language,
    Quality,
    NewPlaylist,
    RenamePlaylist,
    DeletePlaylist,
    AddToPlaylist,
    DeleteFiles,
    Unsubscribe,
    RemoveSubscriptions,
    ClearHistory,
    Recognition,
}

pub struct SomeApp {
    pub tab: Tab,
    pub section: Section,
    pub pages: Vec<Page>,
    /// The player over the pages. It stays set while the player slides away.
    pub player: Option<Player>,
    pub player_open: bool,
    pub playing: bool,
    pub queue_open: bool,
    pub panel: Option<Panel>,
    /// Says that a part of the video was just skipped.
    pub skipped: bool,
    skipped_timer: Option<Task<()>>,
    pub selection: Option<Selection>,
    pub dialog: Option<Dialog>,
    /// Whether the rail shows labels beside its icons. The window's width decides until the user
    /// does.
    rail_open: Option<bool>,
    pub mode: Mode,
    /// The picked item of each group of chips, tabs, or choices.
    picks: HashMap<&'static str, usize>,
    /// Everything that is turned on.
    switches: HashSet<&'static str>,
    pub open_menu: Option<&'static str>,
    message: Option<SharedString>,
    message_timer: Option<Task<()>>,
    /// The search whose results show.
    pub query: Option<SharedString>,
    /// Whether the past searches and suggestions are over the page.
    pub searching: bool,
    pub search: Entity<InputState>,
    pub channel_search: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub music_position: Entity<SliderState>,
    pub video_position: Entity<SliderState>,
    ui: Ui,
}

impl SomeApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input =
            |hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let (search, channel_search, name_input) = (input("Search"), input("Search"), input(""));
        let position = |at: f32, cx: &mut Context<Self>| {
            cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(0.1)
                    .default_value(at)
            })
        };
        for state in [&search, &channel_search] {
            // What is typed decides whether the clear button shows.
            cx.observe(state, |_, _, cx| cx.notify()).detach();
        }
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
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        Self {
            tab: Tab::default(),
            section: Section::default(),
            pages: Vec::new(),
            player: None,
            player_open: false,
            playing: true,
            queue_open: false,
            panel: None,
            skipped: false,
            skipped_timer: None,
            selection: None,
            query: None,
            searching: false,
            dialog: None,
            rail_open: None,
            mode: Mode::default(),
            picks: HashMap::new(),
            switches: HashSet::from(["sponsorblock"]),
            open_menu: None,
            message: None,
            message_timer: None,
            search,
            channel_search,
            name_input,
            music_position: position(38., cx),
            video_position: position(24., cx),
            ui: Ui::new(cx.weak_entity()),
        }
    }

    #[cfg(feature = "capture")]
    pub fn open_rail(&mut self, open: bool) {
        self.rail_open = Some(open);
    }

    pub fn open(&mut self, page: Page) {
        self.player_open = false;
        self.selection = None;
        if self.pages.last() != Some(&page) {
            self.pages.push(page);
        }
    }

    pub fn back(&mut self) {
        self.selection = None;
        self.pages.pop();
    }

    pub fn play(&mut self, player: Player, cx: &mut Context<Self>) {
        self.player = Some(player);
        self.player_open = true;
        self.playing = true;
        self.queue_open = false;
        self.panel = None;
        self.dialog = None;
        self.skipped = player == Player::Video && self.is_on("sponsorblock");
        self.skipped_timer = self.skipped.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(6))
                    .await;
                let _ = this.update(cx, |app, cx| {
                    app.skipped = false;
                    cx.notify();
                });
            })
        });
    }

    /// Selects or unselects `item` if its list is being selected from, and says whether it is.
    pub fn select(&mut self, item: Item) -> bool {
        let Some(selection) = self.selection.as_mut().filter(|list| list.is_from(item)) else {
            return false;
        };
        selection.toggle(item);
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
        let query = query.into();
        self.search
            .update(cx, |search, cx| search.set_value(query.clone(), window, cx));
        self.query = Some(query).filter(|query| !query.trim().is_empty());
        self.searching = false;
        window.blur(cx);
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
        self.dialog = Some(dialog);
    }

    /// Shows `message` at the bottom for a moment.
    pub fn say(&mut self, message: &'static str, cx: &mut Context<Self>) {
        self.message = Some(message.into());
        self.message_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(4))
                .await;
            let _ = this.update(cx, |app, cx| {
                app.message = None;
                cx.notify();
            });
        }));
    }

    #[cfg(feature = "capture")]
    pub fn scroll_all(&self, distance: Pixels) {
        self.ui.scroll_all(distance);
    }

    pub fn go(&mut self, tab: Tab) {
        self.tab = tab;
        self.pages.clear();
        self.selection = None;
        self.searching = false;
    }

    /// The rail, and the room it takes from the page. Opened in a window with no room to push the
    /// page aside, it lies over the page.
    fn rail(&self, width: f32, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
        let open = self.rail_open(width);
        let modal = open && width < EXPANDED;
        let bar = rail(
            ui,
            self.tab,
            open,
            window,
            cx,
            ui.act(move |app, _, _| app.rail_open = Some(!open)),
        );
        if !modal {
            return div().h_full().flex_shrink_0().child(bar);
        }
        div().w(rem(RAIL_WIDTH)).h_full().flex_shrink_0().child(
            deferred(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(rem(width))
                    .h_full()
                    .occlude()
                    .child(
                        div()
                            .id("rail-scrim")
                            .absolute()
                            .inset_0()
                            .bg(black().opacity(0.32))
                            .on_click(ui.act(|app, _, _| app.rail_open = None)),
                    )
                    .child(
                        bar.occlude()
                            .bg(color(WINDOW))
                            .rounded_r(rem(COVER_CORNER))
                            .shadow_lg(),
                    ),
            )
            .with_priority(1),
        )
    }

    fn rail_open(&self, width: f32) -> bool {
        self.rail_open.unwrap_or(width >= LARGE)
    }

    fn page(&mut self, ui: &Ui, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let page = match self.pages.last().copied() {
            Some(Page::Subscriptions) => screens::subscriptions::page(self, ui, cx),
            Some(Page::Channel(seed)) => screens::channel::page(self, ui, seed),
            Some(Page::Collection(seed)) => screens::collection::music(self, ui, seed),
            Some(Page::VideoPlaylist(seed)) => screens::collection::videos(self, ui, seed),
            Some(Page::Artist(seed)) => screens::artist::page(self, ui, seed),
            Some(Page::Playlists) => screens::library::all_playlists(self, ui),
            Some(Page::Saved) => screens::library::all_saved(self, ui),
            Some(Page::Kept(kept)) => screens::kept::page(self, ui, kept),
            None => match self.tab {
                Tab::Home => screens::home::page(self, ui),
                Tab::Search => screens::search::page(self, ui, window, cx),
                Tab::Library => screens::library::page(self, ui),
                Tab::Settings => screens::settings::page(self, ui),
            },
        };
        // The control over the page: the toolbar while something is selected, and the switcher on
        // the tabs that have both sections. In Search it starts under the bar and stops at the top.
        let control = if let Some(selection) = &self.selection {
            let more = self.open_menu == Some("selected-more");
            Some((16., selection_toolbar(ui, selection, more)))
        } else if !self.pages.is_empty() {
            None
        } else {
            match self.tab {
                Tab::Home | Tab::Library => Some(16.),
                Tab::Search if self.query.is_some() && !self.searching => {
                    let scrolled = ui.scroll(screens::search::results_key(self)).offset().y;
                    Some((16. + 56. + 12. + f32::from(scrolled)).max(16.))
                }
                _ => None,
            }
            .map(|top| (top, section_switcher(ui, self.section, window, cx)))
        };
        div()
            .size_full()
            .relative()
            .child(page)
            .children(control.map(|(top, control)| {
                row()
                    .absolute()
                    .top(rem(top))
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(control)
            }))
    }

    /// The full-window player, sliding up as it opens and down as it closes.
    fn player_layer(
        &mut self,
        width: f32,
        height: f32,
        ui: &Ui,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let shown = if self.player_open { 1. } else { 0. };
        let shown = motion::token_value(
            "player-shown",
            shown,
            MotionToken::DefaultSpatial,
            window,
            cx,
        );
        let player = self.player.filter(|_| self.player_open || shown > 0.01)?;
        let ui = ui.sized(width, height);
        let content = match player {
            Player::Music => screens::music_player::player(self, &ui, window, cx),
            Player::Video => screens::video_player::player(self, &ui, cx),
            Player::Shorts => screens::video_player::shorts(self, &ui),
        };
        Some(
            div()
                .absolute()
                .left_0()
                .w_full()
                .h_full()
                .top(rem((1. - shown) * height))
                .occlude()
                .child(content),
        )
    }
}

/// Covers the pane's square top corners with the window's colour. GPUI clips content to
/// rectangles only, so what scrolls past would show in the corners otherwise.
fn pane_corners() -> impl IntoElement {
    let ink = color(WINDOW);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let radius = px(CONTAINER_CORNER);
            // How far a cubic's handles reach to follow a quarter of a circle.
            let handle = radius * 0.447_7;
            for (corner, side) in [(bounds.origin, 1.), (bounds.top_right(), -1.)] {
                let at = |x: Pixels, y: Pixels| point(corner.x + x * side, corner.y + y);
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
    .top_0()
    .left_0()
    .w_full()
    .h(px(CONTAINER_CORNER))
}

/// A rounded part of the window that a page fills.
fn pane(content: impl IntoElement, rounded: bool) -> Div {
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .when(rounded, |pane| pane.rounded_t(rem(CONTAINER_CORNER)))
        .bg(color(ColorRole::SURFACE))
        .child(content)
        .when(rounded, |pane| pane.child(pane_corners()))
}

impl Render for SomeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const PANE_GAP: f32 = 16.;
        theme::apply(self.mode, window, cx);

        let width = design_width(window);
        let height = f32::from(window.viewport_size().height);
        let compact = width < MEDIUM;
        let ui = self.ui.clone();
        let rail_width = match self.rail_open(width) {
            _ if compact => 0.,
            true if width >= EXPANDED => RAIL_OPEN_WIDTH,
            _ => RAIL_WIDTH,
        };
        let edge = if compact { 0. } else { PANE_GAP };
        let mut ui = ui.sized(width - rail_width - edge, height - TITLE_BAR);
        ui.selection = self.selection.clone().map(Rc::new);

        let page = self.page(&ui, window, cx);
        let rail = (!compact).then(|| self.rail(width, &ui, window, cx));
        let mini = (!self.player_open).then(|| screens::music_player::mini(self, &ui));
        let player = self.player_layer(width, height, &ui, window, cx);
        // Over the video player's black the window's own colours don't read.
        let over_video =
            self.player_open && matches!(self.player, Some(Player::Video | Player::Shorts));

        type_role(div(), TypeRole::BodyMedium)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(color(WINDOW))
            .text_color(color(ColorRole::ON_SURFACE))
            .child(
                div().size_full().flex().children(rail).child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .pt(rem(TITLE_BAR))
                        .pr(rem(edge))
                        .child(
                            div().flex_1().min_h_0().child(pane(
                                div().size_full().child(page).children(mini),
                                !compact,
                            )),
                        )
                        .when(compact, |body| {
                            body.child(
                                NavigationBar::new("bar", "Navigation")
                                    .items(Tab::ALL.map(|(tab, ..)| nav_item(tab)))
                                    .selected(nav_item(self.tab).value().clone())
                                    .on_change(ui.on(|app, key: &SharedString, _, _| {
                                        if let Some((tab, ..)) = Tab::ALL
                                            .into_iter()
                                            .find(|(_, tab, ..)| *tab == key.as_ref())
                                        {
                                            app.go(tab);
                                        }
                                    })),
                            )
                        }),
                ),
            )
            .children(player)
            .child(screens::video_player::panel(self, &ui, cx))
            .child(screens::dialogs::dialog(self, &ui))
            .children(self.message.clone().map(|message| {
                row()
                    .absolute()
                    .bottom(rem(MINI_PLAYER_AREA))
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(Snackbar::new("message", message))
            }))
            .child(
                TitleBar::new(
                    "title-bar",
                    px(TITLE_BAR),
                    CaptionLabels {
                        minimize: "Minimize".into(),
                        maximize: "Maximize".into(),
                        restore: "Restore".into(),
                        close: "Close".into(),
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .text_color(if over_video {
                    white().into()
                } else {
                    color(ColorRole::ON_SURFACE)
                })
                .child(
                    row()
                        .h_full()
                        .pl(rem(16.))
                        .gap(rem(8.))
                        .when(!self.player_open, |bar| {
                            bar.child(picture(Art::Logo).size(rem(20.))).child(text(
                                TypeRole::LabelLarge,
                                ColorRole::ON_SURFACE,
                                "Some",
                            ))
                        }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    /// The app in a window with an open rail.
    fn open(cx: &mut TestAppContext) -> (Entity<SomeApp>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme::init(Mode::Dark, cx);
            cx.set_reduce_motion(true);
        });
        let (app, cx) = cx.add_window_view(SomeApp::new);
        cx.simulate_resize(size(px(1280.), px(840.)));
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

    #[gpui_kit::test]
    fn the_mini_player_opens_the_player(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        click(cx, "mini-player");
        assert!(app.read_with(cx, |app, _| app.player_open
            && app.player == Some(Player::Music)));
    }

    #[gpui_kit::test]
    fn its_play_button_does_not(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        click(cx, "mini-play");
        app.read_with(cx, |app, _| {
            assert!(!app.playing, "the button pauses");
            assert!(!app.player_open, "and the bar under it isn't pressed");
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
        assert_eq!(
            app.read_with(cx, |app, _| app.pages.clone()),
            [Page::Channel(0)]
        );
    }

    #[gpui_kit::test]
    fn a_past_search_shows_its_results(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, _| window.activate_window());
        app.update(cx, |app, cx| {
            app.go(Tab::Search);
            cx.notify();
        });
        cx.run_until_parked();
        // The middle of the field, at the top of the page.
        cx.simulate_click(point(px(600.), px(84.)), Modifiers::default());
        cx.run_until_parked();
        assert!(app.read_with(cx, |app, _| app.searching));
        click(cx, "search-0");
        app.read_with(cx, |app, _| {
            assert!(app.query.is_some());
            assert!(!app.searching, "the open search makes way for them");
        });
    }

    #[gpui_kit::test]
    fn pressing_a_row_selects_it_while_selecting(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open(Page::Kept(Kept::LikedSongs));
            app.selection =
                Selection::start(Item::new("kept-song", 1, Kind::Song).of(Select::LikedSongs, 16));
            cx.notify();
        });
        cx.run_until_parked();
        let first = Item::new("kept-song", 0, Kind::Song);
        let holds = |app: &SomeApp| app.selection.as_ref().is_some_and(|all| all.holds(first));
        click(cx, "kept-song-0");
        app.read_with(cx, |app, _| {
            assert!(holds(app));
            assert!(!app.player_open, "and it doesn't play");
        });
        click(cx, "kept-song-0");
        assert!(!app.read_with(cx, |app, _| holds(app)));
        click(cx, "kept-song-1");
        assert!(
            app.read_with(cx, |app, _| app.selection.is_none()),
            "nothing is left"
        );
    }

    #[gpui_kit::test]
    fn every_page_draws_at_every_size(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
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
                    Some(Page::Channel(0)),
                    Some(Page::Collection(0)),
                    Some(Page::Artist(0)),
                    Some(Page::VideoPlaylist(0)),
                    Some(Page::Playlists),
                    Some(Page::Saved),
                    Some(Page::Kept(Kept::LikedSongs)),
                    Some(Page::Kept(Kept::WatchLater)),
                    Some(Page::Kept(Kept::Videos(0))),
                    Some(Page::Kept(Kept::Folder(0))),
                ] {
                    app.update(cx, |app, cx| {
                        app.section = section;
                        app.pages = page.into_iter().collect();
                        cx.notify();
                    });
                    cx.run_until_parked();
                }
            }
        }
    }
}
