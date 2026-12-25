package dev.odest.some.ui.tools

import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.GraphicEq
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialShapes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import dev.odest.some.AppEntry
import dev.odest.some.R
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ScrollToTopOnReselect
import dev.odest.some.ui.components.VideoCardMinWidth
import dev.odest.some.youtube.MusicTrack

/**
 * The Tools tab: what the app can do besides playing, a card each. A phone shows them one below the
 * other and a wider window side by side, as it does video cards. A tool opens over the tab, so
 * going back from it returns to the cards.
 *
 * @param emptyState Shows on a device none of the tools work on.
 * @param onPlayTrack Called with the song identified, when it is played.
 * @param onSearch Called with the name of the song identified, when it is searched for.
 * @param entry A widget's, a shortcut's or the tile's way to a tool, which opens right away.
 * @param onEntryOpened Called once [entry] is open, so it doesn't open again.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ToolsScreen(
    contentPadding: PaddingValues,
    emptyState: @Composable (Modifier) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onSearch: (String) -> Unit,
    entry: AppEntry?,
    onEntryOpened: () -> Unit,
) {
    val context = LocalContext.current
    // Identifying music needs a microphone.
    val canRecognize = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE) }
    var recognizing by remember { mutableStateOf(false) }
    LaunchedEffect(entry) {
        if (entry != AppEntry.RECOGNIZE) return@LaunchedEffect
        recognizing = canRecognize
        onEntryOpened()
    }

    if (canRecognize) {
        val gridState = rememberLazyGridState()
        ScrollToTopOnReselect(gridState)
        LazyVerticalGrid(
            columns = GridCells.Adaptive(VideoCardMinWidth),
            state = gridState,
            contentPadding = PaddingValues(
                start = EdgePadding,
                top = EdgePadding + contentPadding.calculateTopPadding(),
                end = EdgePadding,
                bottom = EdgePadding + contentPadding.calculateBottomPadding(),
            ),
            horizontalArrangement = Arrangement.spacedBy(ItemGap),
            verticalArrangement = Arrangement.spacedBy(ItemGap),
            modifier = Modifier.fillMaxSize(),
        ) {
            item {
                ToolCard(
                    icon = Icons.Outlined.GraphicEq,
                    shape = MaterialShapes.Cookie9Sided,
                    title = stringResource(R.string.recognition_button),
                    summary = stringResource(R.string.recognition_summary),
                    onClick = { recognizing = true },
                )
            }
        }
    } else {
        emptyState(Modifier.fillMaxSize().padding(contentPadding))
    }

    if (recognizing) {
        RecognitionSheet(
            onPlay = onPlayTrack,
            onSearch = onSearch,
            onDismiss = { recognizing = false },
        )
    }
}
