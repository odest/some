package dev.odest.some.player

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import coil3.compose.AsyncImage
import dev.odest.some.R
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

/** Space around the chapter list inside its panel. */
private val ListHorizontalPadding = 16.dp
private val ListTopPadding = 8.dp
private val ListBottomPadding = 16.dp

/** Corners of the chapter list's rows, as `segmentedShape` gives them: round at the group's ends, tight between rows. */
private val OuterCorner = 24.dp
private val InnerCorner = 4.dp

/** Gap between a chapter's title and its start time beside it. */
private val TitleTimeGap = 8.dp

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
            val startPadding = contentPadding.calculateStartPadding(layoutDirection).roundToPx()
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

/**
 * The chapters as one segmented group, for a panel, opened at the chapter playing, which is
 * highlighted. Tapping a chapter plays it from its start and calls [onDone].
 */
@androidx.annotation.OptIn(UnstableApi::class)
@Composable
internal fun ChapterList(player: Player, chapters: List<Chapter>, onDone: () -> Unit) {
    val progressState = rememberProgressStateWithTickInterval(player, tickIntervalMs = 1_000)
    val current = chapters.indexAt(progressState.currentPositionMs)
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = (current - 1).coerceAtLeast(0))
    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(
            start = ListHorizontalPadding,
            end = ListHorizontalPadding,
            top = ListTopPadding,
            bottom = ListBottomPadding,
        ),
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
                    onDone()
                },
            )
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
                // Named in full, since the RowScope one doesn't apply inside the frame's Box.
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
