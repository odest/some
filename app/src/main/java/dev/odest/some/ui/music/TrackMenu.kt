package dev.odest.some.ui.music

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.material.icons.outlined.RemoveCircleOutline
import dev.odest.some.ui.home.LocalOpenArtist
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
import dev.odest.some.ui.library.AddSongToPlaylistSheet
import dev.odest.some.music.toLikedSong
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.rememberLike
import dev.odest.some.download.Downloads
import dev.odest.some.ui.components.coverSeed
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.youtube.MusicTrack
import kotlinx.coroutines.launch

/** One choice in [TrackMenu]. */
private class MenuAction(
    val icon: ImageVector,
    val label: String,
    val onClick: () -> Unit,
)

/**
 * What can be done with a YouTube Music song besides playing it, in a bottom sheet opened by a
 * long press on its row: the song on top, its choices below as one segmented group, the like
 * first.
 *
 * The queue actions go to the same [MusicViewModel] as the player, since the tabs and their
 * screens share one ViewModel store.
 *
 * @param onRemoveFromPlaylist Takes the song out of the playlist whose page the menu opened on, or
 *   null anywhere else.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TrackMenu(track: MusicTrack, onDismiss: () -> Unit, onRemoveFromPlaylist: (() -> Unit)? = null) {
    val context = LocalContext.current
    val music: MusicViewModel = viewModel()
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()

    // Slides the sheet away before it leaves, instead of cutting it off.
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val choose = { action: () -> Unit ->
        action()
        close()
    }
    val requestDownload = rememberDownloadRequest(onFinished = { close() })
    val openArtist = LocalOpenArtist.current
    val liked = remember(track) { track.toLikedSong() }
    val like = rememberLike(liked)
    // The playlists to add to open in the menu's place, once it has slid away.
    var adding by remember { mutableStateOf(false) }
    if (adding && liked != null) {
        AddSongToPlaylistSheet(liked, onDismiss)
        return
    }

    val actions = listOfNotNull(
        MenuAction(like.icon, stringResource(like.label)) {
            choose { like.toggle() }
        },
        // The queue first, then the playlists, so the two kinds of list don't mix.
        MenuAction(Icons.AutoMirrored.Outlined.PlaylistPlay, stringResource(R.string.track_play_next)) {
            choose { music.playNext(track) }
        },
        MenuAction(Icons.AutoMirrored.Outlined.QueueMusic, stringResource(R.string.track_add_to_queue)) {
            choose { music.addToQueue(track) }
        },
        liked?.let {
            MenuAction(Icons.Outlined.LibraryAdd, stringResource(R.string.playlist_add)) {
                scope.launch { sheetState.hide() }.invokeOnCompletion { adding = true }
            }
        },
        onRemoveFromPlaylist?.let { remove ->
            MenuAction(Icons.Outlined.RemoveCircleOutline, stringResource(R.string.playlist_remove)) {
                choose(remove)
            }
        },
        MenuAction(Icons.Outlined.MusicNote, stringResource(R.string.track_download_music)) {
            requestDownload { Downloads.downloadSong(context, track) }
        },
        // The song itself if it is a video, or its music video; a song that is only audio has
        // none, which the download says once it has looked.
        MenuAction(Icons.Outlined.SmartDisplay, stringResource(R.string.track_download_video)) {
            requestDownload { Downloads.downloadSongVideo(context, track.videoId) }
        },
    ) + track.artistLinks.map { link ->
        MenuAction(Icons.Outlined.Person, stringResource(R.string.artist_open_named, link.name)) {
            choose { openArtist(link) }
        }
    } + MenuAction(Icons.Outlined.Share, stringResource(R.string.track_share)) {
        choose { context.share(track) }
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Header(track)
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
                    Text(action.label)
                }
            }
        }
    }
}

/** The song the menu is for: its cover in the song's own shape, as in the lists, and its names. */
@Composable
private fun Header(track: MusicTrack) {
    Row(
        modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(64.dp)
                .clip(coverShape(track.coverSeed))
                .background(MaterialTheme.colorScheme.secondaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.MusicNote,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSecondaryContainer,
            )
            AsyncImage(
                model = track.thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
        Spacer(Modifier.width(16.dp))
        Column {
            Text(
                text = track.title,
                style = MaterialTheme.typography.titleLarge,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            track.artists?.let { artists ->
                Text(
                    text = artists,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** Shares the song's YouTube Music link through the system's share sheet. */
private fun Context.share(track: MusicTrack) {
    val send = Intent(Intent.ACTION_SEND)
        .setType("text/plain")
        .putExtra(Intent.EXTRA_TEXT, "https://music.youtube.com/watch?v=${track.videoId}")
    startActivity(Intent.createChooser(send, null))
}
