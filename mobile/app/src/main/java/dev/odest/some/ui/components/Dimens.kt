package dev.odest.some.ui.components

import androidx.compose.ui.unit.dp

// The app's shared spacing, heights, and corners, kept in one place so every screen lines up.
// AGENTS.md ("UI design": "Spacing and structure", "Covers, badges, and shelf actions") says
// where each one goes.

/** Content's distance from the screen's sides. */
val EdgePadding = 16.dp

/** Between items side by side, cards or cells of a grid, and a heading and its metadata. */
val ItemGap = 8.dp

/** Between the rows of one segmented group. */
val SegmentGap = 2.dp

/** Between groups and shelves, and between a detail page's cover, heading, and primary action. */
val GroupGap = 24.dp

/**
 * An icon button's 48 dp touch target is 4 dp wider on each side than its 40 dp container, so this
 * from the edge puts the container 16 dp from it, in line with the content.
 */
val IconButtonEdgeInset = EdgePadding - 4.dp

/** The shadow under a control floating over the content, such as the section switcher or a search bar. */
val FloatingControlElevation = 6.dp

/** A group's or a sub-page's header, the height of its action's touch target. */
val HeaderHeight = 48.dp

/** A detail page's primary action, such as Play all or Subscribe. */
val PrimaryActionHeight = 64.dp

/** Between a row's title and the line below it. */
val SupportingGap = 4.dp

/** Between a row's leading cover or icon and its text. */
val RowLeadingGap = 16.dp

/** The cover a row starts with. */
val RowCoverSize = 52.dp

/** Inside a row that starts with a cover. */
val CoverRowHorizontalPadding = 12.dp
val CoverRowVerticalPadding = 10.dp

/** Inside a row that starts with an icon. */
val IconRowHorizontalPadding = 16.dp
val IconRowVerticalPadding = 12.dp

/** A card's corners and a segmented group's ends: Material's extraLarge. */
val ContainerCorner = 28.dp

/** Where the rows of a segmented group meet. */
val SegmentInnerCorner = 4.dp

/** Inside a card, between its edge and the thumbnail. */
val CardPadding = 8.dp

/** A thumbnail inside a card: the card's corner less the padding between them. */
val CardCoverCorner = ContainerCorner - CardPadding

/** A cover on its own, in a shelf, a grid, a row, or a Short: Material's large. */
val CoverCorner = 16.dp

/** A cover's corners while it is pressed. */
val PressedCoverCorner = 32.dp

/** The large cover at the top of a detail page: Material's extraLargeIncreased. */
val HeroCoverCorner = 32.dp

// Inside a panel (a ModalBottomSheet): its title as Material's dialogs place theirs, its choices
// as close to the sides as a page's content, and room below the last one.

/** Around a panel's title. */
val SheetTitleHorizontalPadding = 24.dp
val SheetTitleVerticalPadding = 8.dp

/** Around a panel's choices or fields: the sides, and above the first. */
val SheetContentHorizontalPadding = EdgePadding
val SheetContentTopPadding = 8.dp

/** Below a panel's last choice or button. */
val SheetBottomPadding = 24.dp

/** In a panel with a field, between the field and its button. */
val SheetFieldToButtonGap = 16.dp

/** A panel's confirming button: Material 3's medium button height, as tall as the field above it. */
val SheetButtonHeight = 56.dp
