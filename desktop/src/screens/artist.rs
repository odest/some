use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::music::Artist;

use crate::{
    app::{Page, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

pub fn page(app: &SomeApp, ui: &Ui, artist: &Artist) -> Div {
    /// The width from which what is about the artist lies beside the songs.
    const BESIDE: f32 = 840.;
    const ABOUT: f32 = 320.;
    let two = ui.content() >= BESIDE;
    let top_songs = sample::songs(5);
    let side = if ui.width >= MEDIUM { 160. } else { 112. };
    let buttons = row()
        .flex_wrap()
        .gap(rem(ITEM_GAP))
        .child(
            primary_button("shuffle-artist", ButtonVariant::Filled)
                .icon(icon("shuffle"))
                .child("Shuffle")
                .on_click(ui.play_all(&top_songs, true)),
        )
        .child(
            primary_button("mix-artist", ButtonVariant::Tonal)
                .icon(icon("radio"))
                .child("Mix")
                .on_click(ui.play_all(&top_songs, false)),
        );
    let about = row()
        .w_full()
        .gap(rem(24.))
        .child(avatar(artist.picture.as_deref(), &artist.id, side))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(
                    text(
                        if ui.width >= MEDIUM {
                            TypeRole::DisplaySmall
                        } else {
                            TypeRole::HeadlineSmall
                        },
                        ColorRole::ON_SURFACE,
                        artist.name.clone(),
                    )
                    .w_full()
                    .line_clamp(2)
                    .text_ellipsis(),
                )
                .children(artist.details.clone().map(|details| {
                    text(TypeRole::BodyLarge, ColorRole::ON_SURFACE_VARIANT, details)
                }))
                .child(buttons.pt(rem(16.))),
        );
    let all = |id: &'static str| show_all(id, ui.open(Page::Collection(sample::a_collection(3))));
    let list = if two {
        ui.sized(ui.width - ABOUT - 24., ui.height)
    } else {
        ui.clone()
    };
    let songs = titled(
        "Top songs",
        Some(all("all-top-songs")),
        segments(top_songs.len(), |index, corners| {
            song_row(&list, &Item::new("artist-song", index, &top_songs), corners)
        }),
    );
    let words = titled("About", None, biography(app, ui, if two { 9 } else { 4 }));
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(about)
        .child(if two {
            row()
                .w_full()
                .items_start()
                .gap(rem(24.))
                .child(songs.flex_1().min_w_0())
                .child(words.w(rem(ABOUT)).flex_shrink_0())
        } else {
            column()
                .w_full()
                .gap(rem(GROUP_GAP))
                .child(songs)
                .child(words)
        })
        .child(titled(
            "Albums",
            Some(all("all-albums")),
            collection_shelf(ui, "artist-albums", &sample::collections(2, 12)),
        ))
        .child(titled(
            "Singles & EPs",
            Some(all("all-singles")),
            collection_shelf(ui, "artist-singles", &sample::collections(4, 12)),
        ))
        .child(titled(
            "Videos",
            None,
            video_shelf(ui, "artist-videos", &sample::videos(8)),
        ))
        .child(titled(
            "Fans might also like",
            None,
            artist_shelf(
                ui,
                "artist-similar",
                "artist-similar",
                128.,
                &sample::artists(10),
            ),
        ));
    div()
        .relative()
        .size_full()
        .child(backdrop(artist.picture.as_deref(), ui.width, ui.height))
        .child(scroll_page(ui, "artist", FULL_WIDTH, 24., content))
}

/// Cut off after `lines` lines until it is pressed.
fn biography(app: &SomeApp, ui: &Ui, lines: usize) -> Div {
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
                words.line_clamp(lines).text_ellipsis()
            }),
        )
        .child(tap(
            "biography",
            "About",
            all(CONTAINER_CORNER),
            ui.act(|app, _, _| app.toggle("biography")),
        ))
}
