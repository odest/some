use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{media::artists, words};

/// The corners of row `index` of a segmented group of `count` rows.
pub fn segment(index: usize, count: usize) -> Corners<Pixels> {
    let corner = |outer: bool| {
        px(if outer {
            CONTAINER_CORNER
        } else {
            SEGMENT_INNER_CORNER
        })
    };
    let (top, bottom) = (corner(index == 0), corner(index == count - 1));
    Corners {
        top_left: top,
        top_right: top,
        bottom_right: bottom,
        bottom_left: bottom,
    }
}

/// A row of a segmented group: `leading`, a title over its details, and `trailing` controls.
pub struct Row {
    id: ElementId,
    title: SharedString,
    details: Option<SharedString>,
    leading: AnyElement,
    trailing: Option<AnyElement>,
    /// Under the title and its details.
    below: Option<AnyElement>,
    corners: Corners<Pixels>,
    title_lines: usize,
    selected: bool,
    /// Whether it starts with a cover rather than an icon, which takes less room.
    has_cover: bool,
    title_role: TypeRole,
    /// Lower, for a wide window.
    dense: bool,
    /// Details in columns of their own instead of under the title.
    columns: Vec<SharedString>,
    /// Keeps the room of the buttons that show under the pointer.
    has_buttons: bool,
    /// Whether it can be pressed.
    enabled: bool,
    /// Whether its details say what went wrong.
    failed: bool,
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
            below: None,
            corners: all(CONTAINER_CORNER),
            title_lines: 1,
            selected: false,
            has_cover: true,
            title_role: TypeRole::TitleMedium,
            dense: false,
            columns: Vec::new(),
            has_buttons: false,
            enabled: true,
            failed: false,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    pub fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    pub fn columns(mut self, columns: impl IntoIterator<Item = SharedString>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    pub fn has_buttons(mut self, has_buttons: bool) -> Self {
        self.has_buttons = has_buttons;
        self
    }

    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Buttons at the row's end.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(actions().child(trailing).into_any_element());
        self
    }

    /// Something under the details, as wide as they are.
    pub fn below(mut self, below: Option<impl IntoElement>) -> Self {
        self.below = below.map(IntoElement::into_any_element);
        self
    }

    /// Something at the row's end that isn't pressed on its own.
    pub fn ending(mut self, ending: impl IntoElement) -> Self {
        self.trailing = Some(div().flex_shrink_0().child(ending).into_any_element());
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

    pub fn title_role(mut self, role: TypeRole) -> Self {
        self.title_role = role;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Div {
        if !self.enabled {
            // As every disabled control of Material Design, only what is on it fades.
            const FADED: f32 = 0.38;
            let ground = rounded(div().w_full(), self.corners);
            let ground = ground.bg(color(ColorRole::SURFACE_CONTAINER));
            return ground.child(self.build(None::<Div>).opacity(FADED));
        }
        let cover = tap(self.id.clone(), self.title.clone(), self.corners, on_click);
        self.build(Some(cover))
    }

    /// The row where it can't be pressed itself, only what is on it.
    pub fn still(self) -> Div {
        self.build(None::<Div>)
    }

    fn build(self, cover: Option<impl IntoElement>) -> Div {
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
        let details_ink = if self.failed {
            ColorRole::ERROR
        } else {
            details_ink
        };
        row()
            .relative()
            .w_full()
            .map(|row| {
                if self.has_cover {
                    let (x, y) = if self.dense { (8., 6.) } else { (12., 10.) };
                    row.px(rem(x)).py(rem(y))
                } else {
                    row.min_h(rem(56.)).px(rem(16.)).py(rem(12.))
                }
            })
            .gap(rem(ROW_LEADING_GAP))
            .map(|row| rounded(row, self.corners))
            .when(self.enabled, |row| row.bg(color(container)))
            .children(cover)
            .child(self.leading)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        text(self.title_role, ink, self.title)
                            .w_full()
                            .map(|title| match self.title_lines {
                                1 => title.truncate(),
                                lines => title.line_clamp(lines).text_ellipsis(),
                            }),
                    )
                    .children(self.details.map(|details| {
                        let details = text(TypeRole::BodyMedium, details_ink, details).w_full();
                        // What an option does is read, rather than looked over as in a list.
                        if self.has_cover {
                            details.truncate()
                        } else {
                            details.line_clamp(2).text_ellipsis()
                        }
                    }))
                    .children(self.below),
            )
            .children(self.columns.into_iter().map(|words| {
                line(TypeRole::BodyMedium, details_ink, words)
                    .w(relative(0.24))
                    .flex_shrink_0()
            }))
            .children(self.trailing)
            .when(self.has_buttons, |row| row.child(row_of_buttons()))
    }
}

fn rounded(element: Div, corners: Corners<Pixels>) -> Div {
    element
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_br(corners.bottom_right)
        .rounded_bl(corners.bottom_left)
}

/// A row that starts with an icon, as settings do.
pub fn icon_row(
    id: impl Into<ElementId>,
    symbol: &'static str,
    title: impl Into<SharedString>,
) -> Row {
    let symbol = glyph(icon(symbol), 24., ColorRole::ON_SURFACE_VARIANT);
    Row {
        has_cover: false,
        ..Row::new(id, title, div().flex_shrink_0().child(symbol))
    }
}

