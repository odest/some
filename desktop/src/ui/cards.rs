use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{
    app::Player,
    art::{Art, picture, shape},
    sample,
};

/// A label on a cover.
pub fn cover_badge(label: impl Into<SharedString>, symbol: Option<&'static str>) -> Div {
    type_role(row(), TypeRole::LabelMedium)
        .absolute()
        .right(rem(8.))
        .px(rem(8.))
        .py(rem(4.))
        .gap(rem(4.))
        .rounded(rem(8.))
        .bg(black().opacity(0.7))
        .text_color(white())
        .children(symbol.map(|symbol| filled(symbol).size(rem(16.)).color(white())))
        .child(label.into())
}

/// A video's length, at the end of its cover's foot.
pub fn length_badge(index: usize) -> Div {
    cover_badge(sample::duration(index), None).bottom(rem(8.))
}

pub fn live_badge() -> Div {
    cover_badge("LIVE", None)
        .bottom(rem(8.))
        .bg(color(ColorRole::ERROR))
        .text_color(color(ColorRole::ON_ERROR))
}

pub fn count_badge(videos: usize) -> Div {
    let label = if videos == 1 {
        "1 video".to_owned()
    } else {
        format!("{videos} videos")
    };
    cover_badge(label, Some("playlist_play")).top(rem(8.))
}

/// The columns `min` dp wide cards take in `width` dp.
pub fn card_columns(width: f32, min: f32) -> usize {
    (((width + ITEM_GAP) / (min + ITEM_GAP)) as usize).max(1)
}

/// The `count` cards of `list` at least `min` dp wide, in as many columns as fit. `draw` gets the
/// number of columns.
pub fn card_grid(
    ui: &Ui,
    list: &'static str,
    min: f32,
    count: usize,
    draw: impl Fn(usize, usize) -> Div,
) -> Div {
    let columns = card_columns(ui.content(), min);
    div()
        .w_full()
        .grid()
        .grid_cols(columns as u16)
        .gap(rem(ITEM_GAP))
        .children((0..count).map(|index| {
            ui.lazy(list, columns, index, None, || {
                draw(index, columns).min_w_0()
            })
        }))
}

/// What a cover shows.
#[derive(Clone, Copy)]
pub enum Face {
    Art,
    /// One of the app's own collections.
    Icon(&'static str),
    /// Makes a playlist.
    Create,
}

/// A cover as wide as its parent, `aspect` times as wide as high.
#[derive(Clone, Copy)]
pub struct Cover {
    pub face: Face,
    pub aspect: f32,
    pub corner: f32,
    /// Draws the edges of more covers behind it, as a playlist of videos has.
    pub stacked: bool,
    /// Keeps the room of those edges, to line up with stacked covers beside it.
    pub below_stack: bool,
}

impl Cover {
    pub fn square(face: Face) -> Self {
        Self {
            face,
            aspect: 1.,
            corner: COVER_CORNER,
            stacked: false,
            below_stack: false,
        }
    }

    pub fn wide(face: Face) -> Self {
        Self {
            aspect: 16. / 9.,
            ..Self::square(face)
        }
    }

    pub fn stack(face: Face) -> Self {
        Self {
            stacked: true,
            ..Self::wide(face)
        }
    }

    pub fn corner(self, corner: f32) -> Self {
        Self { corner, ..self }
    }

