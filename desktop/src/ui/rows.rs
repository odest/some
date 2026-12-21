use gpui_kit::{prelude::*, *};
use gpui_kit_material::{icons::Icon, prelude::*};

use super::*;
use crate::{app::Player, art::Art, sample};

/// The corners of row `index` of a segmented group of `count` rows in `columns` columns.
pub fn segment(index: usize, count: usize, columns: usize) -> Corners<Pixels> {
    let corner = |outer: bool| {
        px(if outer {
            CONTAINER_CORNER
        } else {
            SEGMENT_INNER_CORNER
        })
    };
    let last_row = (count - 1) / columns;
    let (line, at) = (index / columns, index % columns);
    let ends_line = at == columns - 1 || index == count - 1;
    Corners {
        top_left: corner(line == 0 && at == 0),
        top_right: corner(line == 0 && ends_line),
        bottom_right: corner(line == last_row && ends_line),
        bottom_left: corner(line == last_row && at == 0),
    }
}

/// A row of a segmented group: `leading`, a title over its details, and `trailing` controls.
pub struct Row {
    id: ElementId,
    title: SharedString,
    details: Option<SharedString>,
    leading: AnyElement,
    trailing: Option<AnyElement>,
    corners: Corners<Pixels>,
    title_lines: usize,
    selected: bool,
}

impl Row {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        leading: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            details: None,
            leading: leading.into_any_element(),
            trailing: None,
            corners: all(CONTAINER_CORNER),
            title_lines: 1,
            selected: false,
        }
    }

    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    pub fn corners(mut self, corners: Corners<Pixels>) -> Self {
        self.corners = corners;
        self
    }

    pub fn title_lines(mut self, lines: usize) -> Self {
        self.title_lines = lines;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Div {
        let cover = tap(self.id.clone(), self.title.clone(), self.corners, on_click);
        self.build(Some(cover.into_any_element()))
    }

    /// The row on its own, where only its trailing control does something.
    pub fn still(self) -> Div {
        self.build(None)
    }

    fn build(self, cover: Option<AnyElement>) -> Div {
        let (container, ink, details_ink) = if self.selected {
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
        row()
            .relative()
            .w_full()
            .min_h(rem(72.))
            .pl(rem(12.))
            .pr(rem(if self.trailing.is_some() { 8. } else { 16. }))
            .py(rem(10.))
            .gap(rem(ROW_LEADING_GAP))
            .rounded_tl(self.corners.top_left)
            .rounded_tr(self.corners.top_right)
            .rounded_br(self.corners.bottom_right)
            .rounded_bl(self.corners.bottom_left)
            .bg(color(container))
            .children(cover)
            .child(self.leading)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(rem(2.))
                    .child(
                        text(TypeRole::TitleMedium, ink, self.title).w_full().map(
                            |title| match self.title_lines {
                                1 => title.truncate(),
                                lines => title.line_clamp(lines).text_ellipsis(),
                            },
                        ),
                    )
                    .children(
                        self.details
                            .map(|details| line(TypeRole::BodyMedium, details_ink, details)),
                    ),
            )
            .children(self.trailing.map(|trailing| actions().child(trailing)))
    }
}

/// A row that starts with an icon, as settings do.
pub fn icon_row(
    id: impl Into<ElementId>,
    symbol: &'static str,
    title: impl Into<SharedString>,
) -> Row {
    let slot = row().w(rem(32.)).justify_center().flex_shrink_0();
    Row::new(
        id,
        title,
        slot.child(glyph(icon(symbol), 24., ColorRole::ON_SURFACE_VARIANT)),
    )
}

/// `count` rows in one segmented group, side by side when `columns` allows it.
pub fn segments(
    count: usize,
    columns: usize,
    build: impl Fn(usize, Corners<Pixels>) -> Div,
) -> Div {
    div()
        .w_full()
        .grid()
        .grid_cols(columns as u16)
        .gap(rem(SEGMENT_GAP))
        .children((0..count).map(|index| build(index, segment(index, count, columns)).min_w_0()))
}

/// How many columns of rows fit in `width` dp.
pub fn row_columns(width: f32) -> usize {
    ((width / 400.) as usize).clamp(1, 3)
}

/// A song: its shaped cover, title, and artist. A right click opens its menu.
pub fn song_row(ui: &Ui, id: &'static str, index: usize, corners: Corners<Pixels>) -> Div {
    Row::new((id, index), sample::song(index), avatar(index, ROW_COVER))
        .details(sample::artist(index))
        .corners(corners)
        .trailing(div().pr(rem(8.)).child(text(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE_VARIANT,
            sample::song_length(index),
        )))
        .on_click(ui.play(Player::Music))
        .child(media_menu(ui, (id, index), Kind::Song))
}

/// A video in a list: its thumbnail, title, and details.
pub fn video_row(
    ui: &Ui,
    id: &'static str,
    index: usize,
    corners: Corners<Pixels>,
    details: SharedString,
) -> Div {
    let width = if ui.width < MEDIUM { 128. } else { 160. };
    Row::new(
        (id, index),
        sample::video(index),
        cover(Art::WideSmall, COVER_CORNER)
            .w(rem(width))
            .h(rem(width * 9. / 16.))
            .child(tag(sample::duration(index))),
    )
    .details(details)
    .title_lines(2)
    .corners(corners)
    .on_click(ui.play(Player::Video))
    .child(media_menu(ui, (id, index), Kind::Video))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Song,
    Video,
    Collection,
}

/// The menu a right click on its relative parent opens; on the phone a long press does.
pub fn media_menu(ui: &Ui, id: (&'static str, usize), kind: Kind) -> impl IntoElement + use<> {
    let ui = ui.clone();
    let id = ElementId::from(id);
    MaterialContextMenu::new((id.clone(), "menu"), move |_, _| {
        let item = |symbol: &'static str, label: &'static str| {
            MaterialMenuItem::new(label).leading(menu_icon(icon(symbol)))
        };
        let note = |symbol, label, message: &'static str| {
            item(symbol, label).on_click(ui.act(move |app, _, cx| app.say(message, cx)))
        };
        let menu = MaterialMenu::new((id.clone(), "items"))
            .item(note("playlist_play", "Play next", "Playing next"))
            .item(note("queue_music", "Add to queue", "Added to queue"));
        let menu = match kind {
            Kind::Collection => menu.item(note("bookmark", "Save", "Saved")),
            _ => menu.item(
                item("playlist_add", "Add to playlist")
                    .on_click(ui.act(|app, _, _| app.ask(crate::app::Dialog::AddToPlaylist))),
            ),
        };
        let menu = menu
            .item(note("music_note", "Download as music", "Downloading"))
            .item(note("movie", "Download as video", "Downloading"));
        let menu = match kind {
            Kind::Video => menu
                .item(item("smart_display", "Go to channel").on_click(ui.open(Page::Channel(1)))),
            _ => menu.item(item("artist", "Go to artist").on_click(ui.open(Page::Artist(1)))),
        };
        menu.item(note("share", "Share", "Link copied"))
    })
}

pub fn menu_icon(icon: Icon) -> Icon {
    glyph(icon, 20., ColorRole::ON_SURFACE_VARIANT)
}
