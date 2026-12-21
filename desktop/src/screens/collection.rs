//! A collection of songs and a playlist of videos: what it is, and what is in it. Side by side
//! where there is room, as a list and its details are on large screens.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Player, SomeApp},
    art::{Art, picture},
    dimens::*,
    sample,
    ui::*,
};

pub fn music(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    const SONGS: usize = 18;
    let wide = ui.is_expanded();
    let about = column()
        .w_full()
        .items_center()
        .gap(rem(16.))
        .child(cover(Art::Square, HERO_CORNER).size(rem(if wide { 280. } else { 248. })))
        .child(
            column()
                .w_full()
                .items_center()
                .gap(rem(4.))
                .child(
                    text(
                        TypeRole::HeadlineLarge,
                        ColorRole::ON_SURFACE,
                        sample::collection(seed),
                    )
                    .text_center()
                    .line_clamp(2)
                    .text_ellipsis(),
                )
                .child(
                    line(
                        TypeRole::TitleMedium,
                        ColorRole::ON_SURFACE_VARIANT,
                        sample::artist(seed),
                    )
                    .text_center(),
                )
                .child(text(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    "18 songs",
                )),
        )
        .child(play_actions(app, ui, Player::Music));
    let songs = segments(SONGS, 1, |index, corners| {
        song_row(ui, "track", index, corners)
    });
    let queue = IconButton::new("queue-all", icon("queue_music"), "Add to queue")
        .on_click(ui.act(|app, _, cx| app.say("Added to queue", cx)));
    layout(ui, "collection", Some(queue), about, songs)
}

pub fn videos(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    let about = column()
        .w_full()
        .gap(rem(16.))
        .child(
            cover(Art::Wide, HERO_CORNER)
                .w_full()
                .aspect_ratio(16. / 9.),
        )
        .child(
            text(
                TypeRole::HeadlineMedium,
                ColorRole::ON_SURFACE,
                sample::collection(seed),
            )
            .line_clamp(2)
            .text_ellipsis(),
        )
        .child(
            row()
                .relative()
                .w_full()
                .gap(rem(12.))
                .child(avatar(seed, 32.))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(line(
                            TypeRole::TitleSmall,
                            ColorRole::ON_SURFACE,
                            format!("by {}", sample::channel(seed)),
                        ))
                        .child(line(
                            TypeRole::BodyMedium,
                            ColorRole::ON_SURFACE_VARIANT,
                            "Videos: 16",
                        )),
                )
                .child(tap(
                    "playlist-channel",
                    "Go to channel",
                    all(16.),
                    ui.open(Page::Channel(seed)),
                )),
        )
        .child(play_actions(app, ui, Player::Video));
    let videos = segments(16, 1, |index, corners| {
        video_row(
            ui,
            "playlist-video",
            index,
            corners,
            sample::channel(index).into(),
        )
    });
    layout(ui, "video-playlist", None, about, videos)
}

/// Play all, with shuffle and save beside it.
fn play_actions(app: &SomeApp, ui: &Ui, player: Player) -> Div {
    let saved = app.is_on("collection-saved");
    let round = |id: &'static str, symbol, label: &'static str| {
        IconButton::new(id, symbol, label)
            .variant(IconButtonVariant::Tonal)
            .button_size(ButtonSize::Medium)
    };
    row()
        .w_full()
        .h(rem(PRIMARY_ACTION_HEIGHT))
        .gap(rem(ITEM_GAP))
        .child(
            div().flex_1().child(
                material_button("play-all", ButtonVariant::Filled)
                    .button_size(ButtonSize::Medium)
                    .icon(filled("play_arrow"))
                    .child("Play all")
                    .w_full()
                    .on_click(ui.play(player)),
            ),
        )
        .child(round("shuffle", icon("shuffle"), "Shuffle").on_click(ui.play(player)))
        .child(
            round(
                "save",
                if saved {
                    filled("bookmark")
                } else {
                    icon("bookmark")
                },
                if saved { "Remove from saved" } else { "Save" },
            )
            .on_click(ui.act(|app, _, _| app.toggle("collection-saved"))),
        )
}

/// `about` beside `items` on a wide page and above them on a narrow one, over a blurred copy of
/// the cover.
fn layout(ui: &Ui, key: &'static str, action: Option<IconButton>, about: Div, items: Div) -> Div {
    const ABOUT_WIDTH: f32 = 360.;
    let bar = row()
        .w_full()
        .h(rem(64.))
        .flex_shrink_0()
        .justify_between()
        .child(back_button(ui))
        .children(action);
    let page = div()
        .relative()
        .size_full()
        .child(backdrop(ui.height * 0.75));
    if ui.is_expanded() {
        let list = ui.sized(ui.width - ABOUT_WIDTH - ui.inset(), ui.height);
        page.child(
            row()
                .size_full()
                .items_start()
                .child(
                    column()
                        .id("about")
                        .w(rem(ABOUT_WIDTH + ui.inset()))
                        .h_full()
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .pl(rem(ui.inset()))
                        .pb(rem(MINI_PLAYER_AREA))
                        .child(bar)
                        .child(about),
                )
                .child(div().flex_1().min_w_0().h_full().child(scroll_page(
                    &list,
                    key,
                    800.,
                    24.,
                    column().child(items),
                ))),
        )
    } else {
        let content = column()
            .gap(rem(GROUP_GAP))
            .child(column().w_full().child(bar).child(about))
            .child(items);
        page.child(scroll_page(ui, key, LIST_MAX_WIDTH, 0., content))
    }
}

/// The blurred cover at the top of a page, fading into the page's colour.
pub fn backdrop(height: f32) -> Div {
    let ground = color(ColorRole::SURFACE);
    let clear = |alpha: f32| Rgba { a: alpha, ..ground };
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(rem(height))
        .overflow_hidden()
        .child(picture(Art::Backdrop).absolute().inset_0().size_full())
        .child(
            div()
                .absolute()
                .inset_0()
                .bottom(px(-4.))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(clear(0.6), 0.),
                    linear_color_stop(clear(1.), 0.95),
                )),
        )
}
