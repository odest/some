use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{app::Player, dimens::*, sample, ui::*};

pub fn page(ui: &Ui, seed: usize) -> Div {
    let wide = ui.is_expanded();
    let action = |id: &'static str, variant, symbol, label: &'static str| {
        material_button(id, variant)
            .button_size(ButtonSize::Medium)
            .icon(icon(symbol))
            .child(label)
            .on_click(ui.play(Player::Music))
    };
    let shuffle = action(
        "shuffle-artist",
        ButtonVariant::Filled,
        "shuffle",
        "Shuffle",
    );
    let mix = action("mix-artist", ButtonVariant::Tonal, "radio", "Mix");
    let name = text(
        TypeRole::HeadlineLarge,
        ColorRole::ON_SURFACE,
        sample::artist(seed),
    )
    .line_clamp(2)
    .text_ellipsis();
    let audience = text(
        TypeRole::BodyLarge,
        ColorRole::ON_SURFACE_VARIANT,
        "2.4M monthly audience",
    );
    let about = if wide {
        row()
            .w_full()
            .gap(rem(32.))
            .child(avatar(seed, 200.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(rem(16.))
                    .child(column().gap(rem(4.)).child(name).child(audience))
                    .child(row().gap(rem(ITEM_GAP)).child(shuffle).child(mix)),
            )
    } else {
        column()
            .w_full()
            .items_center()
            .gap(rem(16.))
            .child(avatar(seed, 200.))
            .child(
                column()
                    .items_center()
                    .gap(rem(4.))
                    .child(name.text_center())
                    .child(audience),
            )
            .child(
                row()
                    .w_full()
                    .gap(rem(ITEM_GAP))
                    .child(div().flex_1().child(shuffle.w_full()))
                    .child(div().flex_1().child(mix.w_full())),
            )
    };
    let columns = row_columns(ui.content());
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(
            column()
                .w_full()
                .child(row().h(rem(64.)).child(back_button(ui)))
                .child(about),
        )
        .child(
            column()
                .w_full()
                .gap(rem(4.))
                .child(header("Songs"))
                .child(segments(
                    if columns == 1 { 5 } else { 6 },
                    columns,
                    |index, corners| song_row(ui, "artist-song", index, corners),
                )),
        )
        .child(collection_shelf(ui, "artist-albums", "Albums", 2))
        .child(collection_shelf(ui, "artist-singles", "Singles", 4))
        .child(video_shelf(ui, "artist-videos", "Videos", 0))
        .child(artist_shelf(ui, "artist-similar", "Fans might also like"));
    scroll_page(ui, "artist", f32::MAX / 4., 0., content)
}
