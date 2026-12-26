//! The pieces every screen is put together from.

mod cards;
mod hover;
mod lazy;
mod lists;
mod menus;
mod parts;
mod rail;
mod rows;
mod saving;
mod scroll;
mod seek;
mod selection;
mod shelves;
mod timeline;

pub use crate::language::{TextFn, texts};
pub use cards::*;
pub use hover::*;
pub use lazy::*;
pub use lists::*;
pub use menus::*;
pub use parts::*;
pub use rail::*;
pub use rows::*;
pub use saving::*;
pub use scroll::*;
pub use seek::*;
pub use selection::*;
pub use shelves::*;
pub use timeline::*;

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::ContextMenuHandle;

use crate::{
    app::{Page, SomeApp, Tab},
    dimens::*,
    downloads::Running,
    library::Library,
    media::{Items, Media},
};

/// Which page is drawn. Every tab keeps the pages that are open over it, so two of them may have as
/// many.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Spot {
    pub tab: Tab,
    /// Whether the pages were opened from the rail, which leaves those of the tab as they are.
    pub shortcut: bool,
    /// How many pages are open over the tab.
    pub depth: usize,
}

impl Spot {
    pub fn new(tab: Tab, shortcut: bool, depth: usize) -> Self {
        Self {
            tab,
            // Under them is the same tab.
            shortcut: shortcut && depth > 0,
            depth,
        }
    }

    /// Whether this is `page`, or was opened over it.
    fn is_over(self, page: Self) -> bool {
        (self.tab, self.shortcut) == (page.tab, page.shortcut) && self.depth >= page.depth
    }
}

