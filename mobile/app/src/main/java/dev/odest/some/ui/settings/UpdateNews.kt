package dev.odest.some.ui.settings

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import dev.odest.some.R
import dev.odest.some.settings.AppUpdates
import kotlinx.coroutines.flow.filterNotNull

/**
 * Looks for a new version of the app as it comes to the screen, and tells of it once.
 *
 * @param canTell Whether nothing lies over the page, such as a player.
 * @param inSettings Whether Settings is open, which has a card for it.
 */
@Composable
internal fun UpdateNews(canTell: Boolean, inSettings: Boolean, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val updates = remember { AppUpdates(context) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { updates.lookIfDue() }
    }

    val host = remember { SnackbarHostState() }
    val untold by updates.untold.collectAsStateWithLifecycle(initialValue = null)
    val tells by rememberUpdatedState(canTell)
    val isInSettings by rememberUpdatedState(inSettings)
    val resources by rememberUpdatedState(LocalResources.current)
    val links by rememberUpdatedState(LocalUriHandler.current)
    LaunchedEffect(host) {
        snapshotFlow { untold.takeIf { tells } }.filterNotNull().collect { version ->
            updates.tell(version)
            if (isInSettings) return@collect
            val result = host.showSnackbar(
                message = resources.getString(R.string.update_title, version.name),
                actionLabel = resources.getString(R.string.update_open),
                duration = SnackbarDuration.Long,
            )
            if (result == SnackbarResult.ActionPerformed) links.open(version.page)
        }
    }
    SnackbarHost(host, modifier)
}
