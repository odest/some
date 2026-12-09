package dev.odest.some.player

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.animation.core.animate
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.offset
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import kotlin.math.roundToInt
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.getValue
import kotlinx.coroutines.launch
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.youtube.Chapter

/** Width of the chapter's frame at the start of its row. */
private val ChapterThumbnailWidth = 96.dp

/** Padding inside a chapter's row, which starts with a frame. */
private val RowHorizontalPadding = 12.dp
private val RowVerticalPadding = 10.dp

/** Gap between a chapter's frame and its text. */
private val ThumbnailTextGap = 16.dp

/** Gap between the rows of the segmented chapter list. */
private val SegmentGap = 2.dp

/** Width of the panel the chapters open in while the screen is sideways. */
private val SidePanelWidth = 360.dp

/** Rounding of the side panel's inner corners, as a sheet's. */
private val SidePanelCornerRadius = 28.dp

/** How dark the video gets behind the side panel. */
private const val SidePanelScrimAlpha = 0.32f

/** Corners of the chapter list's rows, as `segmentedShape` gives them: round at the group's ends, tight between rows. */
private val OuterCorner = 24.dp
private val InnerCorner = 4.dp

/** Gap between a chapter's title and its start time beside it. */
private val TitleTimeGap = 8.dp

/** How far the side panel must be dragged toward its edge, as a share of its width, to close. */
private const val SidePanelDismissFraction = 0.3f

/** How fast a fling toward the side panel's edge must be to close it, however far it went. */
private val SidePanelDismissVelocity = 400.dp

/** Padding inside the pill that holds a chapter's start time. */
private val TimePillHorizontalPadding = 8.dp
private val TimePillVerticalPadding = 4.dp

/** How dark the playing chapter's frame gets under its playing mark. */
private const val PlayingScrimAlpha = 0.5f

/** How far the chapter's name reaches into the seek bar's touch area, bringing it closer to the track. */
private val ChapterButtonOverlap = 16.dp

/** The chapter playing at [positionMs]: the last one that starts by then. */
internal fun List<Chapter>.indexAt(positionMs: Long): Int =
    indexOfLast { it.startMs <= positionMs }.coerceAtLeast(0)

/**
 * The name of the chapter at the seek bar's position, which opens the chapter list. It lines its
 * text up with the elapsed time below it, and reaches into the seek bar's touch area to sit close
 * to the track; its text stays clear of that area.
 */
@Composable
internal fun ChapterButton(title: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val contentPadding = ButtonDefaults.TextButtonContentPadding
    TextButton(
        onClick = onClick,
        colors = ButtonDefaults.textButtonColors(contentColor = Color.White),
        contentPadding = contentPadding,
        modifier = modifier.layout { measurable, constraints ->
            val startPadding = contentPadding.calculateLeftPadding(layoutDirection).roundToPx()
            val button = measurable.measure(constraints)
            layout(button.width, (button.height - ChapterButtonOverlap.roundToPx()).coerceAtLeast(0)) {
                button.placeRelative(-startPadding, 0)
            }
        },
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.labelLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        Icon(
            imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
            contentDescription = stringResource(R.string.player_chapters),
        )
    }
}

/** The chapter list in a bottom sheet, for when the screen is upright. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ChaptersBottomSheet(player: Player, chapters: List<Chapter>, onDismiss: () -> Unit) {
    val sheetState = rememberBottomSheetState(initialValue = SheetValue.Hidden)
    val scope = rememberCoroutineScope()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        ChapterList(
            player = player,
            chapters = chapters,
            bottomPadding = 24.dp,
            // Slides the sheet away before it leaves the composition.
            onSelect = { scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() } },
        )
    }
}

/**
 * The chapter list in a panel along the screen's end side, over a scrim, for when the screen is
 * sideways and a bottom sheet would cover most of the video. Its close button, tapping the scrim,
 * dragging it toward its edge or going back closes it.
 */
@Composable
internal fun BoxScope.ChaptersSidePanel(
    visible: Boolean,
    player: Player,
    chapters: List<Chapter>,
    onDismiss: () -> Unit,
) {
    BackHandler(enabled = visible, onBack = onDismiss)
    AnimatedVisibility(visible = visible, modifier = Modifier.matchParentSize(), enter = fadeIn(), exit = fadeOut()) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = SidePanelScrimAlpha))
                .pointerInput(onDismiss) { detectTapGestures { onDismiss() } },
        )
    }
    // Slides in from the end side, whichever way the layout runs.
    val fromEnd = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1 else 1
    AnimatedVisibility(
        visible = visible,
        modifier = Modifier
            .align(Alignment.CenterEnd)
            .fillMaxHeight(),
        enter = slideInHorizontally { it * fromEnd },
        exit = slideOutHorizontally { it * fromEnd },
    ) {
        // How far the panel is dragged toward its edge.
        var dragOffset by remember { mutableFloatStateOf(0f) }
        LaunchedEffect(visible) { if (visible) dragOffset = 0f }
        val density = LocalDensity.current
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            shape = RoundedCornerShape(topStart = SidePanelCornerRadius, bottomStart = SidePanelCornerRadius),
            modifier = Modifier
                .width(SidePanelWidth)
                .fillMaxHeight()
                .offset { IntOffset((dragOffset * fromEnd).roundToInt(), 0) }
                .draggable(
                    orientation = Orientation.Horizontal,
                    state = rememberDraggableState { delta ->
                        dragOffset = (dragOffset + delta * fromEnd).coerceAtLeast(0f)
                    },
                    onDragStopped = { velocity ->
                        val widthPx = with(density) { SidePanelWidth.toPx() }
                        val flungAway = velocity * fromEnd > with(density) { SidePanelDismissVelocity.toPx() }
                        if (flungAway || dragOffset > widthPx * SidePanelDismissFraction) {
                            onDismiss()
                        } else {
                            animate(dragOffset, 0f) { value, _ -> dragOffset = value }
                        }
                    },
                ),
        ) {
            ChapterList(
                player = player,
                chapters = chapters,
                bottomPadding = 16.dp,
                onSelect = onDismiss,
                onClose = onDismiss,
                modifier = Modifier
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End + WindowInsetsSides.Vertical))
                    .padding(top = 16.dp),
            )
        }
    }
}

