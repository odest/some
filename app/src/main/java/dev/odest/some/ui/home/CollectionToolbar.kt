package dev.odest.some.ui.home

import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import dev.odest.some.R

internal val CollectionEdge = 16.dp
internal val CollectionToolbarHeight = 48.dp
internal val CollectionContentTop = CollectionEdge + CollectionToolbarHeight + CollectionEdge

/** Floating controls over artwork; no bar surface or pinned title. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CollectionToolbar(onBack: () -> Unit, action: @Composable () -> Unit = {}) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(CollectionEdge).height(CollectionToolbarHeight),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        FilledTonalIconButton(onClick = onBack, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.player_back))
        }
        action()
    }
}
