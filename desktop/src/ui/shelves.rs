use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{app::Player, sample};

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
                        .child(
                            IconButton::new((ElementId::from(key), id), icon(symbol), label)
                                .variant(IconButtonVariant::Tonal)
                                .disabled(!more)
                                .on_click(ui.turn(scroller, direction, stride)),
                        ),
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
        .children(turn("back", "chevron_left", "Previous", 1.))
        .children(turn("forward", "chevron_right", "Next", -1.))
}

/// A shelf under its title, with a button at the title's end.
pub fn titled(title: &'static str, action: Option<AnyElement>, body: Div) -> Div {
    column()
        .w_full()
        .child(header(title).children(action.map(header_action)))
        .child(body)
}

/// An album or a playlist of songs.
pub fn collection_tile(ui: &Ui, list: &'static str, index: usize, seed: usize) -> Div {
    let at = seed + index;
    cover_tile(
        ui,
        Item::new(list, index, Kind::Music),
        Cover::square(Face::Art),
        [],
        sample::collection(at),
        Some(sample::artist(at).into()),
        move |app, _| app.open(Page::Collection(at)),
    )
}

pub fn collection_shelf(ui: &Ui, key: &'static str, seed: usize) -> Div {
    tile_shelf(ui, key, COLLECTION_WIDTH, 12, |index| {
        collection_tile(ui, key, index, seed)
    })
}

/// A video on YouTube Music, by its artist.
pub fn music_video_tile(ui: &Ui, list: &'static str, index: usize) -> Div {
    cover_tile(
        ui,
        Item::new(list, index, Kind::Video),
        Cover::wide(Face::Art),
        [],
        sample::video(index),
        Some(format!("{} • 34M views", sample::artist(index)).into()),
        |app, cx| app.play(Player::Video, cx),
    )
}

pub fn video_shelf(ui: &Ui, key: &'static str) -> Div {
    tile_shelf(ui, key, VIDEO_WIDTH, 8, |index| {
        music_video_tile(ui, key, index)
    })
}

pub fn artist_shelf(ui: &Ui, key: &'static str) -> Div {
    tile_shelf(ui, key, 128., 10, |index| {
        artist_tile(ui, key, index, 128., Page::Artist(index))
    })
}

pub fn shorts_shelf(ui: &Ui, key: &'static str) -> Div {
    tile_shelf(ui, key, 136., 16, |index| {
        short_card(ui, key, index, true).h(rem(242.))
    })
}

/// Songs in columns of four rows.
pub fn song_shelf(ui: &Ui, key: &'static str) -> Div {
    const ROWS: usize = 4;
    /// The narrowest a column gets.
    const COLUMN: f32 = 320.;
    // The next column shows a little, so the shelf looks like it goes on.
    let room = ui.content() - 32.;
    let columns = (room / COLUMN).floor().max(1.);
    let width = room / columns - ITEM_GAP;
    let inner = &ui.sized(width + 2. * ui.inset(), ui.height);
    tile_shelf(ui, key, width, 5, |page| {
        div().child(segments(ROWS, |index, corners| {
            song_row(
                inner,
                Item::new(key, page * ROWS + index, Kind::Song),
                corners,
            )
        }))
    })
}
