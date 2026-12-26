//! Spacing, heights, and corners, in dp. The values are the mobile app's `Dimens.kt`.

/// The gap between items side by side.
pub const ITEM_GAP: f32 = 8.;
/// The gap between the cards of a grid.
pub const CARD_GAP: f32 = 16.;
/// The gap between the rows of one segmented group.
pub const SEGMENT_GAP: f32 = 2.;
/// The gap between groups and shelves.
pub const GROUP_GAP: f32 = 24.;
pub const HEADER_HEIGHT: f32 = 48.;
pub const ROW_COVER: f32 = 52.;
/// In a list on a wide window, where the pointer needs less room than a finger.
pub const DENSE_COVER: f32 = 40.;
pub const ROW_LEADING_GAP: f32 = 16.;
pub const DENSE_CORNER: f32 = 20.;

/// The least that a card on the tools' pages is high: one that takes files, whether there are some in it
/// or not, and one that only says how it is.
pub const PANEL_HEIGHT: f32 = 240.;

/// Cards and the ends of a segmented group.
pub const CONTAINER_CORNER: f32 = 28.;
/// Where the rows of a segmented group meet.
pub const SEGMENT_INNER_CORNER: f32 = 4.;
/// Inside a card's edge.
pub const CARD_INSET: f32 = 8.;
/// A cover inside a card, whose corners it follows.
pub const CARD_COVER_CORNER: f32 = CONTAINER_CORNER - CARD_INSET;
/// A cover on its own.
pub const COVER_CORNER: f32 = 16.;

/// The widest that what floats over a page gets: the bar of what plays, and the queue. The pages
/// themselves have no limit.
pub const FLOATING_MAX_WIDTH: f32 = 640.;
pub const VIDEO_CARD_MIN: f32 = 256.;
pub const COLLECTION_WIDTH: f32 = 152.;
/// A video or a playlist of videos in a shelf.
pub const VIDEO_WIDTH: f32 = 256.;
pub const COLLECTION_GRID_MIN: f32 = 152.;

/// The bar at the top of a page, which stays while the page scrolls.
pub const PAGE_BAR: f32 = 64.;
/// The cover and buttons beside a list. Material's fixed pane is up to 412 dp.
pub const ABOUT_WIDTH: f32 = 304.;
/// The most room the same take where they are over the list.
pub const HEAD_WIDTH: f32 = 440.;
/// A page this wide has them beside its list instead of over it.
pub const TWO_PANES: f32 = 760.;
/// The queue at the side of the page.
pub const SIDE_PANE: f32 = 360.;
/// A window this wide has the queue beside the page instead of over it.
pub const SIDE_PANE_FITS: f32 = 960.;
/// Between the panes, and between them and the window's edge.
pub const PANE_GAP: f32 = 8.;
/// What can be done with the selected items, over the page's foot.
pub const SELECTION_TOOLBAR: f32 = 56.;
/// Around what floats over a pane.
pub const FLOATING_GAP: f32 = 12.;
/// The room a phone layout's mini player takes at the bottom of the pane, with its margins.
pub const MINI_PLAYER_AREA: f32 = 64. + 2. * ITEM_GAP;
/// The bar with what is playing and its controls, along the window's foot.
pub const PLAYER_BAR: f32 = 88.;
/// The window's own bar, on a phone's layout and on a wide window with the search in it.
pub const TITLE_BAR: f32 = 40.;
pub const TOP_BAR: f32 = 56.;

/// Material's window width classes.
pub const MEDIUM: f32 = 600.;
pub const EXPANDED: f32 = 840.;
pub const LARGE: f32 = 1200.;
