//! Spacing, heights, and corners, in dp. The values are the mobile app's `Dimens.kt`.

/// The gap between items side by side.
pub const ITEM_GAP: f32 = 8.;
/// The gap between the rows of one segmented group.
pub const SEGMENT_GAP: f32 = 2.;
/// The gap between groups and shelves.
pub const GROUP_GAP: f32 = 24.;
pub const HEADER_HEIGHT: f32 = 48.;
/// A detail page's primary action, such as Play all.
pub const PRIMARY_ACTION_HEIGHT: f32 = 64.;
pub const ROW_COVER: f32 = 52.;
pub const ROW_LEADING_GAP: f32 = 16.;

/// Cards and the ends of a segmented group.
pub const CONTAINER_CORNER: f32 = 28.;
/// Where the rows of a segmented group meet.
pub const SEGMENT_INNER_CORNER: f32 = 4.;
/// A thumbnail inside a card's 8 dp padding.
pub const CARD_COVER_CORNER: f32 = 20.;
/// A cover on its own.
pub const COVER_CORNER: f32 = 16.;
/// The large cover at the top of a detail page.
pub const HERO_CORNER: f32 = 32.;

/// The widest a page of rows gets.
pub const LIST_MAX_WIDTH: f32 = 640.;
/// For pages that use all the room there is.
pub const FULL_WIDTH: f32 = 100_000.;
pub const VIDEO_CARD_MIN: f32 = 320.;
pub const COLLECTION_WIDTH: f32 = 152.;
/// A video or a playlist of videos in a shelf.
pub const VIDEO_WIDTH: f32 = 256.;
pub const COLLECTION_GRID_MIN: f32 = 152.;

/// The room the floating section switcher takes, with its margins.
pub const SWITCHER_AREA: f32 = 88.;
/// The room the mini player takes at the bottom of the pane, with its margins.
pub const MINI_PLAYER_AREA: f32 = 64. + 2. * ITEM_GAP;
pub const TITLE_BAR: f32 = 40.;

/// Material's window width classes.
pub const MEDIUM: f32 = 600.;
pub const EXPANDED: f32 = 840.;
pub const LARGE: f32 = 1200.;
