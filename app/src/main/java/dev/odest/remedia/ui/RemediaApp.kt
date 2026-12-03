package dev.odest.remedia.ui

import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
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
import androidx.graphics.shapes.RoundedPolygon
import dev.odest.remedia.R
import dev.odest.remedia.ui.components.TabScreen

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

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun RemediaApp() {
    var current by rememberSaveable { mutableStateOf(Destination.HOME) }

    // Back from another destination returns to Home before leaving the app.
    BackHandler(enabled = current != Destination.HOME) {
        current = Destination.HOME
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
        TabScreen(
            title = stringResource(current.label),
            emptyIcon = current.unselectedIcon,
            emptyShape = current.emptyShape,
            emptyTitle = stringResource(R.string.empty_title),
            emptyMessage = stringResource(current.emptyMessage),
            modifier = Modifier
                .padding(innerPadding)
                .consumeWindowInsets(innerPadding),
        )
    }
}
