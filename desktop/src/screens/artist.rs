use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Player, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

pub fn page(app: &SomeApp, page: &Ui, seed: usize) -> Div {
    let ui = &page.column();
    let about = column()
        .w_full()
        .items_center()
        .gap(rem(16.))
        .child(avatar(seed, 200.))
        .child(
            column()
                .w_full()
                .items_center()
                .gap(rem(4.))
                .child(page_title(sample::artist(seed)).text_center())
                .child(text(
                    TypeRole::BodyLarge,
                    ColorRole::ON_SURFACE_VARIANT,
                    "2.4M monthly audience",
                )),
        )
        .child(
            row()
                .w_full()
                .gap(rem(ITEM_GAP))
                .child(
                    div().flex_1().min_w_0().child(
                        primary_button("shuffle-artist", ButtonVariant::Filled)
                            .icon(icon("shuffle"))
                            .child("Shuffle")
                            .on_click(ui.play(Player::Music)),
                    ),
                )
                .child(
                    big_icon_button("mix-artist", icon("radio"), "Mix")
                        .on_click(ui.play(Player::Music)),
                ),
        );
    let note = |id: &'static str| {
        show_all(
            id,
            ui.act(|app, _, _| app.open(crate::app::Page::Collection(3))),
        )
    };
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(about)
        .child(titled(
            "Top songs",
            Some(note("all-top-songs")),
            segments(5, |index, corners| {
                song_row(ui, Item::new("artist-song", index, Kind::Song), corners)
            }),
        ))
        .child(titled(
            "Albums",
            Some(note("all-albums")),
            collection_shelf(ui, "artist-albums", 2),
        ))
        .child(titled(
            "Singles & EPs",
            Some(note("all-singles")),
            collection_shelf(ui, "artist-singles", 4),
        ))
        .child(titled("Videos", None, video_shelf(ui, "artist-videos")))
        .child(titled(
            "Fans might also like",
            None,
            artist_shelf(ui, "artist-similar"),
        ))
        .child(titled("About", None, biography(app, ui)));
    detail_page(page, "artist", true, vec![], content)
}

fn biography(app: &SomeApp, ui: &Ui) -> Div {
    column()
        .relative()
        .w_full()
        .p(rem(16.))
        .gap(rem(8.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(text(
            TypeRole::TitleMedium,
            ColorRole::ON_SURFACE,
            "1.2B views",
        ))
        .child(
            text(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE_VARIANT,
                sample::BIOGRAPHY,
            )
            .when(!app.is_on("biography"), |words| {
                words.line_clamp(4).text_ellipsis()
            }),
        )
        .child(tap(
            "biography",
            "About",
            all(CONTAINER_CORNER),
            ui.act(|app, _, _| app.toggle("biography")),
        ))
}
