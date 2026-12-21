use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, SomeApp},
    art::Art,
    dimens::*,
    sample,
    screens::search::subscribe_button,
    ui::*,
};

const TABS: [(&str, &str); 5] = [
    ("videos", "Videos"),
    ("shorts", "Shorts"),
    ("live", "Live"),
    ("podcasts", "Podcasts"),
    ("playlists", "Playlists"),
];

pub fn page(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    let tab = app.picked("channel-tab").unwrap_or(0);
    let subscribed = app.is_on("channel-subscribed");
    let wide = ui.width >= MEDIUM;
    let name = column()
        .flex_1()
        .min_w_0()
        .child(line(
            if wide {
                TypeRole::HeadlineLarge
            } else {
                TypeRole::HeadlineMedium
            },
            ColorRole::ON_SURFACE,
            sample::channel(seed),
        ))
        .child(line(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE_VARIANT,
            "1,240,000 subscribers",
        ));
    let subscribe = subscribe_button(
        ui,
        "subscribe",
        "channel-subscribed",
        subscribed,
        ButtonSize::Medium,
    );
    let content = column()
        .gap(rem(16.))
        .child(
            div()
                .relative()
                .w_full()
                .child(
                    cover(Art::Wide, CONTAINER_CORNER)
                        .w_full()
                        .h(rem((ui.content() / 3.).min(240.))),
                )
                .child(
                    div()
                        .absolute()
                        .top(rem(12.))
                        .left(rem(12.))
                        .child(back_button(ui).variant(IconButtonVariant::Tonal)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(rem(16.))
                .child(avatar(seed, 80.))
                .child(name)
                .when(wide, |header| header.child(subscribe_slot(subscribe))),
        )
        .when(!wide, |page| {
            let subscribe = subscribe_button(
                ui,
                "subscribe",
                "channel-subscribed",
                subscribed,
                ButtonSize::Medium,
            );
            page.child(subscribe.w_full())
        })
        .child(
            MaterialTabs::new("channel-tabs", "Channel")
                .items(TABS.map(|(value, label)| TabItem::new(value, label)))
                .selected(TABS[tab].0)
                .on_change(ui.on(|app, value: &SharedString, _, _| {
                    if let Some(index) = TABS.iter().position(|(tab, _)| *tab == value.as_ref()) {
                        app.pick("channel-tab", index);
                    }
                })),
        )
        .child(match tab {
            1 => shorts_grid(ui, "channel-short", 18),
            3 | 4 => card_grid(card_columns(ui.content(), 220.)).children((0..12).map(|index| {
                collection_tile(
                    ("channel-playlist", index),
                    CoverKind::Stack("32"),
                    16. / 9.,
                    sample::collection(index),
                    "Updated 2 days ago",
                    ui.open(Page::VideoPlaylist(index)),
                )
            })),
            _ => segments(16, row_columns(ui.content()).min(2), |index, corners| {
                video_row(
                    ui,
                    "channel-video",
                    index,
                    corners,
                    sample::video_details(index).into(),
                )
            }),
        });
    scroll_page(ui, "channel", 1200., 16., content)
}

fn subscribe_slot(button: MaterialButton) -> Div {
    div().flex_shrink_0().child(button)
}
