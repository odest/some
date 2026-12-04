package dev.odest.remedia.ui.assistant

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import dev.odest.remedia.R

/**
 * The assistant's button, beside the mini player's floating toolbar, in the toolbar's own vibrant
 * colors so the two read as a pair. It is built like the toolbar's FAB, but fills whatever size it
 * is given, so it can match the toolbar's height.
 */
@Composable
fun AssistantFab(onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors()
    val shape = FloatingActionButtonDefaults.shape
    Box(
        modifier = modifier
            .fillMaxSize()
            .shadow(FabElevation, shape)
            .clip(shape)
            .background(colors.toolbarContainerColor)
            .clickable(
                onClick = onClick,
                role = Role.Button,
                indication = ripple(),
                interactionSource = null,
            ),
        contentAlignment = Alignment.Center,
    ) {
        CompositionLocalProvider(LocalContentColor provides colors.toolbarContentColor) {
            Icon(Icons.Outlined.AutoAwesome, contentDescription = stringResource(R.string.assistant_open))
        }
    }
}

/** The toolbar's FABs' elevation. */
private val FabElevation = 3.dp
