package dev.odest.remedia.ui.components

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.download.Downloads
import dev.odest.remedia.share.parseYouTubeLink
import dev.odest.remedia.youtube.YouTubeVideo
import kotlinx.coroutines.launch

/** The video's ID, read from its URL, or null if the URL holds none. */
val YouTubeVideo.videoId: String? get() = parseYouTubeLink(url)?.videoId

/** One choice in [VideoMenu]. */
private class VideoAction(val icon: ImageVector, val label: Int, val onClick: () -> Unit)

/**
 * What can be done with a YouTube video besides watching it, in a bottom sheet opened by a long
 * press on its row: the video on top, its choices below as one segmented group. Live streams
 * can't be downloaded, so they offer only sharing.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VideoMenu(video: YouTubeVideo, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val sheetState = rememberBottomSheetState(initialValue = SheetValue.Hidden)
    val scope = rememberCoroutineScope()

    // Slides the sheet away before it leaves, instead of cutting it off.
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val requestDownload = rememberDownloadRequest(onFinished = { close() })

    val videoId = video.videoId
    val actions = listOfNotNull(
        if (!video.isLive && videoId != null) {
            VideoAction(Icons.Outlined.Download, R.string.track_download) {
                requestDownload { Downloads.downloadVideo(context, videoId, video.title) }
            }
        } else {
            null
        },
        VideoAction(Icons.Outlined.Share, R.string.track_share) {
            context.share(video)
            close()
        },
    )

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Header(video)
        Column(
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
        ) {
            actions.forEachIndexed { index, action ->
                SegmentedListItem(
                    onClick = action.onClick,
                    shapes = ListItemDefaults.segmentedShapes(index, actions.size),
                    colors = ListItemDefaults.segmentedColors(),
                    leadingContent = { Icon(action.icon, contentDescription = null) },
                ) {
                    Text(stringResource(action.label))
                }
            }
        }
    }
}

/** The video the menu is for: its thumbnail, as in the lists, and its title and channel. */
@Composable
private fun Header(video: YouTubeVideo) {
    Row(
        modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(112.dp)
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
        }
        Spacer(Modifier.width(16.dp))
        Column {
            Text(
                text = video.title,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            video.channelName?.let { channel ->
                Text(
                    text = channel,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** Shares the video's YouTube link through the system's share sheet. */
private fun Context.share(video: YouTubeVideo) {
    val send = Intent(Intent.ACTION_SEND)
        .setType("text/plain")
        .putExtra(Intent.EXTRA_TEXT, video.url)
    startActivity(Intent.createChooser(send, null))
}
