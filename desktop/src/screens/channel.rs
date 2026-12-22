use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, Player, SomeApp},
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

pub fn page(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    /// The highest a banner gets, or it would push the videos out of a wide window.
    const BANNER: f32 = 168.;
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
    let quiet = |words| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words);
    let beside = ui.content() >= 480.;
    let name = row().w_full().gap(rem(16.)).child(avatar(seed, 80.)).child(
        column()
            .flex_1()
            .min_w_0()
            .child(line(
                TypeRole::HeadlineMedium,
                ColorRole::ON_SURFACE,
                sample::channel(seed),
            ))
            .child(quiet("@examplechannel"))
            .child(quiet("1,240,000 subscribers")),
    );
    let about = column()
        .w_full()
        .gap(rem(16.))
        .child(
            cover(Art::Wide, CONTAINER_CORNER)
                .w_full()
                .h(rem((ui.content() / 3.).min(BANNER))),
        )
        .child(if beside {
            name.child(subscribe)
        } else {
            column()
                .w_full()
                .gap(rem(16.))
                .child(name)
                .child(row().child(subscribe))
        });
    /// The library's room before the first tab, which would put the tabs out of line with the page.
    const TABS_INSET: f32 = 52.;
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
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .child(div().ml(rem(-TABS_INSET)).child(tabs)),
        )
        .child(match tab {
            0 | 2 => videos(ui, tab == 2),
            1 => shorts(ui),
            _ => playlists(ui, tab),
        });
    scroll_page(ui, "channel", FULL_WIDTH, 24., content)
}

/// Cards, or rows on a phone's layout. The channel's name isn't on them: it is the page's.
fn videos(ui: &Ui, live: bool) -> Div {
    const COUNT: usize = 18;
    let list = if live {
        "channel-live"
    } else {
        "channel-video"
    };
    let item = |index| Item::new(list, index, Kind::Video).of(Select::Videos, COUNT);
    if !ui.wide {
        return long_list(ui, list, COUNT, |index, corners| {
            let details = sample::video_details(index);
            video_row(ui, item(index), corners, [details.into()])
        });
    }
    cover_card_grid(ui, list, VIDEO_CARD_MIN, COUNT, |index| {
        cover_card(
            ui,
            item(index),
            Cover::wide(Face::Art),
            length_badge(index),
            CardText::new(sample::video(index), sample::video_details(index)),
            |app, cx| app.play(Player::Video, cx),
        )
    })
}

fn shorts(ui: &Ui) -> Div {
    card_grid(ui, "channel-short", 160., 18, |index, width| {
        short_card(ui, "channel-short", index, false).h(rem(width * 16. / 9.))
    })
}

fn playlists(ui: &Ui, tab: usize) -> Div {
    card_grid(
        ui,
        "channel-playlist",
        two_at_least(ui, 200.),
        12,
        |index, _| {
            cover_tile(
                ui,
                Item::new("channel-playlist", index, Kind::Videos).of(Select::Saved, 12),
                Cover::stack(Face::Art),
                [count_badge(8 + 3 * index)],
                sample::collection(tab + index),
                None,
                move |app, _| app.open(Page::VideoPlaylist(index)),
            )
        },
    )
}
