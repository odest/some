package dev.odest.some.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import dev.odest.some.R
import dev.odest.some.ui.components.SheetBottomPadding
import dev.odest.some.ui.components.SheetContentHorizontalPadding
import dev.odest.some.ui.components.SheetContentTopPadding
import dev.odest.some.ui.components.rememberPanelSheetState
import kotlinx.coroutines.launch

/** What the options of a playlist made in the app are showing. */
private enum class PlaylistPanel { MENU, RENAME, DELETE }

/**
 * The options button on a playlist's page, for one made in the app: it renames the playlist in a
 * sheet asking for the name, or deletes it once asked. Deleting leaves what was in it where it was.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PlaylistOptionsButton(name: String, onRename: (String) -> Unit, onDelete: () -> Unit) {
    var panel by rememberSaveable { mutableStateOf<PlaylistPanel?>(null) }
    FilledTonalIconButton(onClick = { panel = PlaylistPanel.MENU }, shapes = IconButtonDefaults.shapes()) {
        Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.player_options))
    }
    when (panel) {
        PlaylistPanel.MENU -> {
            val sheetState = rememberPanelSheetState()
            val scope = rememberCoroutineScope()
            // Slides the menu away before what was picked opens in its place.
            val open = { next: PlaylistPanel ->
                scope.launch { sheetState.hide() }.invokeOnCompletion { panel = next }
            }
            val choices = listOf(
                Triple(Icons.Outlined.Edit, R.string.playlist_rename, PlaylistPanel.RENAME),
                Triple(Icons.Outlined.Delete, R.string.playlist_delete, PlaylistPanel.DELETE),
            )
            ModalBottomSheet(onDismissRequest = { panel = null }, sheetState = sheetState) {
                Column(
                    verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
                    modifier = Modifier.padding(
                        start = SheetContentHorizontalPadding,
                        end = SheetContentHorizontalPadding,
                        top = SheetContentTopPadding,
                        bottom = SheetBottomPadding,
                    ),
                ) {
                    choices.forEachIndexed { index, (icon, label, next) ->
                        SegmentedListItem(
                            onClick = { open(next) },
                            shapes = ListItemDefaults.segmentedShapes(index, choices.size),
                            colors = ListItemDefaults.segmentedColors(),
                            leadingContent = { Icon(icon, contentDescription = null) },
                        ) {
                            Text(stringResource(label))
                        }
                    }
                }
            }
        }
        PlaylistPanel.RENAME -> RenamePlaylistSheet(name, onRename = onRename, onDismiss = { panel = null })
        PlaylistPanel.DELETE -> AlertDialog(
            onDismissRequest = { panel = null },
            title = { Text(stringResource(R.string.library_delete_title, name)) },
            text = { Text(stringResource(R.string.playlist_delete_message)) },
            confirmButton = {
                TextButton(onClick = {
                    panel = null
                    onDelete()
                }) { Text(stringResource(R.string.library_delete)) }
            },
            dismissButton = {
                TextButton(onClick = { panel = null }) { Text(stringResource(R.string.library_delete_cancel)) }
            },
        )
        null -> Unit
    }
}
