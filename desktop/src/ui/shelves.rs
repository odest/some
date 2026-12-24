use std::{cell::RefCell, collections::HashMap};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{media::Items, words};

/// `count` tiles `width` dp wide side by side, from one edge of the page to the other. They can be
/// dragged sideways, and buttons show at the ends while the pointer is over them.
pub fn tile_shelf(
    ui: &Ui,
    key: &'static str,
    width: f32,
    count: usize,
    draw: impl Fn(usize) -> Div,
) -> Div {
    let scroller = ui.shelf_scroll(key);
    let edge = ui.inset();
    let stride = width + ITEM_GAP;
    // From the sizes rather than the handle, which knows nothing before the first frame.
    let hidden = (count as f32 * stride - ITEM_GAP - ui.content()).max(0.);
    let offset = scroller.offset();
    let turn = |id: &'static str, symbol: &'static str, label: &'static str, direction: f32| {
        let more = if direction > 0. {
            offset < -1.
        } else {
            offset > 1. - hidden
        };
        // At either end the button that leads nowhere stays away. The one that led there stays, or
        // the next of a few quick clicks would open the item under it.
        let shown = scroller.is_hovered() && (more || scroller.was_turned(direction));
        shown.then(|| {
            let scroller = scroller.clone();
            row()
                .absolute()
                .top_0()
                .bottom_0()
                .map(|side| {
                    if direction > 0. {
                        side.left(rem(8. - edge))
                    } else {
                        side.right(rem(8. - edge))
                    }
                })
                .child(
                    div()
                        .block_mouse_except_scroll()
                        .debug_selector(move || format!("{key}-{id}"))
                        .rounded_full()
                        .shadow_md()
                        .bg(color(ColorRole::SURFACE_CONTAINER))
                        .child(tip(
                            IconButton::new((ElementId::from(key), id), icon(symbol), label)
                                .variant(IconButtonVariant::Tonal)
                                .disabled(!more)
                                .on_click(ui.turn(scroller, direction, stride)),
                            (ElementId::from(key), id),
                            label,
                        )),
                )
        })
    };
    div()
        .relative()
        .w_full()
        .child(
            div()
                .relative()
                .mx(rem(-edge))
                .child(
                    div()
                        .id(key)
                        .flex()
                        .gap(rem(ITEM_GAP))
                        .px(rem(edge))
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .track_scroll(&scroller.handle)
                        .children((0..count).map(|index| {
                            ui.lazy(key, 0, index, Some(width), || {
                                draw(index).w(rem(width)).flex_shrink_0()
                            })
                        })),
                )
                .child(scroller.drag(stride)),
        )
        .children(turn("back", "chevron_left", texts::previous(), 1.))
        .children(turn("forward", "chevron_right", texts::next(), -1.))
}

/// The key of the shelf at `index` of a page that has as many as there happen to be.
pub fn nth(key: &'static str, index: usize) -> &'static str {
    thread_local! {
        static KEYS: RefCell<HashMap<(&'static str, usize), &'static str>> = RefCell::default();
    }
    // The same few are asked for again and again.
    KEYS.with_borrow_mut(|keys| {
        *keys
            .entry((key, index))
            .or_insert_with(|| format!("{key}-{index}").leak())
    })
}

/// A shelf of whatever `items` are, which is one kind of thing on YouTube Music.
pub fn music_shelf(ui: &Ui, key: &'static str, items: &Items, then: &Then) -> Div {
    match items.first() {
        Some(Media::Song(_)) => song_shelf(ui, key, items),
        Some(Media::Video(_)) => video_shelf(ui, key, items, then),
        Some(Media::Artist(_)) => artist_shelf(ui, key, key, 128., items),
        _ => collection_shelf(ui, key, items),
    }
}

/// A shelf under its title, with a button at the title's end.
pub fn titled(title: impl Into<SharedString>, action: Option<AnyElement>, body: Div) -> Div {
    column()
        .w_full()
        .child(header(title).children(action.map(header_action)))
        .child(body)
}

/// An album, a playlist of songs, or a podcast.
pub fn collection_tile(ui: &Ui, item: &Item) -> Div {
    let media = item.media();
    let details = match media {
        Media::Music(collection) => collection.details.clone().map(Into::into),
        Media::Videos(podcast) => podcast.channel.clone().map(Into::into),
        _ => None,
    };
    cover_tile(ui, item, Cover::square(Face::of(media)), None, details)
}

pub fn collection_shelf(ui: &Ui, key: &'static str, collections: &Items) -> Div {
    tile_shelf(ui, key, COLLECTION_WIDTH, collections.len(), |index| {
        collection_tile(ui, &Item::new(key, index, collections))
    })
}

/// A video on YouTube Music, by its artist.
pub fn music_video_tile(ui: &Ui, item: &Item) -> Div {
    let media = item.media();
    let details = media.video().map(|video| {
        let views = video.views.map(words::views).or(video.remark.clone());
        let parts: Vec<String> = video.channel.iter().cloned().chain(views).collect();
        parts.join(" • ").into()
    });
    cover_tile(ui, item, Cover::wide(Face::of(media)), None, details)
}

pub fn video_shelf(ui: &Ui, key: &'static str, videos: &Items, then: &Then) -> Div {
    tile_shelf(ui, key, VIDEO_WIDTH, videos.len(), |index| {
        music_video_tile(ui, &Item::new(key, index, videos).then(then.clone()))
    })
}

/// Artists or channels, `side` dp wide each.
pub fn artist_shelf(
    ui: &Ui,
    key: &'static str,
    list: &'static str,
    side: f32,
    artists: &Items,
) -> Div {
    tile_shelf(ui, key, side, artists.len(), |index| {
        artist_tile(ui, &Item::new(list, index, artists), side)
    })
}

pub fn shorts_shelf(ui: &Ui, key: &'static str, shorts: &Items) -> Div {
    tile_shelf(ui, key, 136., shorts.len(), |index| {
        short_card(ui, &Item::new(key, index, shorts), true).h(rem(242.))
    })
}

/// Songs in columns of four rows.
pub fn song_shelf(ui: &Ui, key: &'static str, songs: &Items) -> Div {
    const ROWS: usize = 4;
    /// The narrowest a column gets.
    const COLUMN: f32 = 320.;
    // The next column shows a little, so the shelf looks like it goes on.
    let room = ui.content() - 32.;
    let columns = (room / COLUMN).floor().max(1.);
    let width = room / columns - ITEM_GAP;
    let inner = &ui.sized(width + 2. * ui.inset(), ui.height);
    tile_shelf(ui, key, width, songs.len().div_ceil(ROWS), |page| {
        let rows = (songs.len() - page * ROWS).min(ROWS);
        div().child(segments(rows, |index, corners| {
            song_row(inner, &Item::new(key, page * ROWS + index, songs), corners)
        }))
    })
}
