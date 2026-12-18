package dev.odest.some.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.PlaylistPlay
import androidx.compose.material.icons.automirrored.filled.QueueMusic
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.library.MusicPlaylists
import dev.odest.some.library.VideoPlaylists
import dev.odest.some.music.LikedSong
import dev.odest.some.player.KeptVideo
import dev.odest.some.ui.components.rememberPanelSheetState
import kotlinx.coroutines.launch

// As the other panels: the title 24 dp from the sides, the choices 16 dp.
private val TitleHorizontalPadding = 24.dp
private val TitleVerticalPadding = 8.dp
private val ChoicesHorizontalPadding = 16.dp
private val ChoicesTopPadding = 8.dp
private val ChoicesBottomPadding = 24.dp

/** One list the item can be added to: whether it is in it now, and what a tap does. */
private class PickerRow(
    val icon: ImageVector,
    val name: String,
    val count: String,
    val isIn: Boolean,
    val toggle: () -> Unit,
)

/** The playlists an item can be added to, and how to make a new one with the item in it. */
private class PlaylistChoices(val rows: List<PickerRow>, val create: (String) -> Unit)

/** Adds [song] to one of the music playlists made in the app, or to a new one. */
@Composable
internal fun AddSongToPlaylistSheet(song: LikedSong, onDismiss: () -> Unit) {
    PlaylistPicker(songChoices(song), onDismiss)
}

/**
 * Adds [video] to one of the video playlists made in the app, or to a new one. A file on the
 * device can go in a playlist too.
 */
@Composable
internal fun AddVideoToPlaylistSheet(video: KeptVideo, onDismiss: () -> Unit) {
    PlaylistPicker(videoChoices(video), onDismiss)
}

/**
 * The choices of [AddVideoToPlaylistSheet] for a player's own panel, which gives the title and
 * [close]. A new playlist is named in the same panel.
 */
@Composable
internal fun VideoPlaylistPanel(video: KeptVideo, close: () -> Unit) {
    val choices = videoChoices(video)
    var naming by rememberSaveable { mutableStateOf(false) }
    if (naming) {
        PlaylistNameForm(
            confirmLabel = stringResource(R.string.library_new_playlist_create),
            initialName = "",
            onConfirm = { name ->
                choices.create(name)
                close()
            },
            modifier = Modifier.padding(
                start = ChoicesHorizontalPadding,
                end = ChoicesHorizontalPadding,
                top = ChoicesTopPadding,
                bottom = ChoicesBottomPadding,
            ),
        )
    } else {
        PlaylistChoiceList(choices, onNew = { naming = true }, onChosen = close)
    }
}

@Composable
private fun songChoices(song: LikedSong): PlaylistChoices {
    val context = LocalContext.current
    val store = remember(context) { MusicPlaylists(context) }
    val playlists by store.playlists.collectAsStateWithLifecycle(initialValue = emptyList())
    val rows = playlists.map { playlist ->
        val isIn = playlist.items.any { it.id == song.id }
        PickerRow(
            icon = Icons.AutoMirrored.Filled.QueueMusic,
            name = playlist.name,
            count = pluralStringResource(R.plurals.collection_count, playlist.items.size, playlist.items.size),
            isIn = isIn,
        ) { store.set(playlist.id, song, !isIn) }
    }
    return PlaylistChoices(rows) { name -> store.create(name, song) }
}

@Composable
private fun videoChoices(video: KeptVideo): PlaylistChoices {
    val context = LocalContext.current
    val store = remember(context) { VideoPlaylists(context) }
    val playlists by store.playlists.collectAsStateWithLifecycle(initialValue = emptyList())
    val rows = playlists.map { playlist ->
        val isIn = playlist.items.any { it.id == video.id }
        PickerRow(
            icon = Icons.AutoMirrored.Filled.PlaylistPlay,
            name = playlist.name,
            count = pluralStringResource(R.plurals.search_video_count, playlist.items.size, playlist.items.size),
            isIn = isIn,
        ) { store.set(playlist.id, video, !isIn) }
    }
    return PlaylistChoices(rows) { name -> store.create(name, video) }
}

/**
 * The lists to add to under a title, as in [PlaylistChoiceList]. A new playlist is named in a
 * sheet of its own, in the panel's place, and the item goes in it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlaylistPicker(choices: PlaylistChoices, onDismiss: () -> Unit) {
    var naming by remember { mutableStateOf(false) }
    if (naming) {
        NewPlaylistSheet(onCreate = choices.create, onDismiss = onDismiss)
        return
    }
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    // Slides the panel away before what comes next.
    val hideThen = { next: () -> Unit ->
        scope.launch { sheetState.hide() }.invokeOnCompletion { next() }
    }
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Text(
            text = stringResource(R.string.playlist_add),
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = TitleHorizontalPadding, vertical = TitleVerticalPadding),
        )
        PlaylistChoiceList(
            choices = choices,
            onNew = { hideThen { naming = true } },
            onChosen = { hideThen(onDismiss) },
        )
    }
}

/**
 * The lists to add to as one segmented group, a new playlist first, which calls [onNew]. A check
 * marks the lists the item is already in; a tap on one adds the item to it or takes it out, then
 * calls [onChosen].
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PlaylistChoiceList(choices: PlaylistChoices, onNew: () -> Unit, onChosen: () -> Unit) {
    val count = choices.rows.size + 1
    Column(
        verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        modifier = Modifier
            .verticalScroll(rememberScrollState())
            .padding(
                start = ChoicesHorizontalPadding,
                end = ChoicesHorizontalPadding,
                top = ChoicesTopPadding,
                bottom = ChoicesBottomPadding,
            ),
    ) {
        SegmentedListItem(
            onClick = onNew,
            shapes = ListItemDefaults.segmentedShapes(0, count),
            colors = ListItemDefaults.segmentedColors(),
            leadingContent = { Icon(Icons.Filled.Add, contentDescription = null) },
        ) {
            Text(stringResource(R.string.library_create_playlist))
        }
        choices.rows.forEachIndexed { index, row ->
            SegmentedListItem(
                onClick = {
                    row.toggle()
                    onChosen()
                },
                shapes = ListItemDefaults.segmentedShapes(index + 1, count),
                colors = ListItemDefaults.segmentedColors(),
                leadingContent = { Icon(row.icon, contentDescription = null) },
                supportingContent = { Text(row.count) },
                trailingContent = if (row.isIn) {
                    { Icon(Icons.Filled.Check, contentDescription = stringResource(R.string.playlist_in)) }
                } else {
                    null
                },
            ) {
                Text(row.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}
