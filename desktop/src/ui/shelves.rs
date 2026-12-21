use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{app::Player, sample};

/// Tiles side by side, from one edge of the page to the other. They scroll sideways; for a mouse
/// without a sideways wheel, buttons show at the ends while it is over them.
pub fn shelf(ui: &Ui, key: &'static str, items: impl IntoIterator<Item = AnyElement>) -> Div {
    let handle = ui.scroll(key);
    let edge = ui.inset();
    let step = |id: &'static str, symbol: &'static str, label: &'static str, direction: f32| {
        let handle = handle.clone();
        // At either end the button that leads nowhere stays away.
        let offset = -handle.offset().x;
        let more = if direction > 0. {
            offset > px(1.)
        } else {
            offset < handle.max_offset().x - px(1.)
        };
        more.then(|| {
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
                .opacity(0.)
                .group_hover(key, |side| side.opacity(1.))
                .child(
                    div().occlude().rounded_full().shadow_md().child(
                        IconButton::new((ElementId::from(key), id), icon(symbol), label)
                            .variant(IconButtonVariant::Tonal)
                            .on_click(move |_, window, cx| slide(&handle, direction, window, cx)),
                    ),
                )
        })
    };
    div()
        .group(key)
        .relative()
        .w_full()
        .child(
            div()
                .id(key)
                .flex()
                .gap(rem(ITEM_GAP))
                .mx(rem(-edge))
                .px(rem(edge))
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&handle)
                .children(items),
        )
        .children(step("back", "chevron_left", "Previous", 1.))
        .children(step("forward", "chevron_right", "Next", -1.))
}

/// A shelf under its title, with a button at the title's end.
pub fn titled(title: &'static str, action: Option<IconButton>, body: Div) -> Div {
    column()
        .w_full()
        .child(header(title).children(action.map(header_action)))
        .child(body)
}

/// Moves a shelf most of its width, in a few frames rather than at once.
fn slide(handle: &ScrollHandle, direction: f32, window: &mut Window, cx: &mut App) {
    const FRAMES: i32 = 16;
    let from = handle.offset().x;
    let to =
        (from + handle.bounds().size.width * 0.8 * direction).clamp(-handle.max_offset().x, px(0.));
    let handle = handle.clone();
    window
        .spawn(cx, async move |cx| {
            for frame in 1..=FRAMES {
                let left = 1. - frame as f32 / FRAMES as f32;
                let eased = 1. - left * left * left;
                let drawn = cx.update(|window, _| {
                    handle.set_offset(point(from + (to - from) * eased, handle.offset().y));
                    window.refresh();
                });
                if drawn.is_err() {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
            }
        })
        .detach();
}

/// `count` tiles `width` dp wide.
pub fn tile_shelf(
    ui: &Ui,
    key: &'static str,
    width: f32,
    count: usize,
    draw: impl Fn(usize) -> Div,
) -> Div {
    shelf(
        ui,
        key,
        (0..count).map(|index| draw(index).w(rem(width)).flex_shrink_0().into_any_element()),
    )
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
    // The next column shows a little, so the shelf looks like it goes on.
    let width = (ui.content() - 32.).min(LIST_MAX_WIDTH);
    tile_shelf(ui, key, width, 5, |page| {
        div().child(segments(ROWS, |index, corners| {
            song_row(ui, Item::new(key, page * ROWS + index, Kind::Song), corners)
        }))
    })
}
