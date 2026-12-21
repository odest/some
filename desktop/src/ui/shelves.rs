use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{app::Player, sample};

/// A titled row of tiles that scrolls sideways, with buttons for it where there is a mouse to
/// press them.
pub fn shelf(
    ui: &Ui,
    key: &'static str,
    title: Div,
    gap: f32,
    items: impl IntoIterator<Item = AnyElement>,
) -> Div {
    let handle = ui.scroll(key);
    let step = |id: &'static str, symbol: &'static str, label: &'static str, direction: f32| {
        let handle = handle.clone();
        IconButton::new((ElementId::from(key), id), icon(symbol), label)
            .on_click(move |_, window, cx| slide(&handle, direction, window, cx))
    };
    column()
        .w_full()
        .gap(rem(4.))
        .child(
            row()
                .w_full()
                .child(title.flex_1().min_w_0())
                .when(ui.width >= MEDIUM, |header| {
                    header
                        .child(step("back", "chevron_left", "Previous", 1.))
                        .child(step("forward", "chevron_right", "Next", -1.))
                }),
        )
        .child(
            div()
                .id(key)
                .flex()
                // The tiles' own padding lines their covers up with the title.
                .mx(rem(-ui.inset()))
                .px(rem(ui.inset() - gap))
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&handle)
                .children(items),
        )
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

/// Collections `width` dp wide, tile padding included.
pub fn collection_shelf(ui: &Ui, key: &'static str, title: &'static str, seed: usize) -> Div {
    shelf(
        ui,
        key,
        header(title),
        8.,
        (0..10).map(|index| {
            let at = seed + index;
            collection_tile(
                (key, index),
                CoverKind::Album,
                1.,
                sample::collection(at),
                sample::artist(at),
                ui.open(Page::Collection(at)),
            )
            .w(rem(COLLECTION_WIDTH))
            .flex_shrink_0()
            .child(media_menu(ui, (key, index), Kind::Collection))
            .into_any_element()
        }),
    )
}

pub fn video_shelf(ui: &Ui, key: &'static str, title: &'static str, seed: usize) -> Div {
    shelf(
        ui,
        key,
        header(title),
        8.,
        (0..8).map(|index| {
            let at = seed + index;
            collection_tile(
                (key, index),
                CoverKind::Album,
                16. / 9.,
                sample::video(at),
                sample::artist(at),
                ui.play(Player::Video),
            )
            .w(rem(256. + 16.))
            .flex_shrink_0()
            .child(media_menu(ui, (key, index), Kind::Video))
            .into_any_element()
        }),
    )
}

pub fn playlist_shelf(ui: &Ui, key: &'static str, title: Div, tiles: Vec<Div>, width: f32) -> Div {
    shelf(
        ui,
        key,
        title,
        8.,
        tiles
            .into_iter()
            .map(|tile| tile.w(rem(width + 16.)).flex_shrink_0().into_any_element()),
    )
}

pub fn artist_shelf(ui: &Ui, key: &'static str, title: &'static str) -> Div {
    shelf(
        ui,
        key,
        header(title),
        8.,
        (0..10)
            .map(|index| artist_tile(ui, key, index, 128., Page::Artist(index)).into_any_element()),
    )
}

pub fn shorts_shelf(ui: &Ui, key: &'static str) -> Div {
    shelf(
        ui,
        key,
        header("Shorts"),
        0.,
        (0..14).map(|index| {
            div()
                .relative()
                .w(rem(160.))
                .h(rem(284.))
                .mr(rem(ITEM_GAP))
                .flex_shrink_0()
                .child(short_card(index))
                .child(tap(
                    (key, index),
                    sample::short(index),
                    all(CONTAINER_CORNER),
                    ui.play(Player::Shorts),
                ))
                .into_any_element()
        }),
    )
}

/// Songs in columns of four rows.
pub fn song_shelf(ui: &Ui, key: &'static str, title: Div) -> Div {
    const ROWS: usize = 4;
    // The next column shows a little, so the shelf looks like it goes on.
    let width = (ui.content() - 24.).min(if ui.width >= MEDIUM {
        400.
    } else {
        LIST_MAX_WIDTH
    });
    shelf(
        ui,
        key,
        title,
        0.,
        (0..5).map(|page| {
            div()
                .w(rem(width))
                .mr(rem(ITEM_GAP))
                .flex_shrink_0()
                .child(segments(ROWS, 1, |index, corners| {
                    song_row(ui, key, page * ROWS + index, corners)
                }))
                .into_any_element()
        }),
    )
}
