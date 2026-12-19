package dev.odest.some.ui.library

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import dev.odest.some.ui.components.rememberPanelSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import dev.odest.some.ui.components.MenuHeader
import dev.odest.some.ui.components.sheetChoices
import kotlinx.coroutines.launch

/**
 * One choice in a [LibraryMenu]; the menu closes once it is picked.
 *
 * @param opensPanel For a choice that opens another panel in the menu's place: it runs once the
 *   menu has slid away, and the menu's owner, which shows that panel, isn't dismissed.
 */
class LibraryAction(
    val icon: ImageVector,
    @param:StringRes val label: Int,
    val opensPanel: Boolean = false,
    val onClick: () -> Unit,
)

/**
 * What can be done with a file in the Library besides playing it, in a bottom sheet opened by a
 * long press, as the video and song menus elsewhere: the file on top, with its [art], [title] and
 * [subtitle], and its choices below as one segmented group.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LibraryMenu(
    title: String,
    subtitle: String?,
    actions: List<LibraryAction>,
    onDismiss: () -> Unit,
    art: @Composable () -> Unit,
) {
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        MenuHeader(title, subtitle, art)
        Column(
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            modifier = Modifier.sheetChoices(),
        ) {
            actions.forEachIndexed { index, action ->
                SegmentedListItem(
                    onClick = {
                        if (!action.opensPanel) action.onClick()
                        // Slides the sheet away before it leaves, instead of cutting it off.
                        scope.launch { sheetState.hide() }.invokeOnCompletion {
                            if (action.opensPanel) action.onClick() else onDismiss()
                        }
                    },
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

/**
 * Shares the file at [uri] through the system's share sheet, letting the app picked read it. The
 * file goes in the clip as well, labelled with [title], which is how the read access reaches the
 * app picked.
 */
fun Context.shareFile(uri: Uri, title: String, fallbackType: String) {
    val send = Intent(Intent.ACTION_SEND)
        .setType(contentResolver.getType(uri) ?: fallbackType)
        .putExtra(Intent.EXTRA_STREAM, uri)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    send.clipData = ClipData.newUri(contentResolver, title, uri)
    startActivity(Intent.createChooser(send, null))
}
