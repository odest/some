//! A list that comes a part at a time: what shows until it is there, and at its end.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{
    feeds::{Feed, State},
    media::Items,
    source::Query,
};

/// What a list says in place of its items.
pub struct Blank {
    /// The title once it couldn't be loaded.
    pub failed: TextFn,
    /// The icon, the title, and a line of help once there is nothing in it.
    pub empty: (&'static str, TextFn, TextFn),
}

/// The list for `query`: `draw` draws what is there. Until then it says how that goes.
pub fn feed(
    ui: &Ui,
    query: &Query,
    feed: &Feed,
    blank: &Blank,
    draw: impl FnOnce(&Items) -> Div,
) -> Div {
    if !feed.items.is_empty() || !feed.shelves.is_empty() {
        let list = column().w_full().child(draw(&feed.items));
        return list.children(list_end(ui, query, feed));
    }
    match feed.state {
        State::Loading => loading(),
        State::Failed => failed((blank.failed)(), retry(ui, query)),
        State::Ready => {
            let (symbol, title, message) = blank.empty;
            empty_state(ShapeKind::SoftBurst, symbol, title(), message())
        }
    }
}

/// What a page shows while its content is on the way.
pub fn loading() -> Div {
    waiting(LoadingIndicator::new("loading", texts::loading()))
}

/// `indicator` in the middle of the room that is left on a page.
pub fn waiting(indicator: impl IntoElement) -> Div {
    row()
        .flex_grow(1.)
        .w_full()
        .justify_center()
        .py(rem(48.))
        .child(indicator)
}

/// What a page shows once its content couldn't be loaded. `retry` tries again.
pub fn failed(
    title: &'static str,
    retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let help = texts::load_error_message();
    empty_state(ShapeKind::SoftBurst, "cloud_off", title, help)
        .child(retry_button(retry).mt(rem(16.)))
}

fn retry_button(retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Div {
    row().justify_center().child(
        material_button("retry", ButtonVariant::Filled)
            .child(texts::retry())
            .on_click(retry),
    )
}

fn retry(ui: &Ui, query: &Query) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let query = query.clone();
    ui.act(move |app, _, cx| app.retry(&query, cx))
}

/// Asks for the next part as it comes near, and says how that goes.
fn list_end(ui: &Ui, query: &Query, feed: &Feed) -> Option<Div> {
    let end = column()
        .w_full()
        .items_center()
        .gap(rem(ITEM_GAP))
        .py(rem(24.));
    match feed.state {
        State::Loading => Some(end.child(LoadingIndicator::new("loading-more", texts::loading()))),
        State::Failed => Some(
            end.child(text(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE_VARIANT,
                texts::load_error_message(),
            ))
            .child(retry_button(retry(ui, query))),
        ),
        State::Ready if feed.more => {
            let (app, query) = (ui.app.clone(), query.clone());
            // As high as while it loads, so that the page doesn't grow and shrink.
            Some(end.child(div().h(rem(48.))).child(canvas(
                move |bounds, window, cx| {
                    if bounds.top() < window.viewport_size().height * 2. {
                        // The app can't change while it is being drawn.
                        cx.defer(move |cx| {
                            let _ = app.update(cx, |app, cx| app.load_more(&query, cx));
                        });
                    }
                },
                |_, _, _, _| {},
            )))
        }
        State::Ready => None,
    }
}
