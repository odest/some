use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Kept, Page, Player, Section, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

const MUSIC_KINDS: [&str; 4] = ["Songs", "Albums", "Artists", "Folders"];
const COUNT: usize = 18;
const VIDEO_SORT: Sort = Sort {
    key: "device-video-sort",
    turned: "device-video-turned",
    options: &["Date added", "Title", "Size", "Length"],
};
const SONG_SORT: Sort = Sort {
    key: "device-song-sort",
    turned: "device-song-turned",
    options: &["Date added", "Title", "Artist", "Length"],
};
const GROUP_SORT: Sort = Sort {
    key: "device-group-sort",
    turned: "device-group-turned",
    options: &["Date added", "Name"],
};
const PLAYLIST_SORT: Sort = Sort {
    key: "playlist-sort",
    turned: "playlist-turned",
    options: &["Date added", "Title"],
};
const SAVED_SORT: Sort = Sort {
    key: "saved-sort",
    turned: "saved-turned",
    options: &["Date added", "Title"],
};

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let width = match app.section {
        Section::Video => VIDEO_WIDTH,
        Section::Music => COLLECTION_WIDTH,
    };
    let collections = |key, count, build: fn(Section, &Ui, usize) -> Entry| {
        tile_shelf(ui, key, width, count, |index| {
            build(app.section, ui, index).tile(app.section, ui)
        })
    };
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(titled(
            "Playlists",
            Some(show_all("all-playlists", ui.open(Page::Playlists))),
            collections("library-playlists", 10, playlist),
        ))
        .child(titled(
            "Saved",
            Some(show_all("all-saved", ui.open(Page::Saved))),
            collections("library-saved", 8, saved),
        ))
        .child(on_device(app, ui));
    let key = match app.section {
        Section::Video => "library-video",
        Section::Music => "library-music",
    };
    scroll_page(ui, key, FULL_WIDTH, SWITCHER_AREA, content)
}

pub fn all_playlists(app: &SomeApp, ui: &Ui) -> Div {
    all_page(app, ui, "Playlists", &PLAYLIST_SORT, playlist)
}

pub fn all_saved(app: &SomeApp, ui: &Ui) -> Div {
    all_page(app, ui, "Saved", &SAVED_SORT, saved)
}

fn all_page(
    app: &SomeApp,
    ui: &Ui,
    title: &'static str,
    sort: &'static Sort,
    build: fn(Section, &Ui, usize) -> Entry,
) -> Div {
    let min = match app.section {
        Section::Video => VIDEO_CARD_MIN,
        Section::Music => COLLECTION_GRID_MIN,
    };
    let bar = row()
        .w_full()
        .h(rem(HEADER_HEIGHT))
        .flex_shrink_0()
        .gap(rem(ITEM_GAP))
        .child(div().ml(rem(-8.)).child(back_button(ui)))
        .child(
            text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title)
                .flex_1()
                .truncate(),
        )
        .child(header_action(sort_button(app, ui, sort)))
        .when(ui.selection.is_some(), |bar| bar.invisible());
    let content = column().gap(rem(16.)).child(bar).child(card_grid(
        ui,
        title,
        min,
        COUNT,
        |index, columns| match app.section {
            Section::Video => build(Section::Video, ui, index).card(ui, columns),
            Section::Music => build(Section::Music, ui, index).tile(Section::Music, ui),
        },
    ));
    scroll_page(ui, title, FULL_WIDTH, 8., content)
}

/// A playlist or something saved, for a shelf or a page of them.
struct Entry {
    item: Item,
    face: Face,
    title: &'static str,
    /// How many songs or videos it has; the tile that makes a playlist has none.
    count: Option<usize>,
    details: Option<SharedString>,
    /// What it opens, or the dialog that makes a playlist.
    page: Option<Page>,
}

impl Entry {
    fn press(page: Option<Page>) -> impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static {
        move |app, _| match page {
            Some(page) => app.open(page),
            None => app.ask(Dialog::NewPlaylist),
        }
    }

    fn tile(self, section: Section, ui: &Ui) -> Div {
        let video = section == Section::Video;
        let cover = match (video, self.count) {
            (true, Some(_)) => Cover::stack(self.face),
            (true, None) => Cover {
                below_stack: true,
                ..Cover::wide(self.face)
            },
            (false, _) => Cover::square(self.face),
        };
        let badge = self.count.filter(|_| video).map(count_badge);
        cover_tile(
            ui,
            self.item,
            cover,
            badge,
            self.title,
            self.details,
            Self::press(self.page),
        )
    }