    /// The cover, with `badges` on it.
    pub fn draw(self, checked: bool, badges: impl IntoIterator<Item = Div>) -> Div {
        const STACK: f32 = 8.;
        let edge = |inset: f32, top: f32, role: ColorRole| {
            div()
                .absolute()
                .top(rem(top))
                .left(rem(inset))
                .right(rem(inset))
                .h(rem(2. * self.corner))
                .rounded_t(rem(self.corner))
                .bg(color(role))
        };
        let symbol = |symbol: &'static str, size: f32, ink: ColorRole| {
            row()
                .size_full()
                .justify_center()
                .rounded(rem(self.corner))
                .child(glyph(
                    if symbol == "folder" {
                        icon(symbol)
                    } else {
                        filled(symbol)
                    },
                    size,
                    ink,
                ))
        };
        let art = if self.aspect > 1. {
            Art::Wide
        } else {
            Art::Square
        };
        let face = match self.face {
            Face::Art => div()
                .size_full()
                .child(picture(art).size_full().rounded(rem(self.corner))),
            Face::Icon(name) => symbol(name, 64., ColorRole::ON_PRIMARY_CONTAINER)
                .bg(color(ColorRole::PRIMARY_CONTAINER)),
            Face::Create => symbol("add", 24., ColorRole::ON_SURFACE_VARIANT)
                .relative()
                .child(dashed_outline(self.corner)),
        };
        div()
            .relative()
            .w_full()
            .when(self.stacked || self.below_stack, |cover| {
                cover.pt(rem(STACK))
            })
            .when(self.stacked, |cover| {
                cover
                    .child(edge(16., 0., ColorRole::SURFACE_CONTAINER_HIGHEST))
                    .child(edge(8., STACK / 2., ColorRole::OUTLINE_VARIANT))
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .aspect_ratio(self.aspect)
                    .child(face)
                    .children(badges)
                    .when(checked, |face| face.child(checked_overlay(self.corner))),
            )
    }
}

/// A collection or a video in a shelf or a grid: its cover over its title.
pub fn cover_tile(
    ui: &Ui,
    item: Item,
    cover: Cover,
    badges: impl IntoIterator<Item = Div>,
    title: impl Into<SharedString>,
    details: Option<SharedString>,
    on_click: impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static,
) -> Div {
    let title = title.into();
    column()
        .relative()
        .min_w_0()
        .gap(rem(8.))
        .pb(rem(4.))
        .child(cover.draw(ui.is_checked(item), badges))
        .child(
            column()
                .w_full()
                .px(rem(4.))
                .child(line(
                    TypeRole::TitleSmall,
                    ColorRole::ON_SURFACE,
                    title.clone(),
                ))
                .children(details.map(|details| {
                    line(TypeRole::BodySmall, ColorRole::ON_SURFACE_VARIANT, details)
                })),
        )
        .child(tap(
            item.id(),
            title,
            all(COVER_CORNER),
            ui.press(item, on_click),
        ))
        .child(item_menu(ui, item))
}

/// What a card says under its cover.
pub struct CardText {
    pub title: SharedString,
    pub details: SharedString,
    /// The channel whose picture lies over the cover's edge.
    pub channel: Option<usize>,
    pub live: bool,
}

impl CardText {
    pub fn new(title: impl Into<SharedString>, details: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            details: details.into(),
            channel: None,
            live: false,
        }
    }
}

/// A video, or a playlist of them, in a grid.
pub fn cover_card(
    ui: &Ui,
    item: Item,
    columns: usize,
    cover: Cover,
    badge: Div,
    words: CardText,
    on_click: impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static,
) -> Div {
    let title_height = TypeRole::TitleMedium.scale().line_height * 2.;
    column()
        .relative()
        .p(rem(8.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            item.id(),
            words.title.clone(),
            all(CONTAINER_CORNER),
            ui.press(item, on_click),
        ))
        .child(
            cover
                .corner(CARD_COVER_CORNER)
                .draw(ui.is_checked(item), [badge]),
        )
        .child(match words.channel {
            Some(channel) => channel_line(ui, item, channel),
            None => div().h(rem(8.)),
        })
        .child(
            column()
                .px(rem(8.))
                .pt(rem(4.))
                .pb(rem(8.))
                .gap(rem(4.))
                .child(
                    text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, words.title)
                        // Two lines whatever the title, so the cards of a line end together.
                        .when(columns > 1, |title| title.min_h(title_height))
                        .line_clamp(2)
                        .text_ellipsis(),
                )
                .when(!words.details.is_empty(), |column| {
                    column.child(
                        row()
                            .gap(rem(6.))
                            .when(words.live, |details| {
                                details.child(
                                    div()
                                        .size(rem(8.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(color(ColorRole::ERROR)),
                                )
                            })
                            .child(line(
                                TypeRole::BodyMedium,
                                ColorRole::ON_SURFACE_VARIANT,
                                words.details,
                            )),
                    )
                }),
        )
        .child(item_menu(ui, item))
}

/// A channel's picture, half over the cover above it, and its name.
fn channel_line(ui: &Ui, item: Item, channel: usize) -> Div {
    const AVATAR: f32 = 48.;
    const RING: f32 = 4.;
    const OVERLAP: f32 = 24.;
    row()
        .px(rem(4.))
        .gap(rem(8.))
        .h(rem(AVATAR + 2. * RING - OVERLAP))
        .items_end()
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .p(rem(RING))
                .block_mouse_except_scroll()
                .child(
                    div().absolute().inset_0().child(
                        MaterialShape::new((item.id(), "ring"), shape(channel))
                            .size(AVATAR + 2. * RING)
                            .color(ColorRole::SURFACE_CONTAINER),
                    ),
                )
                .child(avatar(channel, AVATAR).relative())
                .child(tap(
                    (item.id(), "channel"),
                    sample::channel(channel),
                    all(AVATAR),
                    ui.open(Page::Channel(channel)),
                )),
        )
        .child(
            line(
                TypeRole::TitleSmall,
                ColorRole::ON_SURFACE_VARIANT,
                sample::channel(channel),
            )
            .flex_1()
            .pb(rem(6.)),
        )
}

