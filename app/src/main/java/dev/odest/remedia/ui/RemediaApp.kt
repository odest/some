package dev.odest.remedia.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.VideoFile
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ShortNavigationBar
import androidx.compose.material3.ShortNavigationBarItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import androidx.graphics.shapes.RoundedPolygon
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberNavBackStack
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import dev.odest.remedia.R
import dev.odest.remedia.ui.components.EmptyState
import dev.odest.remedia.ui.components.TabScreen
import dev.odest.remedia.ui.home.HomeScreen
import dev.odest.remedia.ui.player.VideoPlayerScreen
import dev.odest.remedia.ui.player.YouTubeStreamScreen
import dev.odest.remedia.youtube.LiveStream
import kotlinx.serialization.Serializable

/** The tabbed main screen with the navigation bar. */
@Serializable
internal data object TabsRoute : NavKey

/** Full-screen playback of the video at [uri]. */
@Serializable
internal data class VideoPlayerRoute(val uri: String) : NavKey

/** Full-screen playback of the YouTube live stream at [url]. */
@Serializable
internal data class YouTubeStreamRoute(val url: String, val title: String) : NavKey

/** The app's top-level destinations, in navigation bar order. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private enum class Destination(
    @StringRes val label: Int,
    val selectedIcon: ImageVector,
    val unselectedIcon: ImageVector,
    val emptyShape: RoundedPolygon,
    @StringRes val emptyMessage: Int,
) {
    HOME(R.string.tab_home, Icons.Filled.Home, Icons.Outlined.Home, MaterialShapes.Cookie9Sided, R.string.empty_home),
    SEARCH(R.string.tab_search, Icons.Filled.Search, Icons.Outlined.Search, MaterialShapes.SoftBurst, R.string.empty_search),
    LIBRARY(R.string.tab_library, Icons.Filled.Folder, Icons.Outlined.Folder, MaterialShapes.Clover4Leaf, R.string.empty_library),
    SETTINGS(R.string.tab_settings, Icons.Filled.Settings, Icons.Outlined.Settings, MaterialShapes.Cookie4Sided, R.string.empty_settings),
}

@Composable
fun RemediaApp() {
    val backStack = rememberNavBackStack(TabsRoute)

    NavDisplay(
        backStack = backStack,
        onBack = { backStack.removeLastOrNull() },
        // Scopes each entry's ViewModels to that entry, so a player is released when its screen is popped.
        entryDecorators = listOf(
            rememberSaveableStateHolderNavEntryDecorator(),
            rememberViewModelStoreNavEntryDecorator(),
        ),
        entryProvider = entryProvider {
            entry<TabsRoute> {
                Tabs(
                    onOpenVideo = { uri -> backStack.add(VideoPlayerRoute(uri.toString())) },
                    onOpenStream = { stream -> backStack.add(YouTubeStreamRoute(stream.url, stream.title)) },
                )
            }
            entry<VideoPlayerRoute> { route ->
                VideoPlayerScreen(
                    uri = route.uri.toUri(),
                    onBack = { backStack.removeLastOrNull() },
                )
            }
            entry<YouTubeStreamRoute> { route ->
                YouTubeStreamScreen(
                    url = route.url,
                    title = route.title,
                    onBack = { backStack.removeLastOrNull() },
                )
            }
        },
    )
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Tabs(onOpenVideo: (Uri) -> Unit, onOpenStream: (LiveStream) -> Unit) {
    var current by rememberSaveable { mutableStateOf(Destination.HOME) }

    // Back from another destination returns to Home before leaving the app.
    BackHandler(enabled = current != Destination.HOME) {
        current = Destination.HOME
    }

    // The system file picker grants read access to the chosen video without a storage permission,
    // and, unlike the photo picker, reports the file's real name.
    val pickVideo = rememberLauncherForActivityResult(OpenDocument()) { uri ->
        uri?.let(onOpenVideo)
    }

    Scaffold(
        bottomBar = {
            // Material 3 Expressive flexible navigation bar; items stack icon over label.
            ShortNavigationBar {
                Destination.entries.forEach { destination ->
                    val selected = destination == current
                    ShortNavigationBarItem(
                        selected = selected,
                        onClick = { current = destination },
                        icon = {
                            Icon(
                                imageVector = if (selected) destination.selectedIcon else destination.unselectedIcon,
                                contentDescription = null,
                            )
                        },
                        label = { Text(stringResource(destination.label)) },
                    )
                }
            }
        },
    ) { innerPadding ->
        val emptyState: @Composable (Modifier) -> Unit = { modifier ->
            EmptyState(
                icon = current.unselectedIcon,
                shape = current.emptyShape,
                title = stringResource(R.string.empty_title),
                message = stringResource(current.emptyMessage),
                modifier = modifier,
            )
        }
        TabScreen(
            title = stringResource(current.label),
            modifier = Modifier
                .padding(innerPadding)
                .consumeWindowInsets(innerPadding),
            floatingActionButton = {
                if (current == Destination.LIBRARY) {
                    ExtendedFloatingActionButton(
                        text = { Text(stringResource(R.string.open_video)) },
                        icon = { Icon(Icons.Filled.VideoFile, contentDescription = null) },
                        onClick = { pickVideo.launch(arrayOf("video/*")) },
                    )
                }
            },
        ) { contentPadding ->
            when (current) {
                Destination.HOME -> HomeScreen(
                    contentPadding = contentPadding,
                    emptyState = emptyState,
                    onOpenStream = onOpenStream,
                )
                else -> emptyState(
                    Modifier
                        .fillMaxSize()
                        .padding(contentPadding)
                        .consumeWindowInsets(contentPadding),
                )
            }
        }
    }
}
