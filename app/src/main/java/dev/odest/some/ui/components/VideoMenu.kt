package dev.odest.some.ui.components

import android.content.Context
import android.content.Intent
import android.widget.Toast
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
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import dev.odest.some.ui.library.AddVideoToPlaylistSheet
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
import dev.odest.some.R
import dev.odest.some.download.Downloads
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.outlined.RemoveCircleOutline
import dev.odest.some.player.canWatchLater
import dev.odest.some.player.toKeptVideo
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.launch

/** The video's ID, read from its URL, or null if the URL holds none. */
val YouTubeVideo.videoId: String? get() = parseYouTubeLink(url)?.videoId

/** One choice in [VideoMenu]. */
private class VideoAction(val icon: ImageVector, val label: Int, val onClick: () -> Unit)

/**
 * What can be done with a YouTube video besides watching it, in a bottom sheet opened by a long
 * press on its row: the video on top, its choices below as one segmented group. It likes the
 * video, saves it to watch later, adds it to a playlist, and downloads it as
 * a video or as music, as the share sheet's entries do; YouTube Music knows every video, so its
 * audio gets the title and channel. A live stream has no file to download, which a tap on either
 * says.
 *
 * @param onRemoveFromPlaylist Takes the video out of the playlist whose page the menu opened on, or
 *   null anywhere else.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VideoMenu(video: YouTubeVideo, onDismiss: () -> Unit, onRemoveFromPlaylist: (() -> Unit)? = null) {
    val context = LocalContext.current
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()

    // Slides the sheet away before it leaves, instead of cutting it off.
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val requestDownload = rememberDownloadRequest(onFinished = { close() })

    val kept = remember(video) { video.toKeptVideo() }
    val like = rememberVideoLike(kept)
    val watchLater = rememberWatchLater(kept.takeIf(::canWatchLater))
    // The playlists to add to, which open in the menu's place once it has slid away.
    var adding by remember { mutableStateOf(false) }
    if (adding) {
        AddVideoToPlaylistSheet(kept, onDismiss)
        return
    }
    val videoId = video.videoId
    val download = { start: (String) -> Unit ->
        if (video.isLive) {
            Toast.makeText(context, R.string.download_live_unsupported, Toast.LENGTH_SHORT).show()
            close()
        } else if (videoId != null) {
            requestDownload { start(videoId) }
        }
    }
    val actions = listOfNotNull(
        VideoAction(like.icon, like.label) {
            like.toggle()
            close()
        },
        // A live stream is gone once it ends.
        if (!video.isLive) {
            VideoAction(watchLater.icon, watchLater.label) {
                watchLater.toggle()
                close()
            }
        } else {
            null
        },
        if (!video.isLive) {
            VideoAction(Icons.Outlined.LibraryAdd, R.string.playlist_add) {
                scope.launch { sheetState.hide() }.invokeOnCompletion { adding = true }
            }
        } else {
            null
        },
        onRemoveFromPlaylist?.let { remove ->
            VideoAction(Icons.Outlined.RemoveCircleOutline, R.string.playlist_remove) {
                remove()
                close()
            }
        },
        if (videoId != null) {
            VideoAction(Icons.Outlined.SmartDisplay, R.string.track_download_video) {
                download { id -> Downloads.downloadVideo(context, id, video.title) }
            }
        } else {
            null
        },
        if (videoId != null) {
            VideoAction(Icons.Outlined.MusicNote, R.string.track_download_music) {
                download { id -> Downloads.downloadSong(context, id) }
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
            // Scrolls on a short screen, where the choices don't all fit under the header.
            modifier = Modifier
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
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
