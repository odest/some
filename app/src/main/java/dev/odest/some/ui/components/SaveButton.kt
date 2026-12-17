package dev.odest.some.ui.components

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconToggleButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.youtube.SavedCollections
import kotlinx.coroutines.launch

/**
 * The button on an album's or playlist's page that keeps it in the library, and takes it out again.
 * It shows whether [collection] is saved, and waits until the saved ones have been read.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SaveButton(collection: SavedCollection, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val context = LocalContext.current
    val saved = remember(context) { SavedCollections(context) }
    val items by saved.items.collectAsStateWithLifecycle(initialValue = null)
    val scope = rememberCoroutineScope()
    val isSaved = items?.any { it.kind == collection.kind && it.id == collection.id } == true
    FilledTonalIconToggleButton(
        checked = isSaved,
        onCheckedChange = { save ->
            scope.launch { if (save) saved.add(collection) else saved.remove(collection.kind, collection.id) }
        },
        enabled = enabled && items != null,
        shapes = IconButtonDefaults.toggleableShapes(),
        modifier = modifier,
    ) {
        Icon(
            if (isSaved) Icons.Filled.Bookmark else Icons.Outlined.BookmarkBorder,
            stringResource(if (isSaved) R.string.collection_unsave else R.string.collection_save),
        )
    }
}
