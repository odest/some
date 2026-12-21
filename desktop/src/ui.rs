//! The pieces every screen is put together from.

mod cards;
mod menus;
mod parts;
mod rail;
mod rows;
mod selection;
mod shelves;

pub use cards::*;
pub use menus::*;
pub use parts::*;
pub use rail::*;
pub use rows::*;
pub use selection::*;
pub use shelves::*;

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui_kit::{prelude::*, *};

use crate::{
    app::{Page, Player, SomeApp},
    dimens::*,
};

/// Where a screen is being drawn, and how what it draws reaches the app.
#[derive(Clone)]
pub struct Ui {
    app: WeakEntity<SomeApp>,
    scrolls: Rc<RefCell<HashMap<SharedString, ScrollHandle>>>,
    /// What is selected on the page, while something is.
    pub selection: Option<Rc<Selection>>,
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
            selection: None,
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

    /// For what lies in a list's column in the middle of the page, such as its shelves.
    pub fn column(&self) -> Self {
        self.sized(
            self.width.min(LIST_MAX_WIDTH + 2. * self.inset()),
            self.height,
        )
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
        self.act(move |app, _, _| app.open(page))
    }

    pub fn play(&self, player: Player) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        self.act(move |app, _, cx| app.play(player, cx))
    }

    /// Presses `item`: selects it while its list is being selected from, and runs `action`
    /// otherwise.
    pub fn press(
        &self,
        item: Item,
        action: impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        self.act(move |app, _, cx| {
            if !app.select(item) {
                action(app, cx);
            }
        })
    }

    /// Whether `item` is selected.
    pub fn is_checked(&self, item: Item) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|selection| selection.holds(item))
    }

    /// The scroll position kept under `key`.
    pub fn scroll(&self, key: impl Into<SharedString>) -> ScrollHandle {
        self.scrolls
            .borrow_mut()
            .entry(key.into())
            .or_default()
            .clone()
    }

    /// Scrolls every page down by `distance`.
    #[cfg(feature = "capture")]
    pub fn scroll_all(&self, distance: Pixels) {
        for handle in self.scrolls.borrow().values() {
            if handle.max_offset().y > px(0.) {
                handle.set_offset(point(
                    handle.offset().x,
                    -distance.min(handle.max_offset().y),
                ));
            }
        }
    }
}
