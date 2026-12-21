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
    /// Has the keyboard while nothing else does.
    focus: FocusHandle,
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
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // What had the focus is gone, such as with its page.
        cx.on_focus_lost(window, |app, window, cx| window.focus(&app.focus, cx))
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
            focus,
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
            self.ui.forget_scroll(self.pages.len());
        }
    }

    pub fn back(&mut self) {
        self.selection = None;
        self.pages.pop();
    }

    /// Closes what is on top, as Escape and the mouse's back button do. Menus and dialogs close
    /// themselves.
    pub fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_menu.is_some() {
            self.open_menu = None;
        } else if self.dialog.is_some() {
            self.dialog = None;
        } else if self.panel.is_some() {
            self.panel = None;
        } else if self.player_open && self.queue_open {
            self.queue_open = false;
        } else if self.player_open {
            self.player_open = false;
        } else if self.selection.is_some() {
            self.selection = None;
        } else if self.searching {
            self.search_for(self.query.clone().unwrap_or_default(), window, cx);
        } else {
            self.back();
        }
        cx.notify();
    }

    /// Opens `tab`, or goes back to its top when it is open.
    pub fn press_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == tab && self.pages.is_empty() && !self.searching {
            self.ui.to_top(cx.entity_id(), window, cx);
        } else {
            self.go(tab);
        }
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
        let query = Some(query).filter(|query| !query.trim().is_empty());
        if query != self.query {
            // Other results start at their top.
            self.ui.forget_lists(&screens::search::RESULTS);
        }
        self.query = query;
        self.searching = false;
        window.focus(&self.focus, cx);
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
                    let scrolled = ui.scroll(screens::search::results_key(self)).offset();
                    Some((16. + 56. + 12. + scrolled).max(16.))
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

    /// The full-window player, sliding up as it opens and down as it closes, and whether it hides
    /// all that is under it.
    fn player_layer(
        &mut self,
        width: f32,
        height: f32,
        ui: &Ui,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<Div>, bool) {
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
            Player::Video => screens::video_player::player(self, &ui, cx),
            Player::Shorts => screens::video_player::shorts(self, &ui),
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
        ui.depth = self.pages.len();
        ui.window = window.viewport_size();

        let (player, covers) = self.player_layer(width, height, &ui, window, cx);
        let page = (!covers).then(|| self.page(&ui, window, cx));
        let rail = (!compact && !covers).then(|| self.rail(width, &ui, window, cx));
        let mini = (!self.player_open).then(|| screens::music_player::mini(self, &ui));
        // Over the video player's black the window's own colours don't read.
        let over_video =
            self.player_open && matches!(self.player, Some(Player::Video | Player::Shorts));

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

        type_role(div(), TypeRole::BodyMedium)
            .relative()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                let stroke = &event.keystroke;
                if stroke.key == "escape" || (stroke.key == "left" && stroke.modifiers.alt) {
                    app.step_back(window, cx);
                }
            }))
            .bg(color(WINDOW))
            .text_color(color(ColorRole::ON_SURFACE))
            .child(mouse_back)
            .child(
                div().size_full().flex().children(rail).child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .pt(rem(TITLE_BAR))
                        .pr(rem(edge))
                        .child(div().flex_1().min_h_0().child(pane(
                            div().size_full().children(page).children(mini),
                            !compact,
                        )))
                        .when(compact, |body| {
                            body.child(
                                NavigationBar::new("bar", "Navigation")
                                    .items(Tab::ALL.map(|(tab, ..)| nav_item(tab)))
                                    .selected(nav_item(self.tab).value().clone())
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
        std::thread::sleep(std::time::Duration::from_millis(100));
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
    fn scrolling_past_the_top_leaves_the_switcher(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        cx.update(|window, cx| {
            app.update(cx, |app, cx| {
                app.go(Tab::Search);
                app.search_for("example", window, cx);
            })
        });
        cx.run_until_parked();
        let before = middle(cx, "music_note");
        for delta in [
            ScrollDelta::Lines(point(0., 3.)),
            ScrollDelta::Pixels(point(px(0.), px(60.))),
        ] {
            scroll(cx, point(px(600.), px(500.)), delta);
            assert_eq!(middle(cx, "music_note"), before);
        }
        scroll(
            cx,
            point(px(600.), px(500.)),
            ScrollDelta::Lines(point(0., -1.)),
        );
        assert!(
            middle(cx, "music_note").y < before.y,
            "it goes up with the page"
        );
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
        let button = middle(cx, "playlist-sort");
        cx.simulate_click(button, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(open_menu(cx), Some("playlist-sort"));
        // On the way to the menu's items.
        for step in 1..=5 {
            let at = button + point(px(-10. * step as f32), px(12. * step as f32));
            cx.simulate_mouse_move(at, None, Modifiers::default());
            cx.run_until_parked();
        }
        assert_eq!(open_menu(cx), Some("playlist-sort"));
        cx.simulate_click(button + point(px(-50.), px(100.)), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(open_menu(cx), None);
        assert_eq!(
            app.read_with(cx, |app, _| app.picked("playlist-sort")),
            Some(1)
        );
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
            std::thread::sleep(std::time::Duration::from_millis(4));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
        assert_eq!(offset(cx), -198.);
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
        show(Page::Channel(0), cx);
        scroll(cx, over, down);
        show(Page::Channel(1), cx);
        let channel = |app: &SomeApp| {
            let mut ui = app.ui.clone();
            ui.depth = app.pages.len();
            ui.scroll("channel").offset()
        };
        app.read_with(cx, |app, _| {
            assert_eq!(channel(app), 0.);
        });
        cx.simulate_keystrokes("escape");
        app.read_with(cx, |app, _| {
            assert_eq!(app.pages, [Page::Channel(0)]);
            assert_eq!(channel(app), -99.);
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
        assert!(cx.debug_bounds("home-videos-17").is_some());
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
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