/**
 * A title and the chapters as one segmented group, opened at the chapter playing, which is
 * highlighted. Tapping a chapter plays it from its start and calls [onSelect].
 *
 * @param onClose When not null, a close button beside the title calls it.
 */
@androidx.annotation.OptIn(UnstableApi::class)
@Composable
private fun ChapterList(
    player: Player,
    chapters: List<Chapter>,
    bottomPadding: Dp,
    onSelect: () -> Unit,
    modifier: Modifier = Modifier,
    onClose: (() -> Unit)? = null,
) {
    val progressState = rememberProgressStateWithTickInterval(player, tickIntervalMs = 1_000)
    val current = chapters.indexAt(progressState.currentPositionMs)
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = (current - 1).coerceAtLeast(0))
    Column(modifier) {
        Row(
            modifier = Modifier.padding(start = 24.dp, end = if (onClose != null) 16.dp else 24.dp, top = 8.dp, bottom = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.player_chapters),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.weight(1f),
            )
            if (onClose != null) {
                IconButton(onClick = onClose, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.close))
                }
            }
        }
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = bottomPadding),
            verticalArrangement = Arrangement.spacedBy(SegmentGap),
        ) {
            itemsIndexed(chapters, key = { _, chapter -> chapter.startMs }) { index, chapter ->
                ChapterRow(
                    chapter = chapter,
                    isCurrent = index == current,
                    isFirst = index == 0,
                    isLast = index == chapters.lastIndex,
                    onClick = {
                        player.seekTo(chapter.startMs)
                        onSelect()
                    },
                )
            }
        }
    }
}

/**
 * A chapter's frame, title and start time. The chapter playing stands out from the group: it
 * takes the highlight color, rounds all its corners, and marks its frame as playing.
 */
@Composable
private fun ChapterRow(
    chapter: Chapter,
    isCurrent: Boolean,
    isFirst: Boolean,
    isLast: Boolean,
    onClick: () -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    val spec = MaterialTheme.motionScheme.defaultSpatialSpec<Dp>()
    val topCorner by animateDpAsState(if (isCurrent || isFirst) OuterCorner else InnerCorner, spec)
    val bottomCorner by animateDpAsState(if (isCurrent || isLast) OuterCorner else InnerCorner, spec)
    val effects = MaterialTheme.motionScheme.defaultEffectsSpec<Color>()
    val containerColor by animateColorAsState(
        if (isCurrent) colors.secondaryContainer else colors.surfaceContainer,
        effects,
    )
    val contentColor by animateColorAsState(
        if (isCurrent) colors.onSecondaryContainer else colors.onSurface,
        effects,
    )
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(topCorner, topCorner, bottomCorner, bottomCorner),
        color = containerColor,
        contentColor = contentColor,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = RowHorizontalPadding, vertical = RowVerticalPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .width(ChapterThumbnailWidth)
                    .aspectRatio(16f / 9f)
                    .clip(MaterialTheme.shapes.medium)
                    .background(colors.surfaceContainerHighest),
                contentAlignment = Alignment.Center,
            ) {
                AsyncImage(
                    model = chapter.thumbnailUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
                androidx.compose.animation.AnimatedVisibility(visible = isCurrent, enter = fadeIn(), exit = fadeOut()) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(colors.scrim.copy(alpha = PlayingScrimAlpha)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Filled.GraphicEq,
                            contentDescription = null,
                            tint = Color.White,
                        )
                    }
                }
            }
            Spacer(Modifier.width(ThumbnailTextGap))
            Text(
                text = chapter.title,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(TitleTimeGap))
            Surface(
                shape = CircleShape,
                color = if (isCurrent) colors.primary else colors.surfaceContainerHighest,
                contentColor = if (isCurrent) colors.onPrimary else colors.onSurfaceVariant,
            ) {
                Text(
                    text = formatTime(chapter.startMs),
                    // Tabular digits keep the times the same width.
                    style = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum"),
                    modifier = Modifier.padding(horizontal = TimePillHorizontalPadding, vertical = TimePillVerticalPadding),
                )
            }
        }
    }
}
