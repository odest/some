//! What the app shows and where: the navigation, the open pages, and the player over them.

use std::collections::{HashMap, HashSet};

use gpui_base::{input::InputState, slider::SliderState};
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
    pub const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Home, "home", "Home", "home"),
        (Self::Search, "search", "Search", "search"),
        (Self::Library, "library", "Library", "folder"),
        (Self::Settings, "settings", "Settings", "settings"),
    ];

    fn key(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(tab, ..)| *tab == self)
            .map_or("", |(_, key, ..)| key)
    }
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Player {
    Music,
    Video,
    Shorts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialog {
    Language,
    Quality,
    NewPlaylist,
    AddToPlaylist,
    RemoveSubscriptions,
    ClearHistory,
    AssistantKey,
    AssistantOff,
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
    pub dialog: Option<Dialog>,
    pub assistant_open: bool,
    /// Whether the rail shows labels beside its icons; unset until the user says, and then the
    /// window's width decides.
    rail_expanded: Option<bool>,
    pub mode: Mode,
    /// The picked item of each group of chips, tabs, or choices.
    picks: HashMap<&'static str, usize>,
    /// Everything that is turned on.
    switches: HashSet<&'static str>,
    pub open_menu: Option<&'static str>,
    message: Option<SharedString>,
    message_timer: Option<Task<()>>,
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
        Self {
            tab: Tab::default(),
            section: Section::default(),
            pages: Vec::new(),
            player: None,
            player_open: false,
            playing: true,
            dialog: None,
            assistant_open: false,
            rail_expanded: None,
            mode: Mode::default(),
            picks: HashMap::new(),
            switches: HashSet::from(["sponsorblock", "assistant"]),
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

    pub fn open(&mut self, page: Page) {
        self.player_open = false;
        if self.pages.last() != Some(&page) {
            self.pages.push(page);
        }
    }

    pub fn back(&mut self) {
        self.pages.pop();
    }

    pub fn play(&mut self, player: Player) {
        self.player = Some(player);
        self.player_open = true;
        self.playing = true;
        self.dialog = None;
    }

    pub fn show_section(&mut self, section: Section) {
        self.section = section;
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

    fn go(&mut self, key: &str) {
        if let Some((tab, ..)) = Tab::ALL.into_iter().find(|(_, tab, ..)| *tab == key) {
            self.tab = tab;
            self.pages.clear();
        }
    }

    fn rail(&self, width: f32, ui: &Ui) -> impl IntoElement {
        let expanded = self.rail_expanded.unwrap_or(width >= LARGE);
        // With no room to push the page aside, the open rail goes over it.
        let modal = expanded && width < EXPANDED;
        let toggle = ui.act(move |app, _, _| app.rail_expanded = Some(!expanded));
        NavigationRail::new("rail", "Navigation")
            .items(nav_items())
            .selected(self.tab.key())
            .expanded(expanded)
            .modal(modal)
            .container(WINDOW)
            .menu(
                IconButton::new(
                    "menu",
                    icon(if expanded { "menu_open" } else { "menu" }),
                    if expanded {
                        "Collapse navigation"
                    } else {
                        "Expand navigation"
                    },
                )
                .on_click(toggle),
            )
            .fab(
                ExtendedFab::new("assistant", filled("auto_awesome"), "Assistant")
                    .expanded(expanded)
                    .on_click(ui.act(|app, _, _| app.assistant_open = !app.assistant_open)),
            )
            .on_change(ui.on(move |app, key: &SharedString, _, _| {
                app.go(key);
                if modal {
                    app.rail_expanded = None;
                }
            }))
            .on_dismiss({
                let close = ui.on(|app, _: &(), _, _| app.rail_expanded = None);
                move |window, cx| close(&(), window, cx)
            })
    }

    fn page(&mut self, ui: &Ui, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.pages.last().copied() {
            Some(Page::Subscriptions) => {
                screens::subscriptions::page(self, ui, cx).into_any_element()
            }
            Some(Page::Channel(seed)) => screens::channel::page(self, ui, seed).into_any_element(),
            Some(Page::Collection(seed)) => {
                screens::collection::music(self, ui, seed).into_any_element()
            }
            Some(Page::VideoPlaylist(seed)) => {
                screens::collection::videos(self, ui, seed).into_any_element()
            }
            Some(Page::Artist(seed)) => screens::artist::page(ui, seed).into_any_element(),
            Some(Page::Playlists) => screens::library::all_playlists(self, ui).into_any_element(),
            Some(Page::Saved) => screens::library::all_saved(self, ui).into_any_element(),
            None => {
                let page = match self.tab {
                    Tab::Home => screens::home::page(self, ui),
                    Tab::Search => screens::search::page(self, ui, window, cx),
                    Tab::Library => screens::library::page(self, ui),
                    Tab::Settings => return screens::settings::page(self, ui).into_any_element(),
                };
                div()
                    .size_full()
                    .relative()
                    .child(page)
                    // Search has the switcher under its bar.
                    .when(self.tab != Tab::Search, |page| {
                        page.child(
                            row()
                                .absolute()
                                .top(rem(16.))
                                .left_0()
                                .right_0()
                                .justify_center()
                                .child(section_switcher(ui, self.section, window, cx)),
                        )
                    })
                    .into_any_element()
            }
        }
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
            Player::Music => screens::music_player::player(self, &ui),
            Player::Video => screens::video_player::player(self, &ui),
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

fn nav_items() -> Vec<NavItem> {
    thread_local! {
        static ITEMS: Vec<NavItem> = Tab::ALL
            .into_iter()
            .map(|(_, key, label, symbol)| {
                let symbol = gpui_kit_material::icons::Symbol::named(symbol).expect("a Material Symbol");
                NavItem::new(key, label, NavIcon::symbol(symbol))
            })
            .collect();
    }
    ITEMS.with(Clone::clone)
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

/// A rounded part of the window that a page or the assistant fills.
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
        const ASSISTANT_WIDTH: f32 = 360.;
        const PANE_GAP: f32 = 16.;
        theme::apply(self.mode, window, cx);

        let width = design_width(window);
        let height = f32::from(window.viewport_size().height);
        let compact = width < MEDIUM;
        let ui = self.ui.clone();
        // Beside the page where both fit, over it otherwise.
        let docked = self.assistant_open && width >= LARGE;
        let rail_width = match self.rail_expanded.unwrap_or(width >= LARGE) {
            _ if compact => 0.,
            true if width >= EXPANDED => 220.,
            _ => 96.,
        };
        let edge = if compact { 0. } else { PANE_GAP };
        let assistant_width = if docked {
            ASSISTANT_WIDTH + PANE_GAP
        } else {
            0.
        };
        let ui = ui.sized(
            width - rail_width - edge - assistant_width,
            height - TITLE_BAR,
        );

        let page = self.page(&ui, window, cx);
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
                div()
                    .size_full()
                    .flex()
                    .when(!compact, |body| body.child(self.rail(width, &ui)))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .pt(rem(TITLE_BAR))
                            .pr(rem(edge))
                            .child(div().flex_1().min_h_0().child(pane(
                                div().size_full().child(page).children(mini),
                                !compact,
                            )))
                            .when(compact, |body| {
                                body.child(
                                    NavigationBar::new("bar", "Navigation")
                                        .items(nav_items())
                                        .selected(self.tab.key())
                                        .on_change(
                                            ui.on(|app, key: &SharedString, _, _| app.go(key)),
                                        ),
                                )
                            }),
                    )
                    .when(docked, |body| {
                        body.child(
                            div()
                                .w(rem(assistant_width))
                                .flex_shrink_0()
                                .h_full()
                                .pt(rem(TITLE_BAR))
                                .pr(rem(PANE_GAP))
                                .child(pane(screens::assistant::panel(&ui), true)),
                        )
                    }),
            )
            .children(player)
            .when(!docked, |root| {
                let close = ui.on(|app, _: &(), _, _| app.assistant_open = false);
                root.child(
                    MaterialSideSheet::new("assistant-sheet")
                        .open(self.assistant_open)
                        .modal(true)
                        .label("Assistant")
                        .on_dismiss(move |window, cx| close(&(), window, cx))
                        .child(
                            div()
                                .size_full()
                                .pt(rem(TITLE_BAR))
                                .child(screens::assistant::panel(&ui)),
                        ),
                )
            })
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