/// By the page, the list, and the place in it.
type Menus = Rc<RefCell<HashMap<(Spot, &'static str, usize), ContextMenuHandle>>>;

/// Where a screen is being drawn, and how what it draws reaches the app.
#[derive(Clone)]
pub struct Ui {
    pub app: WeakEntity<SomeApp>,
    /// The scroll position of every list, by its page and its key.
    scrolls: Rc<RefCell<HashMap<(Spot, SharedString), Scroller>>>,
    /// The page that was drawn last.
    page: Rc<RefCell<Option<Scroller>>>,
    /// The page that is drawn.
    pub spot: Spot,
    /// Where the lists' items are.
    places: Rc<RefCell<Places>>,
    /// The menus of the items that have been drawn, for their buttons to open.
    menus: Menus,
    /// Whether the window is wider than a phone, and laid out for a pointer.
    pub wide: bool,
    /// Whether what plays floats over the page's foot.
    pub has_mini: bool,
    /// Something modal lies over the page, so nothing on it answers the pointer.
    pub quiet: bool,
    /// The files that are being dragged over the window
    pub dragged: Option<Rc<ExternalPaths>>,
    /// Whether Settings tells of a new version of the app
    pub has_update: bool,
    /// The ID of the song that plays.
    pub playing: Option<SharedString>,
    /// The whole window's size.
    pub window: Size<Pixels>,
    /// What is selected on the page, while something is.
    pub selection: Option<Rc<Selection>>,
    /// What the user keeps, which decides what can be done with it.
    pub library: Rc<Library>,
    /// What is being saved to the computer
    pub downloads: Rc<Running>,
    /// The page's width, in dp.
    pub width: f32,
    /// The page's height, in dp.
    pub height: f32,
}

impl Ui {
    pub fn new(app: WeakEntity<SomeApp>) -> Self {
        Self {
            app,
            scrolls: Rc::default(),
            page: Rc::default(),
            spot: Spot::default(),
            places: Rc::default(),
            menus: Rc::default(),
            wide: false,
            has_mini: false,
            quiet: false,
            dragged: None,
            has_update: false,
            playing: None,
            window: Size::default(),
            selection: None,
            library: Rc::default(),
            downloads: Rc::default(),
            width: 0.,
            height: 0.,
        }
    }

    pub fn sized(&self, width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            ..self.clone()
        }
    }

    /// Whether the menu of an item is open.
    pub fn has_open_menu(&self, cx: &App) -> bool {
        self.menus.borrow().values().any(|menu| menu.is_open(cx))
    }

    /// What opens the menu of `item`.
    pub fn menu_handle(&self, item: &Item) -> ContextMenuHandle {
        self.menus
            .borrow_mut()
            .entry((self.spot, item.list, item.index))
            .or_default()
            .clone()
    }

    /// The margin at the page's sides.
    pub fn inset(&self) -> f32 {
        if self.width >= MEDIUM { 24. } else { 16. }
    }

    /// The width between the margins.
    pub fn content(&self) -> f32 {
        self.width - 2. * self.inset()
    }

    /// Runs `action` on the app, from a component's click handler.
    pub fn act(
        &self,
        action: impl Fn(&mut SomeApp, &mut Window, &mut Context<SomeApp>) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        self.on(move |app, _: &ClickEvent, window, cx| action(app, window, cx))
    }

    /// Runs `action` on the app with what a component reports.
    pub fn on<E: ?Sized>(
        &self,
        action: impl Fn(&mut SomeApp, &E, &mut Window, &mut Context<SomeApp>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let app = self.app.clone();
        move |event, window, cx| {
            // The app outlives the window's last event only while closing.
            let _ = app.update(cx, |app, cx| {
                action(app, event, window, cx);
                cx.notify();
            });
        }
    }

    pub fn open(&self, page: Page) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        self.act(move |app, _, _| app.open(page.clone()))
    }

    /// Plays all of `items`.
    pub fn play_all(
        &self,
        items: &Items,
        shuffle: bool,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let items = items.clone();
        self.act(move |app, _, cx| app.play_all(&items, shuffle, cx))
    }

    /// Plays what is in the album or the playlist `list`.
    pub fn play_list(
        &self,
        list: &Media,
        shuffle: bool,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let list = list.clone();
        self.act(move |app, _, cx| app.play_list(&list, shuffle, cx))
    }

    /// Presses `item`: selects it while its list is being selected from or with Ctrl or Shift
    /// held, and plays or opens it otherwise.
    pub fn press(&self, item: &Item) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let item = item.clone();
        self.on(move |app, event: &ClickEvent, _, cx| {
            if !app.select(&item, event.modifiers(), cx) {
                app.run(&item, cx);
            }
        })
    }

    /// Whether `item` is the song that plays.
    pub fn is_playing(&self, item: &Item) -> bool {
        self.playing.as_deref() == Some(item.media().id())
    }

    /// Whether `item` is selected.
    pub fn is_checked(&self, item: &Item) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|selection| selection.holds(item))
    }

    /// The scroll position of the page or the list `key`.
    pub fn scroll(&self, key: impl Into<SharedString>) -> Scroller {
        self.scroller(key.into(), Axis::Vertical)
    }

    /// The scroll position of the shelf `key`.
    pub fn shelf_scroll(&self, key: impl Into<SharedString>) -> Scroller {
        self.scroller(key.into(), Axis::Horizontal)
    }

    fn scroller(&self, key: SharedString, axis: Axis) -> Scroller {
        self.scrolls
            .borrow_mut()
            .entry((self.spot, key))
            .or_insert_with(|| Scroller::new(axis))
            .clone()
    }

    /// Turns a shelf to its next items, or the ones before where `direction` is 1.
    pub fn turn(
        &self,
        shelf: Scroller,
        direction: f32,
        stride: f32,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let app = self.app.entity_id();
        move |_, window, cx| shelf.turn(direction, stride, app, window, cx)
    }

    /// The scroll position of the page `key`, which is being drawn.
    pub fn page_scroll(&self, key: impl Into<SharedString>) -> Scroller {
        let scroller = self.scroll(key);
        *self.page.borrow_mut() = Some(scroller.clone());
        scroller
    }

    pub fn is_at_top(&self) -> bool {
        let page = self.page.borrow();
        page.as_ref().is_none_or(|page| page.offset() > -1.)
    }

    /// Scrolls the page back to its top.
    pub fn to_top(&self, view: EntityId, window: &mut Window, cx: &mut App) {
        let page = self.page.borrow().clone();
        if let Some(page) = page {
            page.glide(0., view, window, cx);
        }
    }

    /// The same for what is beside the page and stays when another one is opened.
    pub fn beside(&self) -> Self {
        Self {
            spot: Spot::default(),
            ..self.clone()
        }
    }

    /// Forgets the positions in `page` and those over it, so that the next one opened there
    /// starts at its top.
    pub fn forget_scroll(&self, page: Spot) {
        self.scrolls
            .borrow_mut()
            .retain(|(at, _), _| !at.is_over(page));
        self.places.borrow_mut().forget(page);
        self.menus
            .borrow_mut()
            .retain(|(at, ..), _| !at.is_over(page));
    }

    /// Forgets the positions of these lists of a tab.
    pub fn forget_lists(&self, keys: &[&str]) {
        self.scrolls
            .borrow_mut()
            .retain(|(at, key), _| at.depth > 0 || !keys.contains(&key.as_ref()));
    }

    /// Scrolls every page down by `distance`.
    #[cfg(feature = "capture")]
    pub fn scroll_all(&self, distance: Pixels) {
        for scroller in self.scrolls.borrow().values() {
            let handle = &scroller.handle;
            if handle.max_offset().y > px(0.) {
                handle.set_offset(point(
                    handle.offset().x,
                    -distance.min(handle.max_offset().y),
                ));
            }
        }
    }
}
