use std::ops::Range;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{music::Song, youtube::Video};

use super::*;
use crate::{
    media::{self, By, Items, Kind, Media},
    pictures::{Form, picture, shape},
    words,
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

/// A video's length, or that it is live, at the end of its cover's foot.
pub fn video_badge(video: &Video) -> Option<Div> {
    if video.live {
        return Some(live_badge());
    }
    let length = words::length(video.seconds?);
    Some(cover_badge(length, None).bottom(rem(8.)))
}

pub fn live_badge() -> Div {
    cover_badge(texts::live_badge(), None)
        .bottom(rem(8.))
        .bg(color(ColorRole::ERROR))
        .text_color(color(ColorRole::ON_ERROR))
}

pub fn count_badge(videos: u64) -> Div {
    cover_badge(texts::video_count(videos), Some("playlist_play")).bottom(rem(8.))
}

/// The columns `min` dp wide cards take in `width` dp.
pub fn card_columns(width: f32, min: f32) -> usize {
    (((width + CARD_GAP) / (min + CARD_GAP)) as usize).max(1)
}

/// `min` for a grid of collections, or less where only one of their large cards would fit a row.
pub fn two_at_least(ui: &Ui, min: f32) -> f32 {
    min.min(card_width(ui.content(), 2))
}

/// How wide each of `columns` cards is in `width` dp.
pub fn card_width(width: f32, columns: usize) -> f32 {
    (width + CARD_GAP) / columns as f32 - CARD_GAP
}

/// The `count` cards of `list` at least `min` dp wide, in as many columns as fit. `draw` gets the
/// width of a card.
pub fn card_grid(
    ui: &Ui,
    list: &'static str,
    min: f32,
    count: usize,
    draw: impl Fn(usize, f32) -> Div,
) -> Div {
    grid(ui, list, min, 0..count, (CARD_GAP, GROUP_GAP), draw)
}

/// The `count` rows of `list` at least `min` dp wide, in as many columns as fit.
pub fn row_grid(
    ui: &Ui,
    list: &'static str,
    min: f32,
    count: usize,
    draw: impl Fn(usize) -> Div,
) -> Div {
    let gap = (ITEM_GAP, ITEM_GAP);
    grid(ui, list, min, 0..count, gap, |index, _| draw(index))
}

/// The [`cover_card`]s of `list` at `indices`, as [`card_grid`]. On a phone's layout, where they have a
/// ground, they are closer together.
pub fn cover_card_grid(
    ui: &Ui,
    list: &'static str,
    min: f32,
    indices: Range<usize>,
    draw: impl Fn(usize) -> Div,
) -> Div {
    let gap = if ui.wide {
        (CARD_GAP, GROUP_GAP)
    } else {
        (ITEM_GAP, ITEM_GAP)
    };
    grid(ui, list, min, indices, gap, |index, _| draw(index))
}

fn grid(
    ui: &Ui,
    list: &'static str,
    min: f32,
    indices: Range<usize>,
    (gap_x, gap_y): (f32, f32),
    draw: impl Fn(usize, f32) -> Div,
) -> Div {
    const ROWS: usize = 4;
    // One large card would fill a wide window's page, which is not that high.
    let min = if ui.wide { two_at_least(ui, min) } else { min };
    let columns = card_columns(ui.content(), min);
    let width = card_width(ui.content(), columns);
    ui.blocks(list, columns, indices, ROWS, gap_y, |indices| {
        div()
            .w_full()
            .grid()
            .grid_cols(columns as u16)
            .gap_x(rem(gap_x))
            .gap_y(rem(gap_y))
            .children(
                indices.map(|index| {
                    ui.lazy(list, columns, index, None, || draw(index, width).min_w_0())
                }),
            )
    })
}

/// What a cover shows.
#[derive(Clone)]
pub enum Face {
    /// The picture at this address
    Picture(Option<String>),
    /// The same for a square cover, which is shown whole in a wide room
    Square(Option<String>),
    /// The first four songs of a playlist
    Mosaic(Vec<Option<String>>),
    /// One of the app's own collections, or something without a picture
    Icon(&'static str),
    /// A symbol in a dashed outline, where something could be
    Room(&'static str),
}

impl Face {
    /// The picture of `media`, or a symbol for one of the app's own lists and for a song without one.
    pub fn of(media: &Media) -> Self {
        match media {
            Media::Own(own) => own.kept.face(&own.covers),
            Media::Videos(list) if list.square => Self::Square(list.thumbnail.clone()),
            Media::Song(Song { cover: None, .. }) => Self::Icon("music_note"),
            _ => Self::Picture(media.picture().map(str::to_owned)),
        }
    }
}

/// The room over a cover for the edges of the covers behind it.
const STACK: f32 = 8.;

/// A cover as wide as its parent, `aspect` times as wide as high.
#[derive(Clone)]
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

    /// How far down the cover starts.
    fn top(&self) -> f32 {
        if self.stacked || self.below_stack {
            STACK
        } else {
            0.
        }
    }

    pub fn corner(self, corner: f32) -> Self {
        Self { corner, ..self }
    }

    /// The cover, with `badges` on it.
    pub fn draw(self, checked: bool, badges: impl IntoIterator<Item = Div>) -> Div {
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
        let badges: Vec<Div> = badges.into_iter().collect();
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
        let face = match &self.face {
            Face::Square(url) if self.aspect > 1. => row()
                .size_full()
                .justify_center()
                .rounded(rem(self.corner))
                .bg(color(ColorRole::SURFACE_CONTAINER_HIGHEST))
                .child(cover(url.as_deref(), 0.).h_full().aspect_ratio(1.)),
            Face::Picture(url) | Face::Square(url) => div()
                .size_full()
                .child(cover(url.as_deref(), self.corner).size_full()),
            Face::Mosaic(urls) => mosaic(urls, self.corner),
            // A low cover has its icon clear of the badge in its corner.
            Face::Icon(name) if self.aspect > 1. && !badges.is_empty() => {
                symbol(name, 48., ColorRole::ON_PRIMARY_CONTAINER)
                    .pb(rem(20.))
                    .bg(color(ColorRole::PRIMARY_CONTAINER))
            }
            Face::Icon(name) => symbol(name, 64., ColorRole::ON_PRIMARY_CONTAINER)
                .bg(color(ColorRole::PRIMARY_CONTAINER)),
            Face::Room(name) => symbol(name, 24., ColorRole::ON_SURFACE_VARIANT)
                .relative()
                .child(dashed_outline(self.corner)),
        };
        div()
            .relative()
            .w_full()
            .pt(rem(self.top()))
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

/// Four square pictures in two rows, in corners of `corner` dp.
fn mosaic(urls: &[Option<String>], corner: f32) -> Div {
    let quarter = |index: usize| {
        let round = |at: usize| if at == index { corner } else { 0. };
        let corners = Corners {
            top_left: round(0),
            top_right: round(1),
            bottom_left: round(2),
            bottom_right: round(3),
        };
        let url = urls.get(index).and_then(Option::as_deref);
        div().size_full().child(picture(url, Form::Plain, corners))
    };
    div()
        .size_full()
        .grid()
        .grid_cols(2)
        .grid_rows(2)
        .children((0..4).map(quarter))
}

/// The cover a row starts with, `side` dp large.
pub fn row_cover(face: &Face, side: f32) -> Div {
    const CORNER: f32 = 12.;
    let ground = div().size(rem(side)).flex_shrink_0();
    match face {
        Face::Picture(url) | Face::Square(url) => cover(url.as_deref(), CORNER).size(rem(side)),
        Face::Mosaic(urls) => ground.child(mosaic(urls, CORNER)),
        Face::Icon(name) => ground
            .flex()
            .items_center()
            .justify_center()
            .rounded(rem(CORNER))
            .bg(color(ColorRole::PRIMARY_CONTAINER))
            .child(glyph(icon(name), 24., ColorRole::ON_PRIMARY_CONTAINER)),
        Face::Room(_) => ground.relative().child(dashed_outline(CORNER)),
    }
}

/// The `cover` of `item` with its `badge`, and what is done with the item over them.
fn face(ui: &Ui, item: &Item, cover: Cover, badge: Option<Div>) -> Div {
    let saved = saving_overlay(ui, item, cover.corner);
    cover.draw(ui.is_checked(item), badge.into_iter().chain(saved))
}

/// Something in a shelf or a grid: its cover over its title and its `details`.
pub fn cover_tile(
    ui: &Ui,
    item: &Item,
    cover: Cover,
    badge: Option<Div>,
    details: Option<SharedString>,
) -> Div {
    let title = item.media().title();
    let (aspect, top) = (cover.aspect, cover.top());
    column()
        .relative()
        .min_w_0()
        .gap(rem(8.))
        .pb(rem(4.))
        .child(face(ui, item, cover, badge))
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
        .child(tap(item.id(), title, all(COVER_CORNER), ui.press(item)))
        .child(item_menu(ui, item))
        .children(cover_buttons(ui, item, aspect, top))
}

/// What a card says under its cover.
pub struct CardText {
    pub title: SharedString,
    pub details: SharedString,
    /// The channel whose picture and name it has.
    pub channel: Option<By>,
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

/// A video, or a playlist of them, in a grid: its cover, and under it the channel's picture
/// beside the title, the channel's name, and the details. On a phone's layout it is a
/// [`grounded_card`]; beside others in a wide window the covers set the cards apart, and a ground
/// shows only under the pointer.
pub fn cover_card(ui: &Ui, item: &Item, cover: Cover, badge: Option<Div>, words: CardText) -> Div {
    if !ui.wide {
        return grounded_card(ui, item, cover, badge, words);
    }
    let quiet = |words| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words);
    let (aspect, corner, top) = (cover.aspect, cover.corner, cover.top());
    let channel = words.channel.as_ref();
    column()
        .relative()
        .gap(rem(12.))
        .pb(rem(4.))
        .child(face(ui, item, cover, badge))
        .child(tap(
            item.id(),
            words.title.clone(),
            all(corner),
            ui.press(item),
        ))
        .child(
            row()
                .items_start()
                .gap(rem(12.))
                .px(rem(4.))
                .children(channel.map(|channel| channel_picture(ui, item, channel)))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(
                            text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, words.title)
                                .line_clamp(2)
                                .text_ellipsis(),
                        )
                        .children(channel.map(|channel| quiet(channel.name.clone())))
                        .when(!words.details.is_empty(), |column| {
                            column.child(
                                row()
                                    .gap(rem(6.))
                                    .when(words.live, |details| details.child(live_dot()))
                                    .child(quiet(words.details)),
                            )
                        }),
                ),
        )
        .child(item_menu(ui, item))
        .children(cover_buttons(ui, item, aspect, top))
}

/// Before the viewers of a live stream.
fn live_dot() -> Div {
    div()
        .size(rem(8.))
        .flex_shrink_0()
        .rounded_full()
        .bg(color(ColorRole::ERROR))
}

/// The mobile app's card: a cover on a ground of its own, with the channel's picture reaching up
/// into it, then the title and the details.
fn grounded_card(ui: &Ui, item: &Item, cover: Cover, badge: Option<Div>, words: CardText) -> Div {
    /// The text's distance from the cover's sides.
    const INSET: f32 = 8.;
    let checked = ui.is_checked(item);
    let (ground, ink, quiet) = if checked {
        (
            ColorRole::SECONDARY_CONTAINER,
            ColorRole::ON_SECONDARY_CONTAINER,
            ColorRole::ON_SECONDARY_CONTAINER,
        )
    } else {
        (
            ColorRole::SURFACE_CONTAINER,
            ColorRole::ON_SURFACE,
            ColorRole::ON_SURFACE_VARIANT,
        )
    };
    column()
        .relative()
        // As high as the card beside it.
        .size_full()
        .p(rem(CARD_INSET))
        .pb(rem(12.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ground))
        .child(face(ui, item, cover.corner(CARD_COVER_CORNER), badge))
        .child(tap(
            item.id(),
            words.title.clone(),
            all(CONTAINER_CORNER),
            ui.press(item),
        ))
        .children(
            words
                .channel
                .as_ref()
                .map(|channel| card_channel(ui, item, channel, ground, quiet).ml(rem(INSET))),
        )
        .child(
            column()
                .w_full()
                .px(rem(INSET))
                .pt(rem(8.))
                .gap(rem(4.))
                .child(
                    text(TypeRole::TitleMedium, ink, words.title)
                        .line_clamp(2)
                        .text_ellipsis(),
                )
                .when(!words.details.is_empty(), |column| {
                    column.child(
                        row()
                            .gap(rem(8.))
                            .when(words.live, |details| details.child(live_dot()))
                            .child(line(TypeRole::BodyMedium, quiet, words.details)),
                    )
                }),
        )
        .child(item_menu(ui, item))
}

/// The channel of a [`grounded_card`]: its picture, which a ring of the card's `ground` sets apart
/// from the cover it overlaps, and its name under the cover. They open the channel.
fn card_channel(ui: &Ui, item: &Item, channel: &By, ground: ColorRole, ink: ColorRole) -> Div {
    const SIDE: f32 = 56.;
    const RING: f32 = 4.;
    const OVERLAP: f32 = 24.;
    let picture = div()
        .relative()
        .size(rem(SIDE))
        .flex_shrink_0()
        .child(
            MaterialShape::new((item.id(), "ring"), shape(channel.seed()))
                .size(SIDE)
                .color(ground),
        )
        .child(
            div()
                .absolute()
                .top(rem(RING))
                .left(rem(RING))
                .child(avatar(
                    channel.picture.as_deref(),
                    channel.seed(),
                    SIDE - 2. * RING,
                )),
        );
    row().mt(rem(-OVERLAP)).child(
        row()
            .relative()
            .min_w_0()
            .items_end()
            .gap(rem(8.))
            .child(picture)
            .child(
                text(TypeRole::TitleSmall, ink, channel.name.clone())
                    .truncate()
                    .pb(rem(6.))
                    .pr(rem(8.)),
            )
            .map(|row| match channel.page() {
                None => row,
                // Under the cover, the part that is seen to belong to the name.
                Some(page) => row.block_mouse_except_scroll().child(
                    div().absolute().inset_0().top(rem(OVERLAP)).child(tap(
                        (item.id(), "channel"),
                        channel.name.clone(),
                        all(CARD_INSET),
                        ui.open(page),
                    )),
                ),
            }),
    )
}

/// A channel's picture on a card, which opens the channel.
fn channel_picture(ui: &Ui, item: &Item, channel: &By) -> Div {
    const SIDE: f32 = 40.;
    let picture = avatar(channel.picture.as_deref(), channel.seed(), SIDE);
    let Some(page) = channel.page() else {
        return picture;
    };
    div()
        .relative()
        .flex_shrink_0()
        .block_mouse_except_scroll()
        .child(picture)
        .child(tap(
            (item.id(), "channel"),
            channel.name.clone(),
            all(SIDE / 2.),
            ui.open(page),
        ))
}

/// A YouTube video or a live stream, under the name of its channel where `channel` asks for it.
pub fn video_card(ui: &Ui, item: &Item, channel: bool) -> Div {
    let media = item.media();
    let video = media.video();
    let details = video.map(media::details).unwrap_or_default();
    // A channel without a picture is only named, as music videos' are.
    let (channel, details) = match media.channel().filter(|_| channel) {
        Some(by) if by.picture.is_none() && details.is_empty() => (None, by.name),
        Some(by) if by.picture.is_none() => (None, format!("{} · {details}", by.name).into()),
        channel => (channel, details),
    };
    cover_card(
        ui,
        item,
        Cover::wide(Face::of(media)),
        video.and_then(video_badge),
        CardText {
            channel,
            live: video.is_some_and(|video| video.live),
            ..CardText::new(media.title(), details)
        },
    )
}

/// The videos of `list` in as many columns as fit.
pub fn video_grid(ui: &Ui, list: &'static str, videos: &Items) -> Div {
    cover_card_grid(ui, list, VIDEO_CARD_MIN, 0..videos.len(), |index| {
        let item = Item::new(list, index, videos).of(Select::Videos);
        video_card(ui, &item, true)
    })
}

/// A playlist of videos in a grid.
pub fn playlist_card(ui: &Ui, item: &Item) -> Div {
    let media = item.media();
    let (videos, details) = match media {
        Media::Videos(playlist) => {
            let kind = if playlist.mix {
                texts::search_mix()
            } else {
                texts::playlist()
            };
            let details = match &playlist.channel {
                Some(channel) => format!("{kind} · {channel}"),
                None => kind.to_owned(),
            };
            (playlist.videos, details)
        }
        Media::Own(own) => (Some(own.count as u64), String::new()),
        _ => (None, String::new()),
    };
    cover_card(
        ui,
        item,
        Cover::stack(Face::of(media)),
        videos.map(count_badge),
        CardText::new(media.title(), details),
    )
}

/// A Short: its picture with the title on its foot, and the views where `views` asks for them.
pub fn short_card(ui: &Ui, item: &Item, views: bool) -> Div {
    let title = item.media().title();
    let views = item.media().video().filter(|_| views);
    let views = views.and_then(|short| short.views).map(words::views);
    div()
        .relative()
        .child(cover(item.media().picture(), COVER_CORNER).size_full())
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
                        .child(title.clone()),
                )
                .children(views.map(|views| {
                    type_role(div(), TypeRole::BodySmall)
                        .text_color(white())
                        .truncate()
                        .child(views)
                })),
        )
        .child(tap(item.id(), title, all(COVER_CORNER), {
            let item = item.clone();
            ui.act(move |app, _, cx| app.play_short(&item, cx))
        }))
        .child(item_menu(ui, item))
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
pub fn artist_tile(ui: &Ui, item: &Item, side: f32) -> Div {
    let role = if item.kind() == Kind::Channel {
        TypeRole::LabelMedium
    } else {
        TypeRole::TitleSmall
    };
    let name = item.media().title();
    column()
        .relative()
        .flex_shrink_0()
        .items_center()
        .w(rem(side))
        .gap(rem(8.))
        .pb(rem(4.))
        .child(shaped(item.media(), side))
        .child(line(role, ColorRole::ON_SURFACE, name.clone()).text_center())
        .child(tap(item.id(), name, all(COVER_CORNER), ui.press(item)))
}
