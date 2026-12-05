package dev.odest.remedia.ui.components

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.remedia.R
import dev.odest.remedia.download.SongDownloads
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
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
fun TrackRow(track: MusicTrack, shape: Shape, onClick: () -> Unit, onLongClick: () -> Unit) {
    Surface(
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Each row follows only its own song, so one download doesn't recompose every row.
            val progress by remember(track.videoId) {
                SongDownloads.progress.map { it[track.videoId] }.distinctUntilChanged()
            }.collectAsStateWithLifecycle(initialValue = null)
            Crossfade(targetState = progress != null, label = "cover") { downloading ->
                if (downloading) {
                    // Full while fading out, once the song has left the downloads.
                    DownloadProgress(progress ?: 1f)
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

/** A wavy ring filling up as the song downloads, with the percentage inside. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun DownloadProgress(progress: Float) {
    // Moves smoothly between the steps the download reports.
    val shown by animateFloatAsState(progress, label = "download")
    Box(Modifier.size(CoverSize), contentAlignment = Alignment.Center) {
        CircularWavyProgressIndicator(progress = { shown }, modifier = Modifier.fillMaxSize())
        Text(
            text = stringResource(R.string.download_percent, (shown * 100).toInt()),
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.primary,
        )
    }
}

private val CoverSize = 52.dp
