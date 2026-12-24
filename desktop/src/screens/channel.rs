use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::youtube::{Channel, ChannelPage, Tab};

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::{self, Items, Media},
    source::{About, Query},
    ui::*,
    words,
};

const BLANK: Blank = Blank {
    failed: texts::channel_load_error,
    empty: ("video_library", texts::empty_title, texts::channel_empty),
};

fn label(tab: Tab) -> &'static str {
    match tab {
        Tab::Videos => texts::videos(),
        Tab::Shorts => texts::channel_shorts(),
        Tab::Live => texts::channel_live(),
        Tab::Podcasts => texts::podcasts(),
        Tab::Courses => texts::channel_courses(),
        Tab::Releases => texts::channel_releases(),
        Tab::Playlists => texts::playlists(),
    }
}

pub fn page(app: &SomeApp, ui: &Ui, channel: &Channel) -> Div {
    // The first list comes with what is about the channel.
    let first = Query::Channel(channel.id.clone(), None);
    let start = app.feeds.get(&first);
    let page = match start.about.as_deref() {
        Some(About::Channel(page)) => Some(page),
        _ => None,
    };
    let opened = page.and_then(|page| page.open);
    let tab = app.channel_tabs.get(&channel.id).copied().or(opened);
    let (query, list) = if tab == opened {
        (first, start.clone())
    } else {
        let query = Query::Channel(channel.id.clone(), tab);
        let list = app.feeds.get(&query);
        (query, list)
    };
    let content = column()
        .gap(rem(16.))
        .child(head(
            app,
            ui,
            page.map_or(channel, |page| &page.channel),
            page,
        ))
        .children(page.and_then(|page| tabs(ui, page, tab?)))
        .child(feed(ui, &query, &list, &BLANK, |items| match tab {
            Some(Tab::Shorts) => shorts(ui, items),
            Some(Tab::Videos | Tab::Live) | None => videos(ui, items),
            Some(_) => playlists(ui, items),
        }));
    scroll_page(ui, "channel", FULL_WIDTH, 24., content)
}

/// Who the channel is, as far as that is known before its `page` is there.
fn head(app: &SomeApp, ui: &Ui, channel: &Channel, page: Option<&ChannelPage>) -> Div {
    /// The highest a banner gets, or it would push the videos out of a wide window.
    const BANNER: f32 = 168.;
    let itself = channel.clone();
    let subscribe = if app.subscriptions.holds(&channel.id) {
        primary_button("subscribe", ButtonVariant::Tonal)
            .child(texts::subscriptions_unsubscribe())
            .on_click(ui.act(move |app, _, _| {
                let channel = Media::Channel(itself.clone());
                app.ask_about(Dialog::Unsubscribe, Items::new(vec![channel]))
            }))
    } else {
        primary_button("subscribe", ButtonVariant::Filled)
            .child(texts::channel_subscribe())
            // The name is kept with it, and a link to the channel may not have said it.
            .disabled(channel.name.is_empty())
            .on_click(ui.act(move |app, _, cx| app.subscribe(&itself, cx)))
    };
    let subscribe = div()
        .flex_shrink_0()
        .debug_selector(|| "subscribe".into())
        .child(subscribe);
    let subscribers = |count| words::all_subscribers(count);
    let details: Vec<String> = page
        .and_then(|page| page.handle.clone())
        .into_iter()
        .chain(channel.subscribers.map(subscribers))
        .collect();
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
                .when(!details.is_empty(), |about| {
                    about.child(line(
                        TypeRole::BodyMedium,
                        ColorRole::ON_SURFACE_VARIANT,
                        details.join(" · "),
                    ))
                }),
        );
    // Its room is kept until it is known that there is none.
    let banner = page.is_none_or(|page| page.banner.is_some()).then(|| {
        let picture = page.and_then(|page| page.banner.as_deref());
        cover(picture, CONTAINER_CORNER)
            .w_full()
            .h(rem((ui.content() / 3.).min(BANNER)))
    });
    column()
        .w_full()
        .gap(rem(16.))
        .children(banner)
        .child(if beside {
            name.child(subscribe)
        } else {
            column()
                .w_full()
                .gap(rem(16.))
                .child(name)
                .child(row().child(subscribe))
        })
}

/// The channel's lists, of which `open` shows, unless there is only one.
fn tabs(ui: &Ui, page: &ChannelPage, open: Tab) -> Option<Div> {
    /// The library's room before the first tab, which would put the tabs out of line with the page.
    const TABS_INSET: f32 = 52.;
    if page.tabs.len() < 2 {
        return None;
    }
    let id = page.channel.id.clone();
    let lists = page.tabs.clone();
    let tabs = MaterialTabs::new("channel-tabs", texts::channel())
        .scrollable(true)
        .items(
            lists
                .iter()
                .map(|tab| TabItem::new(label(*tab), label(*tab))),
        )
        .selected(label(open))
        .on_change(ui.on(move |app, value: &SharedString, _, _| {
            if let Some(tab) = lists.iter().find(|tab| label(**tab) == value.as_ref()) {
                app.selection = None;
                app.channel_tabs.insert(id.clone(), *tab);
            }
        }));
    let tabs = div().ml(rem(-TABS_INSET)).child(tabs);
    Some(div().w_full().overflow_hidden().child(tabs))
}

/// Cards, or rows on a phone's layout. The channel's name isn't on them: it is the page's.
fn videos(ui: &Ui, videos: &Items) -> Div {
    const LIST: &str = "channel-video";
    let item = |index| Item::new(LIST, index, videos).of(Select::Videos);
    if !ui.wide {
        return long_list(ui, LIST, videos.len(), |index, corners| {
            let details = videos[index].video().map(media::details);
            video_row(ui, &item(index), corners, details)
        });
    }
    cover_card_grid(ui, LIST, VIDEO_CARD_MIN, 0..videos.len(), |index| {
        video_card(ui, &item(index), false)
    })
}

fn shorts(ui: &Ui, shorts: &Items) -> Div {
    const LIST: &str = "channel-short";
    card_grid(ui, LIST, 160., shorts.len(), |index, width| {
        short_card(ui, &Item::new(LIST, index, shorts), true).h(rem(width * 16. / 9.))
    })
}

fn playlists(ui: &Ui, playlists: &Items) -> Div {
    const LIST: &str = "channel-playlist";
    let of = |media: &Media| match media {
        Media::Videos(playlist) => (playlist.square, playlist.videos),
        _ => (false, None),
    };
    // Only where all covers are square, or those beside each other would differ in height.
    let square = playlists.iter().all(|playlist| of(playlist).0);
    let min = two_at_least(ui, 200.);
    card_grid(ui, LIST, min, playlists.len(), |index, _| {
        let item = Item::new(LIST, index, playlists).of(Select::Lists);
        let cover = Cover::stack(Face::of(item.media()));
        let cover = if square {
            Cover {
                aspect: 1.,
                ..cover
            }
        } else {
            cover
        };
        let videos = of(item.media()).1;
        cover_tile(ui, &item, cover, videos.map(count_badge), None)
    })
}