/// A YouTube video, or a live stream.
pub fn video_card(ui: &Ui, item: Item, columns: usize, live: bool) -> Div {
    let index = item.index;
    cover_card(
        ui,
        item,
        columns,
        Cover::wide(Face::Art),
        if live {
            live_badge()
        } else {
            length_badge(index)
        },
        CardText {
            title: sample::video(index).into(),
            details: if live {
                sample::watching(index)
            } else {
                sample::video_details(index)
            }
            .into(),
            channel: Some(index),
            live,
        },
        |app, cx| app.play(Player::Video, cx),
    )
}

/// `count` videos in as many columns as fit.
pub fn video_grid(ui: &Ui, list: &'static str, count: usize) -> Div {
    card_grid(ui, list, VIDEO_CARD_MIN, count, |index, columns| {
        let item = Item::new(list, index, Kind::Video).of(Select::Videos, count);
        video_card(ui, item, columns, false)
    })
}

/// A playlist of videos in a grid.
pub fn playlist_card(
    ui: &Ui,
    item: Item,
    columns: usize,
    face: Face,
    videos: usize,
    words: CardText,
    page: Page,
) -> Div {
    cover_card(
        ui,
        item,
        columns,
        Cover::stack(face),
        count_badge(videos),
        words,
        move |app, _| app.open(page),
    )
}

/// A Short: its picture with the title on its foot, and the views where `views` asks for them.
pub fn short_card(ui: &Ui, list: &'static str, index: usize, views: bool) -> Div {
    div()
        .relative()
        .child(picture(Art::Wide).size_full().rounded(rem(COVER_CORNER)))
        .child(
            column()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(relative(0.5))
                .justify_end()
                .p(rem(12.))
                .rounded_b(rem(COVER_CORNER))
                .bg(image_shade())
                .child(
                    type_role(div(), TypeRole::TitleSmall)
                        .text_color(white())
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(sample::short(index)),
                )
                .when(views, |foot| {
                    foot.child(
                        type_role(div(), TypeRole::BodySmall)
                            .text_color(white())
                            .truncate()
                            .child("1.4M views"),
                    )
                }),
        )
        .child(tap(
            (list, index),
            sample::short(index),
            all(COVER_CORNER),
            ui.play(Player::Shorts),
        ))
        .child(item_menu(ui, Item::new(list, index, Kind::Video)))
}

/// Clear to dark, under text at a picture's foot.
pub fn image_shade() -> Background {
    linear_gradient(
        0.,
        linear_color_stop(black().opacity(0.8), 0.),
        linear_color_stop(black().opacity(0.), 1.),
    )
}

/// An artist or a channel: a shaped picture over its name.
pub fn artist_tile(ui: &Ui, list: &'static str, index: usize, side: f32, page: Page) -> Div {
    let (name, role) = match page {
        Page::Channel(_) => (sample::channel(index), TypeRole::LabelMedium),
        _ => (sample::artist(index), TypeRole::TitleSmall),
    };
    column()
        .relative()
        .flex_shrink_0()
        .items_center()
        .w(rem(side))
        .gap(rem(8.))
        .pb(rem(4.))
        .child(avatar(index, side))
        .child(line(role, ColorRole::ON_SURFACE, name).text_center())
        .child(tap((list, index), name, all(COVER_CORNER), ui.open(page)))
}
