package dev.odest.remedia.ui.music

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.listen

/** A queued item and its index in the player's queue, which differs from its place when shuffled. */
class QueueEntry(val index: Int, val item: MediaItem)

/** What [player] is playing and what is queued, kept up to date while composed. */
@Stable
class NowPlayingState internal constructor(private val player: Player) {

    /** The current item, or null when the queue is empty. */
    var mediaItem by mutableStateOf<MediaItem?>(null)
        private set

    /** The current item's metadata, including what the player read from the file. */
    var metadata by mutableStateOf(MediaMetadata.EMPTY)
        private set

    /** The queue in the order it plays: shuffled while shuffle is on. */
    var queue by mutableStateOf<List<QueueEntry>>(emptyList())
        private set

    /** The current item's place in [queue]. */
    var currentPosition by mutableIntStateOf(0)
        private set

    internal suspend fun observe() {
        update()
        player.listen { events ->
            if (events.containsAny(
                    Player.EVENT_MEDIA_ITEM_TRANSITION,
                    Player.EVENT_TIMELINE_CHANGED,
                    Player.EVENT_MEDIA_METADATA_CHANGED,
                    Player.EVENT_SHUFFLE_MODE_ENABLED_CHANGED,
                )
            ) {
                update()
            }
        }
    }

    private fun update() {
        mediaItem = player.currentMediaItem
        metadata = player.mediaMetadata
        // The timeline knows the shuffle order; walking it gives the songs in the order they play.
        val timeline = player.currentTimeline
        val shuffled = player.shuffleModeEnabled
        val order = buildList {
            var index = timeline.getFirstWindowIndex(shuffled)
            while (index != C.INDEX_UNSET) {
                add(QueueEntry(index, player.getMediaItemAt(index)))
                index = timeline.getNextWindowIndex(index, Player.REPEAT_MODE_OFF, shuffled)
            }
        }
        queue = order
        currentPosition = order.indexOfFirst { it.index == player.currentMediaItemIndex }.coerceAtLeast(0)
    }
}

@Composable
fun rememberNowPlayingState(player: Player): NowPlayingState {
    val state = remember(player) { NowPlayingState(player) }
    LaunchedEffect(state) { state.observe() }
    return state
}

/** Swiping horizontally skips to the next item (left) or the previous one (right). */
internal fun Modifier.swipeToSkip(player: Player): Modifier = pointerInput(player) {
    val threshold = 48.dp.toPx()
    var total = 0f
    detectHorizontalDragGestures(
        onDragStart = { total = 0f },
        onDragEnd = {
            when {
                total < -threshold && player.hasNextMediaItem() -> player.seekToNextMediaItem()
                total > threshold && player.hasPreviousMediaItem() -> player.seekToPreviousMediaItem()
            }
        },
    ) { change, dragAmount ->
        total += dragAmount
        change.consume()
    }
}
