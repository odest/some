use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::youtube::Channel;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::{self, Media},
    sample,
    ui::*,
    words,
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

pub fn page(app: &SomeApp, ui: &Ui, channel: &Channel) -> Div {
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
    let quiet = |words: String| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words);
    let subscribers = |count| format!("{} subscribers", words::full(count));
    let beside = ui.content() >= 480.;
    let name = row()
        .w_full()
        .gap(rem(16.))
        .child(avatar(channel.avatar.as_deref(), &channel.id, 80.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(line(
                    TypeRole::HeadlineMedium,
                    ColorRole::ON_SURFACE,
                    channel.name.clone(),
                ))
                .children(channel.subscribers.map(subscribers).map(quiet)),
        );
    let about = column()
        .w_full()
        .gap(rem(16.))
        .child(
            cover(channel.avatar.as_deref(), CONTAINER_CORNER)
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
    let (list, videos) = if live {
        ("channel-live", sample::streams(18))
    } else {
        ("channel-video", sample::videos(18))
    };
    let item = |index| Item::new(list, index, &videos).of(Select::Videos);
    if !ui.wide {
        return long_list(ui, list, videos.len(), |index, corners| {
            let details = videos[index].video().map(media::details);
            video_row(ui, &item(index), corners, details)
        });
    }
    cover_card_grid(ui, list, VIDEO_CARD_MIN, 0..videos.len(), |index| {
        video_card(ui, &item(index), false)
    })
}

fn shorts(ui: &Ui) -> Div {
    const LIST: &str = "channel-short";
    let shorts = sample::shorts(18);
    card_grid(ui, LIST, 160., shorts.len(), |index, width| {
        short_card(ui, &Item::new(LIST, index, &shorts), false).h(rem(width * 16. / 9.))
    })
}

fn playlists(ui: &Ui, tab: usize) -> Div {
    const LIST: &str = "channel-playlist";
    let playlists = sample::playlists(tab, 12);
    card_grid(
        ui,
        LIST,
        two_at_least(ui, 200.),
        playlists.len(),
        |index, _| {
            let item = Item::new(LIST, index, &playlists).of(Select::Saved);
            let videos = match item.media() {
                Media::Videos(playlist) => playlist.videos,
                _ => None,
            };
            let cover = Cover::stack(Face::of(item.media()));
            cover_tile(ui, &item, cover, videos.map(count_badge), None)
        },
    )
}
