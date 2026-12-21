use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, SomeApp},
    art::Art,
    dimens::*,
    sample,
    ui::*,
};

const TABS: [&str; 7] = [
    "Videos",
    "Shorts",
    "Live",
    "Podcasts",
    "Courses",
    "Releases",
    "Playlists",
];

pub fn page(app: &SomeApp, page: &Ui, seed: usize) -> Div {
    let ui = &page.column();
    let tab = app.picked("channel-tab").unwrap_or(0);
    let subscribed = app.is_on("channel-subscribed");
    let subscribe = if subscribed {
        primary_button("subscribe", ButtonVariant::Tonal)
            .child("Unsubscribe")
            .on_click(ui.act(|app, _, _| app.ask(Dialog::Unsubscribe)))
    } else {
        primary_button("subscribe", ButtonVariant::Filled)
            .child("Subscribe")
            .on_click(ui.act(|app, _, _| app.toggle("channel-subscribed")))
    };
    let about = column()
        .w_full()
        .gap(rem(GROUP_GAP))
        .child(
            cover(Art::Wide, CONTAINER_CORNER)
                .w_full()
                .h(rem(ui.content() / 3.)),
        )
        .child(
            row().w_full().gap(rem(16.)).child(avatar(seed, 80.)).child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(page_title(sample::channel(seed)))
                    .child(line(
                        TypeRole::BodyMedium,
                        ColorRole::ON_SURFACE_VARIANT,
                        "@examplechannel",
                    ))
                    .child(line(
                        TypeRole::BodyMedium,
                        ColorRole::ON_SURFACE_VARIANT,
                        "1,240,000 subscribers",
                    )),
            ),
        )
        .child(subscribe);
    let tabs = MaterialTabs::new("channel-tabs", "Channel")
        .scrollable(true)
        .items(TABS.map(|label| TabItem::new(label, label)))
        .selected(TABS[tab])
        .on_change(ui.on(|app, value: &SharedString, _, _| {
            if let Some(index) = TABS.iter().position(|tab| *tab == value.as_ref()) {
                app.selection = None;
                app.pick("channel-tab", index);
            }
        }));
    let content = column()
        .gap(rem(16.))
        .child(about)
        .child(tabs)
        .child(match tab {
            0 | 2 => videos(ui, tab == 2),
            1 => shorts(ui),
            _ => playlists(ui, tab),
        });
    detail_page(page, "channel", false, vec![], content)
}

fn videos(ui: &Ui, live: bool) -> Div {
    const COUNT: usize = 16;
    segments(COUNT, |index, corners| {
        let list = if live {
            "channel-live"
        } else {
            "channel-video"
        };
        let item = Item::new(list, index, Kind::Video).of(Select::Videos, COUNT);
        video_row(ui, item, corners, sample::video_details(index))
    })
}

fn shorts(ui: &Ui) -> Div {
    let width = ui.content();
    let columns = card_columns(width, 160.) as f32;
    let height = ((width + ITEM_GAP) / columns - ITEM_GAP) * 16. / 9.;
    card_grid(width, 160., 18, |index, _| {
        short_card(ui, "channel-short", index, false).h(rem(height))
    })
}

fn playlists(ui: &Ui, tab: usize) -> Div {
    let width = ui.content();
    card_grid(width, 160., 12, |index, _| {
        cover_tile(
            ui,
            Item::new("channel-playlist", index, Kind::Videos).of(Select::Saved, 12),
            Cover::stack(Face::Art),
            [count_badge(8 + 3 * index)],
            sample::collection(tab + index),
            None,
            move |app, _| app.open(Page::VideoPlaylist(index)),
        )
    })
}
