package dev.odest.remedia.ui.music

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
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
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.MusicNote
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
import androidx.core.content.ContextCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.download.SongDownloads
import dev.odest.remedia.ui.components.coverSeed
import dev.odest.remedia.ui.components.coverShape
import dev.odest.remedia.youtube.MusicTrack
import kotlinx.coroutines.launch

/** One choice in [TrackMenu]. */
private class MenuAction(val icon: ImageVector, val label: Int, val onClick: () -> Unit)

/**
 * What can be done with a YouTube Music song besides playing it, in a bottom sheet opened by a
 * long press on its row: the song on top, its choices below as one segmented group.
 *
 * The queue actions go to the same [MusicViewModel] as the player, since the tabs and their
 * screens share one ViewModel store.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TrackMenu(track: MusicTrack, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val music: MusicViewModel = viewModel()
    val sheetState = rememberBottomSheetState(initialValue = SheetValue.Hidden)
    val scope = rememberCoroutineScope()

    // Slides the sheet away before it leaves, instead of cutting it off.
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val choose = { action: () -> Unit ->
        action()
        close()
    }
    // Saving needs storage before Android 10; notifications are only asked for, not needed.
    val permissions = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { results ->
        if (SongDownloads.storagePermission.let { it == null || results[it] == true || context.isGranted(it) }) {
            SongDownloads.download(context, track)
        }
        close()
    }

    val actions = listOf(
        MenuAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next) {
            choose { music.playNext(track) }
        },
        MenuAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue) {
            choose { music.addToQueue(track) }
        },
        MenuAction(Icons.Outlined.Download, R.string.track_download) {
            val missing = listOfNotNull(SongDownloads.storagePermission, SongDownloads.notificationPermission)
                .filterNot(context::isGranted)
            if (missing.isEmpty()) {
                choose { SongDownloads.download(context, track) }
            } else {
                permissions.launch(missing.toTypedArray())
            }
        },
        MenuAction(Icons.Outlined.Share, R.string.track_share) {
            choose { context.share(track) }
        },
    )

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Header(track)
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

private fun Context.isGranted(permission: String) =
    ContextCompat.checkSelfPermission(this, permission) == PackageManager.PERMISSION_GRANTED

/** Shares the song's YouTube Music link through the system's share sheet. */
private fun Context.share(track: MusicTrack) {
    val send = Intent(Intent.ACTION_SEND)
        .setType("text/plain")
        .putExtra(Intent.EXTRA_TEXT, "https://music.youtube.com/watch?v=${track.videoId}")
    startActivity(Intent.createChooser(send, null))
}
