package dev.odest.some.ui.library

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Deselect
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.material.icons.outlined.SelectAll
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.window.core.layout.WindowSizeClass
import dev.odest.some.R
import dev.odest.some.library.LocalSong
import dev.odest.some.library.LocalVideo
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLikedSong
import dev.odest.some.player.LikedVideos
import dev.odest.some.player.toKeptVideo
import dev.odest.some.ui.components.FloatingControlElevation
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.SheetTitle
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.music.MusicViewModel

/** The IDs of the items selected in a single list. */
internal class Selection<K>(initial: Set<K> = emptySet()) {
    var ids by mutableStateOf(initial)
        private set
    val active get() = ids.isNotEmpty()

    fun clear() { ids = emptySet() }
    fun toggle(id: K) { ids = if (id in ids) ids - id else ids + id }
    fun selectAll(available: Set<K>) { ids = available }
    fun retain(available: Set<K>) { ids = ids.intersect(available) }
}

/** Files on the device selected by their MediaStore IDs. */
internal typealias DeviceSelection = Selection<Long>

/** Songs or videos kept in the app, selected by the IDs the lists keep them by. */
internal typealias KeptSelection = Selection<String>

private val DeviceSelectionSaver = Saver<DeviceSelection, LongArray>(
    save = { it.ids.toLongArray() },
    restore = { Selection(it.toSet()) },
)

private val KeptSelectionSaver = Saver<KeptSelection, ArrayList<String>>(
    save = { ArrayList(it.ids) },
    restore = { Selection(it.toSet()) },
)

@Composable
internal fun rememberDeviceSelection(key: Any): DeviceSelection =
    rememberSaveable(key, saver = DeviceSelectionSaver) { Selection() }

@Composable
internal fun rememberKeptSelection(key: Any): KeptSelection =
    rememberSaveable(key, saver = KeptSelectionSaver) { Selection() }

/**
 * The toolbar for the selected songs of [songs], or null until they have been read: liking them,
 * queueing, adding them to a playlist and sharing them, and deleting them through [onDelete],
 * which the screen asks about.
 */
@Composable
internal fun SongSelectionToolbar(
    selection: DeviceSelection,
    songs: List<LocalSong>?,
    onDelete: (List<LocalSong>) -> Unit,
) {
    val context = LocalContext.current
    // The queue actions go to the same MusicViewModel as the player.
    val player: MusicViewModel = viewModel()
    val available = remember(songs) { songs?.mapTo(HashSet()) { it.id } }
    // In the list's order, which the queue keeps.
    val selected = remember(songs, selection.ids) { songs.orEmpty().filter { it.id in selection.ids } }
    val likable = remember(selected) { selected.mapNotNull { it.toLikedSong() } }
    val likedStore = remember(context) { LikedSongs(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allLiked = liked?.let { items -> items.mapTo(HashSet()) { it.id }.containsAll(likable.map { it.id }) } == true

    var adding by remember { mutableStateOf(false) }
    var added by remember { mutableStateOf(false) }
    if (adding) {
        AddSongsToPlaylistSheet(likable, onChanged = { added = true }) {
            adding = false
            if (added) selection.clear()
        }
    }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOfNotNull(
            likeAction(allLiked).takeIf { liked != null && likable.isNotEmpty() }?.let { (icon, label) ->
                LibraryAction(icon, label) { likedStore.set(likable, !allLiked) }
            },
            // The queue first, then the playlists, as in a song's menu.
            LibraryAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next) { player.playNext(selected) },
            LibraryAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue) { player.addToQueue(selected) },
            if (likable.isEmpty()) null else LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) {
                added = false
                adding = true
            },
            LibraryAction(Icons.Outlined.Share, R.string.track_share) {
                context.shareFiles(selected.map { MediaFile(it.uri, it.title) }, "audio/*")
            },
        ),
        primary = deleteAction { onDelete(selected) },
        destructive = true,
    )
}

/**
 * The toolbar for the selected videos of [videos], or null until they have been read: liking them,
 * adding them to a playlist and sharing them, and deleting them through [onDelete], which the
 * screen asks about.
 */
@Composable
internal fun VideoSelectionToolbar(
    selection: DeviceSelection,
    videos: List<LocalVideo>?,
    onDelete: (List<LocalVideo>) -> Unit,
) {
    val context = LocalContext.current
    val available = remember(videos) { videos?.mapTo(HashSet()) { it.id } }
    val selected = remember(videos, selection.ids) { videos.orEmpty().filter { it.id in selection.ids } }
    val kept = remember(selected) { selected.map { it.toKeptVideo() } }
    val likedStore = remember(context) { LikedVideos(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = null)
    val allLiked = liked?.let { items -> items.mapTo(HashSet()) { it.id }.containsAll(kept.map { it.id }) } == true

    var adding by remember { mutableStateOf(false) }
    var added by remember { mutableStateOf(false) }
    if (adding) {
        AddVideosToPlaylistSheet(kept, onChanged = { added = true }) {
            adding = false
            if (added) selection.clear()
        }
    }
    SelectionToolbar(
        selection = selection,
        available = available,
        actions = listOfNotNull(
            likeAction(allLiked).takeIf { liked != null && kept.isNotEmpty() }?.let { (icon, label) ->
                LibraryAction(icon, label) { likedStore.set(kept, !allLiked) }
            },
            LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) {
                added = false
                adding = true
            },
            LibraryAction(Icons.Outlined.Share, R.string.track_share) {
                context.shareFiles(selected.map { MediaFile(it.uri, it.title) }, "video/*")
            },
        ),
        primary = deleteAction { onDelete(selected) },
        destructive = true,
    )
}

