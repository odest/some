package dev.odest.remedia.ui.music

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import dev.odest.remedia.R
import dev.odest.remedia.music.thumbnail
import dev.odest.remedia.player.formatTime

private val OuterCorner = 24.dp
private val InnerCorner = 4.dp

/** The queue as one segmented group, with the current song highlighted. Tapping a song plays it. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun QueueSheet(player: Player, nowPlaying: NowPlayingState, onDismiss: () -> Unit) {
    val queue = nowPlaying.queue
    val current = nowPlaying.currentIndex
    // Opens with the current song in view.
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = (current - 2).coerceAtLeast(0))

    val coverShape = MaterialShapes.Cookie4Sided.toShape()
    val firstShape = RoundedCornerShape(OuterCorner, OuterCorner, InnerCorner, InnerCorner)
    val lastShape = RoundedCornerShape(InnerCorner, InnerCorner, OuterCorner, OuterCorner)
    val middleShape = RoundedCornerShape(InnerCorner)
    val onlyShape = RoundedCornerShape(OuterCorner)

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Text(
            text = stringResource(R.string.music_up_next),
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        )
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            itemsIndexed(queue, key = { index, item -> "$index:${item.mediaId}" }) { index, item ->
                QueueRow(
                    item = item,
                    isCurrent = index == current,
                    shape = when {
                        queue.size == 1 -> onlyShape
                        index == 0 -> firstShape
                        index == queue.lastIndex -> lastShape
                        else -> middleShape
                    },
                    coverShape = coverShape,
                    onClick = {
                        player.seekTo(index, 0)
                        player.play()
                    },
                )
            }
        }
    }
}

@Composable
private fun QueueRow(item: MediaItem, isCurrent: Boolean, shape: Shape, coverShape: Shape, onClick: () -> Unit) {
    val metadata = item.mediaMetadata
    Surface(
        onClick = onClick,
        shape = shape,
        color = if (isCurrent) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Cover(
                model = item.thumbnail,
                modifier = Modifier
                    .size(48.dp)
                    .clip(coverShape),
            )
            Spacer(Modifier.width(16.dp))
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
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Spacer(Modifier.width(12.dp))
            if (isCurrent) {
                Icon(
                    imageVector = Icons.Filled.GraphicEq,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSecondaryContainer,
                )
            } else {
                val durationMs = metadata.durationMs
                if (durationMs != null && durationMs > 0) {
                    Text(
                        text = formatTime(durationMs),
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}
