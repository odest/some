package dev.odest.some.ui.music

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.material.icons.outlined.LibraryAdd
import dev.odest.some.ui.library.AddSongToPlaylistSheet
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.media3.common.MediaItem
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.download.toVideoToDownload
import dev.odest.some.music.toLikedSong
import dev.odest.some.music.toLocalSong
import dev.odest.some.music.toTrack
import dev.odest.some.ui.components.LocalVideoDownloader
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.ui.components.rememberLike
import dev.odest.some.ui.components.SheetBottomPadding
import dev.odest.some.ui.components.SheetContentHorizontalPadding
import dev.odest.some.ui.components.SheetContentTopPadding
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.ui.home.LocalOpenArtist
import dev.odest.some.ui.library.shareFile
import kotlinx.coroutines.launch

/** One choice in [PlayerMenu]. */
private class PlayerMenuAction(val icon: ImageVector, val label: String, val onClick: () -> Unit)

/**
 * The music player's options for the song playing, in a bottom sheet opened by the button at its
 * top end: the song's own menu as one segmented group, the like first, without the queue actions,
 * since the song is already playing.
 *
 * A YouTube Music song is liked, downloaded as music or as its video, opens its artists, and
 * shares its link; a song on the device is liked and shares its file.
 *
 * @param item The song playing, or null while nothing is.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PlayerMenu(item: MediaItem?, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val choose = { action: () -> Unit ->
        action()
        close()
    }
    val videos = LocalVideoDownloader.current
    val requestDownload = rememberDownloadRequest(onFinished = { close() })
    val openArtist = LocalOpenArtist.current
    val liked = remember(item) { item?.toLikedSong() }
    val track = remember(liked) { liked?.toTrack() }
    val local = remember(liked) { liked?.toLocalSong() }
    val like = rememberLike(liked)
    val likeAction = PlayerMenuAction(like.icon, stringResource(like.label)) {
        choose { like.toggle() }
    }
    // The playlists to add to open in the menu's place, once it has slid away.
    var adding by remember { mutableStateOf(false) }
    if (adding && liked != null) {
        AddSongToPlaylistSheet(liked, onDismiss)
        return
    }
    val addAction = PlayerMenuAction(Icons.Outlined.LibraryAdd, stringResource(R.string.playlist_add)) {
        scope.launch { sheetState.hide() }.invokeOnCompletion { adding = true }
    }

    val actions = when {
        track != null -> listOf(
            likeAction,
            addAction,
            PlayerMenuAction(Icons.Outlined.MusicNote, stringResource(R.string.track_download_music)) {
                requestDownload { Downloads.downloadSong(context, track) }
            },
            // The song itself if it is a video, or its music video; a song that is only audio has
            // none, which the download says once it has looked.
            PlayerMenuAction(Icons.Outlined.SmartDisplay, stringResource(R.string.track_download_video)) {
                requestDownload { videos.download(track.toVideoToDownload()) }
            },
        ) + track.artistLinks.map { link ->
            PlayerMenuAction(Icons.Outlined.Person, stringResource(R.string.artist_open_named, link.name)) {
                choose { openArtist(link) }
            }
        } + PlayerMenuAction(Icons.Outlined.Share, stringResource(R.string.share)) {
            choose { context.shareSong(track.videoId) }
        }
        local != null -> listOf(
            likeAction,
            addAction,
            PlayerMenuAction(Icons.Outlined.Share, stringResource(R.string.share)) {
                choose { context.shareFile(local.uri, local.title, "audio/*") }
            },
        )
        else -> emptyList()
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            // Scrolls on a short screen, where the choices don't all fit.
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(
                start = SheetContentHorizontalPadding,
                end = SheetContentHorizontalPadding,
                top = SheetContentTopPadding,
                bottom = SheetBottomPadding,
            ),
        ) {
            actions.forEachIndexed { index, action ->
                SegmentedListItem(
                    onClick = action.onClick,
                    shapes = ListItemDefaults.segmentedShapes(index, actions.size),
                    colors = ListItemDefaults.segmentedColors(),
                    leadingContent = { Icon(action.icon, contentDescription = null) },
                ) {
                    Text(action.label)
                }
            }
        }
    }
}

/** Shares the song's YouTube Music link through the system's share sheet, as its menu does. */
private fun Context.shareSong(videoId: String) {
    val send = Intent(Intent.ACTION_SEND)
        .setType("text/plain")
        .putExtra(Intent.EXTRA_TEXT, "https://music.youtube.com/watch?v=$videoId")
    startActivity(Intent.createChooser(send, null))
}
