package dev.odest.some.ui.tools

import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.GraphicEq
import androidx.compose.material.icons.outlined.SwapHoriz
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
import dev.odest.some.media.MediaTool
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
 * @param onPlayTrack Called with the song identified, when it is played.
 * @param onSearch Called with the name of the song identified, when it is searched for.
 * @param onOpenTransfers Opens the page of the files to and from other devices.
 * @param onOpenMediaTool Opens the page of a tool that makes something of a song or a video.
 * @param entry A widget's, a shortcut's or the tile's way to a tool, which opens right away.
 * @param onEntryOpened Called once [entry] is open, so it doesn't open again.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ToolsScreen(
    contentPadding: PaddingValues,
    onPlayTrack: (MusicTrack) -> Unit,
    onSearch: (String) -> Unit,
    onOpenTransfers: () -> Unit,
    onOpenMediaTool: (MediaTool) -> Unit,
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
        if (canRecognize) {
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
        item {
            ToolCard(
                icon = Icons.Outlined.SwapHoriz,
                shape = MaterialShapes.Cookie4Sided,
                title = stringResource(R.string.transfer_title),
                summary = stringResource(R.string.transfer_summary),
                onClick = onOpenTransfers,
            )
        }
        items(MediaTool.entries) { tool ->
            ToolCard(
                icon = tool.icon,
                shape = tool.shape,
                title = stringResource(tool.title),
                summary = stringResource(tool.summary),
                onClick = { onOpenMediaTool(tool) },
            )
        }
    }

    if (recognizing) {
        RecognitionSheet(
            onPlay = onPlayTrack,
            onSearch = onSearch,
            onDismiss = { recognizing = false },
        )
    }
}