/** Deleting the selected files, which the screen asks about first. */
internal fun deleteAction(onDelete: () -> Unit) =
    LibraryAction(Icons.Outlined.Delete, R.string.library_delete_selected, opensPanel = true, onClick = onDelete)

/** The like action's icon and label: taking the like back once every selected item is liked. */
internal fun likeAction(allLiked: Boolean): Pair<ImageVector, Int> =
    if (allLiked) Icons.Filled.Favorite to R.string.music_unlike else Icons.Outlined.FavoriteBorder to R.string.music_like

/**
 * The bar that replaces a list's top control while its items are selected: closing, the count,
 * selecting all or none, the [primary] action, such as deleting or taking the items out of the
 * list, and the other [actions], which stay in a menu on a narrow window, unless there is only one,
 * and join the bar from a medium one up. An action ends the selection once it is done; one that opens a panel or asks
 * first leaves that to what it opens.
 *
 * @param available The IDs the list holds, or null until it has been read.
 * @param destructive Whether [primary] can't be undone, which its colour warns of.
 * @param primaryEnabled Whether [primary] can be done with the items selected.
 * @param partial Whether more of the list is still to load, so selecting all takes the loaded items.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun <K> SelectionToolbar(
    selection: Selection<K>,
    available: Set<K>?,
    actions: List<LibraryAction>,
    primary: LibraryAction,
    destructive: Boolean = false,
    primaryEnabled: Boolean = true,
    partial: Boolean = false,
) {
    LaunchedEffect(available) { available?.let(selection::retain) }
    val count = selection.ids.size
    val allSelected = count == available?.size
    // From a medium window up, every action fits on the toolbar and the menu goes away.
    val wide = currentWindowAdaptiveInfoV2().windowSizeClass
        .isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND)
    var showMore by rememberSaveable { mutableStateOf(false) }
    // An action picked in the menu ends the selection once the menu has slid away.
    var endOnClose by remember { mutableStateOf(false) }
    val done = actions.map { action ->
        if (action.opensPanel) {
            LibraryAction(action.icon, action.label, opensPanel = true) {
                showMore = false
                action.onClick()
            }
        } else {
            LibraryAction(action.icon, action.label) {
                action.onClick()
                if (showMore) endOnClose = true else selection.clear()
            }
        }
    }
    // A menu of a single action would only hide it, so it stays on the toolbar at any width.
    val inline = wide || done.size <= 1
    if (showMore && selection.active && !inline) {
        LibraryActionSheet(
            done,
            onDismiss = {
                showMore = false
                if (endOnClose) {
                    endOnClose = false
                    selection.clear()
                }
            },
        ) {
            SheetTitle(stringResource(R.string.library_selected_count, count))
        }
    }
    HorizontalFloatingToolbar(
        expanded = true,
        modifier = Modifier.height(HeaderHeight + SupportingGap * 2),
        contentPadding = PaddingValues(SupportingGap),
        expandedShadowElevation = FloatingControlElevation,
    ) {
        IconButton(onClick = selection::clear, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Outlined.Close, stringResource(R.string.close))
        }
        Text(
            stringResource(R.string.library_selected_count, count),
            style = MaterialTheme.typography.titleMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.align(Alignment.CenterVertically).weight(1f, fill = false).padding(horizontal = ItemGap),
        )
        IconButton(
            onClick = { if (allSelected) selection.clear() else available?.let(selection::selectAll) },
            enabled = available != null,
            shapes = IconButtonDefaults.shapes(),
        ) {
            Icon(
                imageVector = if (allSelected) Icons.Outlined.Deselect else Icons.Outlined.SelectAll,
                contentDescription = stringResource(
                    when {
                        allSelected -> R.string.library_clear_selection
                        partial -> R.string.library_select_loaded
                        else -> R.string.library_select_all
                    },
                ),
            )
        }
        // The menu's actions slide onto the toolbar as the window widens, and back as it narrows.
        AnimatedVisibility(
            visible = inline,
            enter = fadeIn() + expandHorizontally(),
            exit = fadeOut() + shrinkHorizontally(),
        ) {
            Row {
                done.forEach { action ->
                    IconButton(onClick = action.onClick, shapes = IconButtonDefaults.shapes()) {
                        Icon(action.icon, stringResource(action.label))
                    }
                }
            }
        }
        IconButton(
            enabled = primaryEnabled,
            onClick = {
                primary.onClick()
                if (!primary.opensPanel) selection.clear()
            },
            shapes = IconButtonDefaults.shapes(),
        ) {
            Icon(
                imageVector = primary.icon,
                contentDescription = stringResource(primary.label),
                tint = if (destructive) MaterialTheme.colorScheme.error else LocalContentColor.current,
            )
        }
        AnimatedVisibility(
            visible = !inline,
            enter = fadeIn() + expandHorizontally(),
            exit = fadeOut() + shrinkHorizontally(),
        ) {
            IconButton(onClick = { showMore = true }, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.MoreVert, stringResource(R.string.player_options))
            }
        }
    }
}
