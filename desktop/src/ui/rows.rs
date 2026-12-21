use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{app::Player, art::Art, sample};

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
    corners: Corners<Pixels>,
    title_lines: usize,
    selected: bool,
    /// Whether it starts with a cover rather than an icon, which takes less room.
    has_cover: bool,
    title_role: TypeRole,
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
            has_cover: true,
            title_role: TypeRole::TitleMedium,
        }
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
        let cover = tap(self.id.clone(), self.title.clone(), self.corners, on_click);
        self.build(cover)
    }

    fn build(self, cover: impl IntoElement) -> Div {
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
            .map(|row| {
                if self.has_cover {
                    row.px(rem(12.)).py(rem(10.))
                } else {
                    row.min_h(rem(56.)).px(rem(16.)).py(rem(12.))
                }
            })
            .gap(rem(ROW_LEADING_GAP))
            .rounded_tl(self.corners.top_left)
            .rounded_tr(self.corners.top_right)
            .rounded_br(self.corners.bottom_right)
            .rounded_bl(self.corners.bottom_left)
            .bg(color(container))
            .child(cover)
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
                    .children(
                        self.details
                            .map(|details| line(TypeRole::BodyMedium, details_ink, details)),
                    ),
            )
            .children(self.trailing)
    }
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
    column().w_full().gap(rem(SEGMENT_GAP)).children(
        (0..count)
            .map(|index| ui.lazy(list, 0, index, None, || build(index, segment(index, count)))),
    )
}

/// What a row ends with: a check once selected, a mark while its song plays, or a length.
pub fn ending(checked: bool, playing: bool, length: Option<&'static str>) -> Option<AnyElement> {
    let mark = |symbol| glyph(symbol, 24., ColorRole::ON_SECONDARY_CONTAINER).into_any_element();
    if checked {
        Some(mark(filled("check_circle")))
    } else if playing {
        Some(mark(icon("graphic_eq")))
    } else {
        length.map(|length| {
            text(TypeRole::LabelMedium, ColorRole::ON_SURFACE_VARIANT, length).into_any_element()
        })
    }
}

/// A song: its shaped cover, title, artist, and length. The first of the examples is playing.
pub fn song_row(ui: &Ui, item: Item, corners: Corners<Pixels>) -> Div {
    let index = item.index;
    let (checked, playing) = (ui.is_checked(item), index == 0);
    let mut row = Row::new(item.id(), sample::song(index), avatar(index, ROW_COVER))
        .details(sample::artist(index))
        .corners(corners)
        .selected(checked || playing);
    if let Some(ending) = ending(checked, playing, Some(sample::song_length(index))) {
        row = row.ending(ending);
    }
    row.on_click(ui.press(item, |app, cx| app.play(Player::Music, cx)))
        .child(item_menu(ui, item))
}

/// `count` songs in one group.
pub fn song_rows(ui: &Ui, list: &'static str, count: usize, kind: Kind, select: Select) -> Div {
    long_list(ui, list, count, |index, corners| {
        song_row(ui, Item::new(list, index, kind).of(select, count), corners)
    })
}

/// A video in a list: its cover, title, and `details`.
pub fn video_row(
    ui: &Ui,
    item: Item,
    corners: Corners<Pixels>,
    details: impl Into<SharedString>,
) -> Div {
    const WIDTH: f32 = 140.;
    let index = item.index;
    let checked = ui.is_checked(item);
    let mut row = Row::new(
        item.id(),
        sample::video(index),
        cover(Art::WideSmall, COVER_CORNER)
            .w(rem(WIDTH))
            .h(rem(WIDTH * 9. / 16.))
            .child(length_badge(index)),
    )
    .details(details)
    .title_lines(2)
    .corners(corners)
    .selected(checked);
    if let Some(ending) = ending(checked, false, None) {
        row = row.ending(ending);
    }
    row.on_click(ui.press(item, |app, cx| app.play(Player::Video, cx)))
        .child(item_menu(ui, item))
}
