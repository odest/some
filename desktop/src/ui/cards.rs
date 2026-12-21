use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{
    app::Player,
    art::{Art, picture},
    sample,
};

/// A dark label in the corner of a picture, such as a video's length.
pub fn tag(label: impl Into<SharedString>) -> Div {
    type_role(div(), TypeRole::LabelMedium)
        .absolute()
        .right(rem(6.))
        .bottom(rem(6.))
        .px(rem(6.))
        .py(rem(2.))
        .rounded(rem(8.))
        .bg(Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.7,
        })
        .text_color(white())
        .child(label.into())
}

/// The columns `min` dp wide cards take in `width` dp.
pub fn card_columns(width: f32, min: f32) -> usize {
    (((width + ITEM_GAP) / (min + ITEM_GAP)) as usize).max(1)
}

pub fn card_grid(columns: usize) -> Div {
    div()
        .w_full()
        .grid()
        .grid_cols(columns as u16)
        .gap(rem(ITEM_GAP))
}

/// `count` videos in as many columns as fit.
pub fn video_grid(ui: &Ui, id: &'static str, count: usize) -> Div {
    let columns = card_columns(ui.content(), VIDEO_CARD_MIN);
    let width = (ui.content() + ITEM_GAP) / columns as f32 - ITEM_GAP;
    card_grid(columns).children((0..count).map(|index| video_card(ui, id, index, width)))
}

/// A video `width` dp wide: its thumbnail, the channel's picture over the thumbnail's edge, and
/// the title.
fn video_card(ui: &Ui, id: &'static str, index: usize, width: f32) -> Div {
    const AVATAR: f32 = 56.;
    const RING: f32 = 4.;
    const OVERLAP: f32 = 24.;
    let live = index % 7 == 3;
    let thumbnail_height = (width - 16.) * 9. / 16.;
    column()
        .relative()
        .min_w_0()
        .p(rem(8.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            (id, index),
            sample::video(index),
            all(CONTAINER_CORNER),
            ui.play(Player::Video),
        ))
        .child(
            cover(Art::Wide, CARD_COVER_CORNER)
                .w_full()
                .h(rem(thumbnail_height))
                .child(if live {
                    tag("LIVE")
                        .bg(color(ColorRole::ERROR))
                        .text_color(color(ColorRole::ON_ERROR))
                } else {
                    tag(sample::duration(index))
                }),
        )
        .child(
            row()
                .px(rem(8.))
                .gap(rem(12.))
                .h(rem(AVATAR + 2. * RING - OVERLAP))
                .items_end()
                .child(
                    div()
                        .relative()
                        .flex_shrink_0()
                        .p(rem(RING))
                        .rounded_full()
                        .bg(color(ColorRole::SURFACE_CONTAINER))
                        .occlude()
                        .child(avatar(index, AVATAR))
                        .child(tap(
                            ("channel-of", index),
                            sample::channel(index),
                            all(AVATAR),
                            ui.open(Page::Channel(index)),
                        )),
                )
                .child(
                    line(
                        TypeRole::TitleSmall,
                        ColorRole::ON_SURFACE_VARIANT,
                        sample::channel(index),
                    )
                    .flex_1()
                    .pb(rem(8.)),
                ),
        )
        .child(
            column()
                .px(rem(8.))
                .pt(rem(4.))
                .pb(rem(8.))
                .gap(rem(4.))
                .child(
                    // Two lines whatever the title, so the cards of a line end together.
                    text(
                        TypeRole::TitleMedium,
                        ColorRole::ON_SURFACE,
                        sample::video(index),
                    )
                    .min_h(TypeRole::TitleMedium.scale().line_height * 2.)
                    .line_clamp(2)
                    .text_ellipsis(),
                )
                .child(if live {
                    row()
                        .gap(rem(6.))
                        .child(
                            div()
                                .size(rem(8.))
                                .rounded_full()
                                .bg(color(ColorRole::ERROR)),
                        )
                        .child(line(
                            TypeRole::BodyMedium,
                            ColorRole::ON_SURFACE_VARIANT,
                            "1.2K watching",
                        ))
                } else {
                    line(
                        TypeRole::BodyMedium,
                        ColorRole::ON_SURFACE_VARIANT,
                        sample::video_details(index),
                    )
                }),
        )
        .child(media_menu(ui, (id, index), Kind::Video))
}

