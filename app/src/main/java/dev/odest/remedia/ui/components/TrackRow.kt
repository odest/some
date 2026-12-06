package dev.odest.remedia.ui.components

import androidx.compose.animation.Crossfade
import androidx.compose.foundation.background
import dev.odest.remedia.download.Downloads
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.odest.remedia.player.formatTime
import dev.odest.remedia.youtube.MusicTrack

/** The seed of [MusicTrack]'s cover shape, so it keeps its shape wherever it shows. */
val MusicTrack.coverSeed: Long get() = videoId.hashCode().toLong()

/**
 * A YouTube Music song as a row of a segmented group: its cover cut to the song's own Material
 * shape, next to the title, artists and duration. While the song downloads, its progress takes
 * the cover's place.
 *
 * @param shape The row's place in the group, from [segmentedShape].
 * @param onLongClick Opens what else can be done with the song.
 */
@Composable
fun TrackRow(
    track: MusicTrack,
    shape: Shape,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val progress = downloadProgress(Downloads.songKey(track.videoId))
            Crossfade(targetState = progress != null, label = "cover") { downloading ->
                if (downloading) {
                    // Full while fading out, once the song has left the downloads.
                    DownloadProgress(progress ?: 1f, Modifier.size(CoverSize))
                } else {
                    Cover(track)
                }
            }
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = listOfNotNull(track.artists, track.durationSeconds?.let { formatTime(it * 1_000) })
                        .joinToString(" · "),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** The song's thumbnail, cut to the song's own shape, over a note while it loads. */
@Composable
private fun Cover(track: MusicTrack) {
    Box(
        modifier = Modifier
            .size(CoverSize)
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

private val CoverSize = 52.dp
