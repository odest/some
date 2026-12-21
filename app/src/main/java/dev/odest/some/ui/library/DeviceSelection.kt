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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.window.core.layout.WindowSizeClass
import dev.odest.some.R
import dev.odest.some.ui.components.FloatingControlElevation
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.SheetTitle
import dev.odest.some.ui.components.SupportingGap

/** MediaStore IDs scoped to a single device list. */
internal class DeviceSelection(initial: Set<Long> = emptySet()) {
    var ids by mutableStateOf(initial)
        private set
    val active get() = ids.isNotEmpty()

    fun clear() { ids = emptySet() }
    fun toggle(id: Long) { ids = if (id in ids) ids - id else ids + id }
    fun selectAll(available: Set<Long>) { ids = available }
    fun retain(available: Set<Long>) { ids = ids.intersect(available) }
}

private val SelectionSaver = Saver<DeviceSelection, LongArray>(
    save = { it.ids.toLongArray() },
    restore = { DeviceSelection(it.toSet()) },
)

@Composable
internal fun rememberDeviceSelection(key: Any) =
    rememberSaveable(key, saver = SelectionSaver) { DeviceSelection() }

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun DeviceSelectionToolbar(selection: DeviceSelection, available: Set<Long>?, isVideo: Boolean = false) {
    LaunchedEffect(available) { available?.let(selection::retain) }
    val count = selection.ids.size
    val allSelected = count == available?.size
    // From a medium window up, every action fits on the toolbar and the menu goes away.
    val wide = currentWindowAdaptiveInfoV2().windowSizeClass
        .isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND)
    val actions = selectionActions(isVideo)
    var showMore by rememberSaveable { mutableStateOf(false) }
    if (showMore && selection.active && !wide) {
        LibraryActionSheet(actions, onDismiss = { showMore = false }) {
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
                contentDescription = stringResource(if (allSelected) R.string.library_clear_selection else R.string.library_select_all),
            )
        }
        // The menu's actions slide onto the toolbar as the window widens, and back as it narrows.
        AnimatedVisibility(
            visible = wide,
            enter = fadeIn() + expandHorizontally(),
            exit = fadeOut() + shrinkHorizontally(),
        ) {
            Row {
                actions.forEach { action ->
                    IconButton(onClick = action.onClick, shapes = IconButtonDefaults.shapes()) {
                        Icon(action.icon, stringResource(action.label))
                    }
                }
            }
        }
        IconButton(onClick = { /* Design preview only. */ }, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Outlined.Delete, stringResource(R.string.library_delete_selected), tint = MaterialTheme.colorScheme.error)
        }
        AnimatedVisibility(
            visible = !wide,
            enter = fadeIn() + expandHorizontally(),
            exit = fadeOut() + shrinkHorizontally(),
        ) {
            IconButton(onClick = { showMore = true }, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.MoreVert, stringResource(R.string.player_options))
            }
        }
    }
}

/**
 * What can be done with the whole selection besides deleting it, in the order of the single-file
 * menu. Design preview only: the choices do nothing.
 */
private fun selectionActions(isVideo: Boolean): List<LibraryAction> {
    val noop = {}
    return listOfNotNull(
        LibraryAction(Icons.Outlined.FavoriteBorder, R.string.music_like, onClick = noop),
        if (isVideo) null else LibraryAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next, onClick = noop),
        if (isVideo) null else LibraryAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue, onClick = noop),
        LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, onClick = noop),
        LibraryAction(Icons.Outlined.Share, R.string.track_share, onClick = noop),
    )
}
