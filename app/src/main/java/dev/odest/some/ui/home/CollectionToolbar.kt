package dev.odest.some.ui.home

import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import dev.odest.some.R
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.HeaderHeight

internal val CollectionContentTop = EdgePadding + HeaderHeight + EdgePadding

/** Floating controls over artwork; no bar surface or pinned title. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CollectionToolbar(onBack: () -> Unit, action: @Composable () -> Unit = {}) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(EdgePadding).height(HeaderHeight),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        FilledTonalIconButton(onClick = onBack, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.player_back))
        }
        action()
    }
}
