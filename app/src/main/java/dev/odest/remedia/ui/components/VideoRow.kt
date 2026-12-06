package dev.odest.remedia.ui.components

import android.icu.text.CompactDecimalFormat
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.download.Downloads
import dev.odest.remedia.player.formatTime
import dev.odest.remedia.youtube.YouTubeVideo

/**
 * Formats a video's details line: its view count, or for live streams how many are watching,
 * and when it was uploaded. Remembered, since creating an ICU formatter is slow; one per row
 * would make scrolling stutter.
 */
@Composable
fun rememberVideoDetails(): (YouTubeVideo) -> String {
    val locale = LocalConfiguration.current.locales[0]
    val resources = LocalContext.current.resources
    return remember(locale, resources) {
        val countFormat = CompactDecimalFormat.getInstance(locale, CompactDecimalFormat.CompactStyle.SHORT)
        val text: (YouTubeVideo) -> String = { video ->
            val count = video.viewCount?.let { views ->
                resources.getQuantityString(
                    if (video.isLive) R.plurals.live_watching else R.plurals.search_views,
                    views.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(),
                    countFormat.format(views),
                )
            }
            listOfNotNull(count, video.uploaded).joinToString(" · ")
        }
        text
    }
}

/**
 * A thumbnail with the length or a live badge, next to the title, channel and [details]. While
 * the video downloads, its progress shows over the thumbnail.
 *
 * @param details From [rememberVideoDetails].
 * @param onLongClick Opens what else can be done with the video.
 */
@Composable
fun VideoRow(
    video: YouTubeVideo,
    details: String,
    liveBadge: String,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
    ) {
        Box(
            modifier = Modifier
                .width(168.dp)
                .aspectRatio(16f / 9f)
                .clip(MaterialTheme.shapes.large)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        ) {
            AsyncImage(
                model = video.thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            val badgeModifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(6.dp)
            if (video.isLive) {
                LiveBadge(text = liveBadge, modifier = badgeModifier)
            } else if (video.durationSeconds != null) {
                Surface(
                    color = Color.Black.copy(alpha = 0.7f),
                    contentColor = Color.White,
                    shape = MaterialTheme.shapes.small,
                    modifier = badgeModifier,
                ) {
                    Text(
                        text = formatTime(video.durationSeconds * 1_000),
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                    )
                }
            }
            val progress = downloadProgress(video.videoId?.let(Downloads::videoKey))
            // Named in full, since the RowScope one doesn't apply inside the thumbnail's Box.
            androidx.compose.animation.AnimatedVisibility(visible = progress != null, enter = fadeIn(), exit = fadeOut()) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(MaterialTheme.colorScheme.scrim.copy(alpha = 0.6f)),
                    contentAlignment = Alignment.Center,
                ) {
                    // Full while fading out, once the video has left the downloads.
                    DownloadProgress(
                        progress = progress ?: 1f,
                        textColor = Color.White,
                        modifier = Modifier.size(52.dp),
                    )
                }
            }
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = video.title,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            video.channelName?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (details.isNotEmpty()) {
                Text(
                    text = details,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