    fn card(self, ui: &Ui, columns: usize) -> Div {
        if let (Some(videos), Some(page)) = (self.count, self.page) {
            let words = CardText::new(self.title, self.details.unwrap_or_default());
            return playlist_card(ui, self.item, columns, self.face, videos, words, page);
        }
        // As high as the cards beside it.
        row()
            .relative()
            .h_full()
            .min_h(rem(200.))
            .justify_center()
            .child(dashed_outline(CONTAINER_CORNER))
            .child(
                column()
                    .items_center()
                    .gap(rem(8.))
                    .child(glyph(icon("add"), 24., ColorRole::ON_SURFACE_VARIANT))
                    .child(text(
                        TypeRole::TitleMedium,
                        ColorRole::ON_SURFACE,
                        self.title,
                    )),
            )
            .child(tap(
                self.item.id(),
                self.title,
                all(CONTAINER_CORNER),
                ui.act(|app, _, _| app.ask(Dialog::NewPlaylist)),
            ))
    }
}

/// The tile that makes a playlist, the app's own lists, and then the user's playlists.
fn playlist(section: Section, _: &Ui, index: usize) -> Entry {
    let video = section == Section::Video;
    let kind = if video { Kind::Videos } else { Kind::Music };
    let item = Item::new("playlist", index, kind);
    if index == 0 {
        return Entry {
            item,
            face: Face::Create,
            title: "Create playlist",
            count: None,
            details: None,
            page: None,
        };
    }
    let (face, title, kept) = match (section, index) {
        (Section::Video, 1) => (Face::Icon("favorite"), "Liked videos", Kept::LikedVideos),
        (Section::Video, 2) => (Face::Icon("schedule"), "Watch later", Kept::WatchLater),
        (Section::Music, 1) => (Face::Icon("favorite"), "Liked songs", Kept::LikedSongs),
        (Section::Video, _) => (Face::Art, sample::collection(index), Kept::Videos(index)),
        (Section::Music, _) => (Face::Art, sample::collection(index), Kept::Songs(index)),
    };
    let count = 4 + 7 * index;
    Entry {
        item,
        face,
        title,
        count: Some(count),
        details: (!video).then(|| format!("{count} songs").into()),
        page: Some(Page::Kept(kept)),
    }
}

fn saved(section: Section, _: &Ui, index: usize) -> Entry {
    let at = index + 1;
    let (kind, details, page) = match section {
        Section::Video => (Kind::Videos, sample::channel(at), Page::VideoPlaylist(at)),
        Section::Music => (Kind::Music, sample::artist(at), Page::Collection(at)),
    };
    Entry {
        item: Item::new("saved", index, kind).of(Select::Saved, COUNT),
        face: Face::Art,
        title: sample::collection(at),
        count: Some(6 + 5 * index),
        details: Some(details.into()),
        page: Some(page),
    }
}

/// What is on the computer, in the order and the layout picked for it.
fn on_device(app: &SomeApp, ui: &Ui) -> Div {
    let kind = app.picked("library-kind").unwrap_or(0);
    // Songs and videos start as a list, and groups of songs as a grid.
    let (sort, switch, starts_as_grid) = match (app.section, kind) {
        (Section::Video, _) => (&VIDEO_SORT, "device-video-layout", false),
        (Section::Music, 0) => (&SONG_SORT, "device-song-layout", false),
        (Section::Music, _) => (&GROUP_SORT, "device-group-layout", true),
    };
    let grid = app.is_on(switch) != starts_as_grid;
    let title = header("On this device").child(header_action(
        row()
            .gap(rem(ITEM_GAP))
            .child(sort_button(app, ui, sort))
            .child(
                IconButton::new(
                    "layout",
                    icon(if grid { "view_list" } else { "grid_view" }),
                    if grid { "Show as list" } else { "Show as grid" },
                )
                .on_click(ui.act(move |app, _, _| {
                    app.selection = None;
                    app.toggle(switch);
                })),
            ),
    ));
    let items = match app.section {
        Section::Video => device_videos(ui, grid),
        Section::Music if kind == 0 => device_songs(ui, grid),
        Section::Music => device_groups(ui, kind, grid),
    };
    column()
        .w_full()
        .child(title)
        .when(app.section == Section::Music, |group| {
            group.child(div().w_full().pb(rem(16.)).child(chips(
                ui,
                "library-kind",
                Some(kind),
                &MUSIC_KINDS,
            )))
        })
        .child(items)
}

