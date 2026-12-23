package dev.odest.some.ui.music

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.widthIn
import dev.odest.some.ui.components.ListMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import dev.odest.some.R
import dev.odest.some.music.cover
import dev.odest.some.music.coverSeed
import dev.odest.some.player.formatTime
import dev.odest.some.ui.components.TrackRowEnding
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.currentTrackSemantics
import dev.odest.some.ui.components.musicRowColor
import dev.odest.some.ui.components.musicRowSupportingColor
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.CoverRowHorizontalPadding
import dev.odest.some.ui.components.CoverRowVerticalPadding
import dev.odest.some.ui.components.RowCoverSize
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SheetBottomPadding
import dev.odest.some.ui.components.SheetContentHorizontalPadding
import dev.odest.some.ui.components.SheetContentTopPadding
import dev.odest.some.ui.components.SheetTitleHorizontalPadding
import dev.odest.some.ui.components.SheetTitleVerticalPadding

/** The arrow the queue rises from, all that shows of it while it is down. */
internal val UpNextHandleHeight = 56.dp
private val UpNextIconSize = 40.dp
private const val CONTENT_TYPE_QUEUE_ITEM = "queueItem"

/**
 * The queue's sheet in the music player. While it is down only its arrow shows, with nothing
 * behind it; once it starts to rise, it shows whole, and the arrow turns over as it goes.
 *
 * @param height The sheet's height when it is up.
 * @param expansion How far up the sheet is, from 0 down to 1 up. Read while drawing, so the
 *   sheet doesn't recompose on every frame of a drag.
 * @param isOpening Whether the sheet is on its way up, to bring the current song into view.
 * @param onToggle Raises the sheet, or lowers it while it is up.
 */
@Composable
internal fun UpNextSheet(
    player: Player,
    nowPlaying: NowPlayingState,
    height: Dp,
    background: Color,
    expansion: () -> Float,
    isOpening: Boolean,
    onToggle: () -> Unit,
) {
    // Anything above it counts as up, so the sheet doesn't show behind the arrow while it is down.
    val shown = { expansion() > SHOWN_FROM }
    Column(
        Modifier
            .fillMaxWidth()
            .height(height)
            .drawBehind { if (shown()) drawRect(background) },
    ) {
        Box(
                Modifier
                    .fillMaxWidth()
                    .height(UpNextHandleHeight)
                    .clickable(role = Role.Button, onClickLabel = stringResource(R.string.music_up_next), onClick = onToggle),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    Icons.Filled.KeyboardArrowUp,
                    contentDescription = stringResource(R.string.music_up_next),
                    modifier = Modifier
                        .size(UpNextIconSize)
                        .graphicsLayer { rotationZ = 180f * expansion() },
                )
        }
        Column(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .graphicsLayer { alpha = if (shown()) 1f else 0f },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = stringResource(R.string.music_up_next),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier
                    .widthIn(max = ListMaxWidth)
                    .fillMaxWidth()
                    .padding(horizontal = SheetTitleHorizontalPadding, vertical = SheetTitleVerticalPadding),
            )
            QueueList(player, nowPlaying, isOpening)
        }
    }
}

/** How far up the sheet counts as up, past the rounding of a sheet that is down. */
private const val SHOWN_FROM = 0.001f

/**
 * The queue in the order it plays, shuffled while shuffle is on, as one segmented group with the
 * current song highlighted. Tapping a song plays it.
 */
@Composable
private fun QueueList(player: Player, nowPlaying: NowPlayingState, isOpening: Boolean) {
    val queue = nowPlaying.queue
    val current = nowPlaying.currentPosition
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = (current - 2).coerceAtLeast(0))
    // Rises with the current song in view.
    LaunchedEffect(isOpening) {
        if (isOpening) listState.scrollToItem((current - 2).coerceAtLeast(0))
    }
    val bottomInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(start = SheetContentHorizontalPadding, end = SheetContentHorizontalPadding, top = SheetContentTopPadding, bottom = SheetBottomPadding + bottomInset),
        verticalArrangement = Arrangement.spacedBy(SegmentGap),
        // The whole width scrolls, even beside the rows.
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier.fillMaxWidth(),
    ) {
        itemsIndexed(
            queue,
            key = { _, entry -> "${entry.index}:${entry.item.mediaId}" },
            contentType = { _, _ -> CONTENT_TYPE_QUEUE_ITEM },
        ) { position, entry ->
            QueueRow(
                item = entry.item,
                isCurrent = position == current,
                shape = segmentedShape(position, queue.size),
                modifier = Modifier.widthIn(max = ListMaxWidth),
                onClick = {
                    player.seekTo(entry.index, 0)
                    player.play()
                },
            )
        }
    }
}

@Composable
private fun QueueRow(item: MediaItem, isCurrent: Boolean, shape: Shape, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val metadata = item.mediaMetadata
    Surface(
        onClick = onClick,
        shape = shape,
        color = musicRowColor(isCurrent),
        modifier = modifier.fillMaxWidth().currentTrackSemantics(isCurrent),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Cover(
                model = item.cover,
                modifier = Modifier
                    .size(RowCoverSize)
                    // The same shape the song has in the lists and the mini player.
                    .clip(coverShape(item.coverSeed)),
            )
            Spacer(Modifier.width(RowLeadingGap))
            Column(Modifier.weight(1f)) {
                Text(
                    text = metadata.title?.toString().orEmpty(),
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = metadata.artist?.toString() ?: stringResource(R.string.music_unknown_artist),
                    style = MaterialTheme.typography.bodyMedium,
                    color = musicRowSupportingColor(isCurrent),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            val duration = metadata.durationMs?.takeIf { it > 0 }?.let(::formatTime)
            TrackRowEnding(isCurrent, duration)
        }
    }
}