/// A Short: its picture with the title and views on its foot.
pub fn short_card(index: usize) -> Div {
    div()
        .relative()
        .size_full()
        .child(
            picture(Art::Wide)
                .size_full()
                .rounded(rem(CONTAINER_CORNER)),
        )
        .child(
            column()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(relative(0.5))
                .justify_end()
                .p(rem(12.))
                .rounded_b(rem(CONTAINER_CORNER))
                .bg(linear_gradient(
                    0.,
                    linear_color_stop(hsla(0., 0., 0., 0.8), 0.),
                    linear_color_stop(hsla(0., 0., 0., 0.), 1.),
                ))
                .child(
                    type_role(div(), TypeRole::TitleSmall)
                        .text_color(white())
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(sample::short(index)),
                )
                .child(
                    type_role(div(), TypeRole::BodySmall)
                        .text_color(white().opacity(0.8))
                        .truncate()
                        .child("1.4M views"),
                ),
        )
}

pub fn shorts_grid(ui: &Ui, id: &'static str, count: usize) -> Div {
    let columns = card_columns(ui.content(), 160.);
    card_grid(columns).children((0..count).map(|index| {
        div()
            .relative()
            .aspect_ratio(9. / 16.)
            .child(short_card(index))
            .child(tap(
                (id, index),
                sample::short(index),
                all(CONTAINER_CORNER),
                ui.play(Player::Shorts),
            ))
    }))
}

/// What a collection's cover shows.
#[derive(Clone, Copy)]
pub enum CoverKind {
    Album,
    /// A playlist, drawn as a stack with its length.
    Stack(&'static str),
    /// One of the app's own collections.
    Icon(&'static str),
    /// Makes a playlist.
    Create,
}

/// A collection in a shelf or a grid. `aspect` is its cover's width over its height.
pub fn collection_tile(
    id: impl Into<ElementId>,
    kind: CoverKind,
    aspect: f32,
    title: impl Into<SharedString>,
    details: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let title = title.into();
    let details = details.into();
    let art = if aspect > 1. {
        Art::WideSmall
    } else {
        Art::Square
    };
    let sheet = |inset: f32, role: ColorRole| {
        div()
            .absolute()
            .top_0()
            .left(rem(inset))
            .right(rem(inset))
            .h(rem(24.))
            .rounded_t(rem(12.))
            .bg(color(role))
    };
    let symbol_cover = |symbol: &'static str, size: f32, ink: ColorRole| {
        row()
            .size_full()
            .justify_center()
            .rounded(rem(COVER_CORNER))
            .child(glyph(filled(symbol), size, ink))
    };
    let face = div()
        .relative()
        .w_full()
        .aspect_ratio(aspect)
        .map(|face| match kind {
            CoverKind::Album => face.child(picture(art).size_full().rounded(rem(COVER_CORNER))),
            CoverKind::Stack(count) => face
                .child(sheet(16., ColorRole::OUTLINE_VARIANT))
                .child(sheet(8., ColorRole::OUTLINE).top(rem(4.)))
                .child(
                    div()
                        .absolute()
                        .top(rem(8.))
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .child(picture(art).size_full().rounded(rem(COVER_CORNER)))
                        .child(tag(count)),
                ),
            CoverKind::Icon(symbol) => face.child(
                symbol_cover(symbol, 48., ColorRole::ON_PRIMARY_CONTAINER)
                    .bg(color(ColorRole::PRIMARY_CONTAINER)),
            ),
            CoverKind::Create => face.child(
                symbol_cover("add", 40., ColorRole::ON_SURFACE_VARIANT)
                    .border_2()
                    .border_dashed()
                    .border_color(color(ColorRole::OUTLINE_VARIANT)),
            ),
        });
    column()
        .relative()
        .min_w_0()
        .p(rem(8.))
        .gap(rem(8.))
        .child(face)
        .child(
            column()
                .w_full()
                .px(rem(4.))
                .child(line(
                    TypeRole::TitleSmall,
                    ColorRole::ON_SURFACE,
                    title.clone(),
                ))
                .child(line(
                    TypeRole::BodySmall,
                    ColorRole::ON_SURFACE_VARIANT,
                    details,
                )),
        )
        .child(tap(id, title, all(COVER_CORNER + 8.), on_click))
}

/// An artist or a channel: a shaped picture over its name.
pub fn artist_tile(ui: &Ui, id: &'static str, index: usize, side: f32, page: Page) -> Div {
    let name = match page {
        Page::Artist(_) => sample::artist(index),
        _ => sample::channel(index),
    };
    column()
        .relative()
        .flex_shrink_0()
        .items_center()
        .w(rem(side + 16.))
        .p(rem(8.))
        .gap(rem(8.))
        .child(avatar(index, side))
        .child(line(TypeRole::LabelLarge, ColorRole::ON_SURFACE, name).text_center())
        .child(tap(
            (id, index),
            name,
            all(COVER_CORNER + 8.),
            ui.open(page),
        ))
}