/// A list's column in the middle of the page.
fn centred(list: Div) -> Div {
    row()
        .w_full()
        .justify_center()
        .items_start()
        .child(list.max_w(rem(LIST_MAX_WIDTH)))
}

fn device_videos(ui: &Ui, grid: bool) -> Div {
    let item =
        |index| Item::new("device-video", index, Kind::LocalVideo).of(Select::DeviceVideos, COUNT);
    if !grid {
        return centred(long_list(ui, "device-video", COUNT, |index, corners| {
            video_row(ui, item(index), corners, sample::file_size(index))
        }));
    }
    card_grid(
        ui,
        "device-video",
        VIDEO_CARD_MIN,
        COUNT,
        |index, columns| {
            cover_card(
                ui,
                item(index),
                columns,
                Cover::wide(Face::Art),
                length_badge(index),
                CardText::new(sample::video(index), sample::file_size(index)),
                |app, cx| app.play(Player::Video, cx),
            )
        },
    )
}

fn device_songs(ui: &Ui, grid: bool) -> Div {
    if !grid {
        return centred(song_rows(
            ui,
            "device-song",
            COUNT,
            Kind::LocalSong,
            Select::DeviceSongs,
        ));
    }
    card_grid(ui, "device-song", COLLECTION_GRID_MIN, COUNT, |index, _| {
        cover_tile(
            ui,
            Item::new("device-song", index, Kind::LocalSong).of(Select::DeviceSongs, COUNT),
            Cover::square(Face::Art),
            [],
            sample::song(index),
            Some(sample::artist(index).into()),
            |app, cx| app.play(Player::Music, cx),
        )
    })
}

/// Albums, artists, or folders, by their place among the chips.
fn device_groups(ui: &Ui, kind: usize, grid: bool) -> Div {
    let songs = |index: usize| SharedString::from(format!("{} songs", 3 + 4 * index));
    let group = move |index: usize| match kind {
        1 => (
            sample::collection(index),
            SharedString::from(sample::artist(index)),
            Kept::Album(index),
        ),
        2 => (sample::artist(index), songs(index), Kept::Artist(index)),
        _ => (sample::folder(index), songs(index), Kept::Folder(index)),
    };
    let count = if kind == 3 { 3 } else { COUNT };
    let list = ["", "device-album", "device-artist", "device-folder"][kind];
    if grid {
        return card_grid(ui, list, COLLECTION_GRID_MIN, count, |index, _| {
            let (title, details, kept) = group(index);
            let cover = Cover::square(if kind == 3 {
                Face::Icon("folder")
            } else {
                Face::Art
            });
            let open =
                move |app: &mut SomeApp, _: &mut Context<SomeApp>| app.open(Page::Kept(kept));
            if kind != 2 {
                let item = Item::new(list, index, Kind::Music);
                return cover_tile(ui, item, cover, [], title, Some(details), open);
            }
            let columns = card_columns(ui.content(), COLLECTION_GRID_MIN) as f32;
            let side = (ui.content() + ITEM_GAP) / columns - ITEM_GAP;
            column()
                .relative()
                .items_center()
                .gap(rem(8.))
                .pb(rem(4.))
                .child(avatar(index, side))
                .child(
                    column()
                        .w_full()
                        .child(
                            line(TypeRole::TitleSmall, ColorRole::ON_SURFACE, title).text_center(),
                        )
                        .child(
                            line(TypeRole::BodySmall, ColorRole::ON_SURFACE_VARIANT, details)
                                .text_center(),
                        ),
                )
                .child(tap(
                    (list, index),
                    title,
                    all(COVER_CORNER),
                    ui.open(Page::Kept(kept)),
                ))
        });
    }
    centred(long_list(ui, list, count, |index, corners| {
        let (title, details, kept) = group(index);
        let leading = match kind {
            2 => avatar(index, ROW_COVER),
            1 => cover(crate::art::Art::Square, 12.).size(rem(ROW_COVER)),
            _ => row()
                .size(rem(ROW_COVER))
                .flex_shrink_0()
                .justify_center()
                .rounded(rem(12.))
                .bg(color(ColorRole::PRIMARY_CONTAINER))
                .child(glyph(icon("folder"), 24., ColorRole::ON_PRIMARY_CONTAINER)),
        };
        Row::new((list, index), title, leading)
            .details(details)
            .corners(corners)
            .on_click(ui.open(Page::Kept(kept)))
    }))
}
