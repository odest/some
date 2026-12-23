package dev.odest.some.ui.components

import androidx.compose.animation.Crossfade
import androidx.compose.foundation.background
import dev.odest.some.download.Downloads
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.animation.animateColorAsState
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.runtime.getValue
import androidx.compose.ui.semantics.selected
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.res.stringResource
import dev.odest.some.R
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.odest.some.player.formatTime
import dev.odest.some.youtube.MusicTrack

/** The seed of [MusicTrack]'s cover shape, so it keeps its shape wherever it shows. */
val MusicTrack.coverSeed: Long get() = videoId.hashCode().toLong()

/**
 * A YouTube Music song as a row of a segmented group: its cover cut to the song's own Material
 * shape, next to the title and artists, with the duration at the row's end. While the song downloads, its progress takes
 * the cover's place.
 *
 * @param shape The row's place in the group, from [segmentedShape].
 * @param onLongClick Opens what else can be done with the song.
 * @param supportingText The line below the title: the artists, unless a list says more.
 * @param checked Whether the song is selected, which a check in place of the duration marks.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TrackRow(
    track: MusicTrack,
    shape: Shape,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
    isCurrent: Boolean = false,
    supportingText: String = track.artists.orEmpty(),
    checked: Boolean = false,
) {
    val highlighted = checked || isCurrent
    val container by animateColorAsState(
        musicRowColor(highlighted), MaterialTheme.motionScheme.fastEffectsSpec(), label = "song selection",
    )
    Surface(
        shape = shape,
        color = container,
        contentColor = if (highlighted) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurface,
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .currentTrackSemantics(isCurrent)
                .semantics { if (checked) selected = true }
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Downloading as music or as video.
            val songProgress = downloadProgress(Downloads.songKey(track.videoId))
            val videoProgress = downloadProgress(Downloads.videoKey(track.videoId))
            val progress = songProgress ?: videoProgress
            Crossfade(targetState = progress != null, label = "cover") { downloading ->
                if (downloading) {
                    // Full while fading out, once the song has left the downloads.
                    DownloadProgress(progress ?: 1f, Modifier.size(RowCoverSize))
                } else {
                    Cover(track)
                }
            }
            Spacer(Modifier.width(RowLeadingGap))
            val duration = track.durationSeconds?.let { formatTime(it * 1_000) }
            Column(Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = supportingText,
                    style = MaterialTheme.typography.bodyMedium,
                    color = musicRowSupportingColor(highlighted),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (checked) {
                Spacer(Modifier.width(ItemGap))
                Icon(Icons.Filled.CheckCircle, contentDescription = null)
            } else {
                TrackRowEnding(isCurrent, duration)
            }
        }
    }
}

/** The song's thumbnail, cut to the song's own shape, over a note while it loads. */
@Composable
private fun Cover(track: MusicTrack) {
    Box(
        modifier = Modifier
            .size(RowCoverSize)
            .clip(coverShape(track.coverSeed))
            .background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Outlined.MusicNote,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        // Covers the note once the thumbnail loads.
        AsyncImage(
            model = track.thumbnailUrl,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}

private val DurationGap = 12.dp

@Composable
internal fun musicRowColor(isCurrent: Boolean) =
    if (isCurrent) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer

@Composable
internal fun musicRowSupportingColor(isCurrent: Boolean) =
    if (isCurrent) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant

@Composable
internal fun Modifier.currentTrackSemantics(isCurrent: Boolean): Modifier {
    if (!isCurrent) return this
    val label = stringResource(R.string.music_now_playing)
    return semantics { stateDescription = label }
}

/** The queue's now-playing marker takes the place of the duration on the current row. */
@Composable
internal fun TrackRowEnding(isCurrent: Boolean, duration: String?) {
    if (!isCurrent && duration == null) return
    Spacer(Modifier.width(DurationGap))
    if (isCurrent) {
        Icon(Icons.Filled.GraphicEq, contentDescription = null, tint = musicRowSupportingColor(true))
    } else if (duration != null) {
        Text(
            text = duration,
            style = MaterialTheme.typography.labelMedium,
            color = musicRowSupportingColor(false),
            maxLines = 1,
        )
    }
}