/// The room at a row's end for the buttons that show under the pointer.
fn row_of_buttons() -> Div {
    row()
        .w(rem(ROW_BUTTONS - ROW_LEADING_GAP))
        .flex_shrink_0()
        .justify_end()
}

/// `count` rows in one segmented group.
pub fn segments(count: usize, build: impl Fn(usize, Corners<Pixels>) -> Div) -> Div {
    column()
        .w_full()
        .gap(rem(SEGMENT_GAP))
        .children((0..count).map(|index| build(index, segment(index, count))))
}

/// The `count` rows of `list` in one segmented group, where there can be many.
pub fn long_list(
    ui: &Ui,
    list: &'static str,
    count: usize,
    build: impl Fn(usize, Corners<Pixels>) -> Div,
) -> Div {
    const ROWS: usize = 20;
    ui.blocks(list, 0, 0..count, ROWS, SEGMENT_GAP, |indices| {
        column().w_full().gap(rem(SEGMENT_GAP)).children(
            indices
                .map(|index| ui.lazy(list, 0, index, None, || build(index, segment(index, count)))),
        )
    })
}

/// What a row ends with: a check once selected, a mark while its song plays, or a length.
pub fn ending(checked: bool, playing: bool, length: Option<String>) -> Option<AnyElement> {
    let mark = |symbol| glyph(symbol, 24., ColorRole::ON_SECONDARY_CONTAINER).into_any_element();
    if checked {
        Some(mark(filled("check_circle")))
    } else if playing {
        Some(mark(icon("graphic_eq")))
    } else {
        length.map(|length| {
            text(TypeRole::LabelMedium, ColorRole::ON_SURFACE_VARIANT, length)
                .min_w(rem(24.))
                .into_any_element()
        })
    }
}

/// `row` with its `details` under the title, or in columns where they leave the title enough
/// room beside a `cover` dp wide cover.
fn detailed(ui: &Ui, row: Row, cover: f32, details: impl IntoIterator<Item = SharedString>) -> Row {
    const TITLE: f32 = 340.;
    const COLUMN: f32 = 180.;
    let details: Vec<_> = details.into_iter().collect();
    if ui.wide && ui.content() >= cover + TITLE + COLUMN * details.len() as f32 {
        return row.columns(details);
    }
    row.details(details.join(" · "))
}

/// A song: its shaped cover, title, artist, and length.
pub fn song_row(ui: &Ui, item: &Item, corners: Corners<Pixels>) -> Div {
    let media = item.media();
    let song = media.song();
    let (checked, playing) = (ui.is_checked(item), ui.is_playing(item));
    let side = if ui.wide { DENSE_COVER } else { ROW_COVER };
    let row = Row::new(item.id(), media.title(), song_cover(ui, item, side));
    let mut row = detailed(ui, row, side, song.map(artists))
        .dense(ui.wide)
        .has_buttons(ui.wide)
        .corners(corners)
        .selected(checked || playing);
    let length = song.and_then(|song| song.seconds).map(words::length);
    let ending = ending(checked, playing, length);
    if ui.wide {
        // Keeps the columns straight, whatever a row ends with.
        let room = div().flex().justify_end().min_w(rem(36.));
        row = row.ending(room.children(ending));
    } else if let Some(ending) = ending {
        row = row.ending(ending);
    }
    row.on_click(ui.press(item))
        .child(item_menu(ui, item))
        .children(row_buttons(ui, item))
}

/// The songs of `list` in one group.
pub fn song_rows(ui: &Ui, list: &'static str, songs: &Items, select: Select, then: &Then) -> Div {
    long_list(ui, list, songs.len(), |index, corners| {
        let item = Item::new(list, index, songs).of(select).then(then.clone());
        song_row(ui, &item, corners)
    })
}

/// A video in a list: its cover, title, and `details`, each in a column where there is room.
pub fn video_row(
    ui: &Ui,
    item: &Item,
    corners: Corners<Pixels>,
    details: impl IntoIterator<Item = SharedString>,
) -> Div {
    let width = if ui.wide { 120. } else { 140. };
    let media = item.media();
    let checked = ui.is_checked(item);
    let row = Row::new(
        item.id(),
        media.title(),
        cover(media.picture(), COVER_CORNER)
            .w(rem(width))
            .h(rem(width * 9. / 16.))
            .children(media.video().and_then(video_badge))
            .children(saving_overlay(ui, item, COVER_CORNER)),
    )
    .title_lines(2);
    let mut row = detailed(ui, row, width, details)
        .dense(ui.wide)
        .has_buttons(ui.wide)
        .corners(corners)
        .selected(checked);
    if let Some(ending) = ending(checked, false, None) {
        // In the room of the buttons, or the columns would move.
        let ending = row_of_buttons().children([ending]);
        row = row.has_buttons(false).ending(ending);
    }
    row.on_click(ui.press(item))
        .child(item_menu(ui, item))
        .children(row_buttons(ui, item))
}
