package dev.odest.some.ui.tools

import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.odest.some.AppEntry
import dev.odest.some.R
import dev.odest.some.media.MediaTool
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ScrollToTopOnReselect
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.VideoCardMinWidth
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.youtube.MusicTrack

/** The least a large card needs. Two fit side by side on a phone that is held sideways. */
private val LargeCardMinWidth = 220.dp

/**
 * The Tools tab: what the app can do besides playing. Music recognition and file transfer have large
 * cards, side by side where there is room. Under them is what makes something of a file, as a list on a
 * phone and in small cards on a wider window. A tool opens over the tab, so going back from it returns
 * to the cards.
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

    val large = buildList<@Composable (Modifier) -> Unit> {
        if (canRecognize) add { modifier ->
            ToolCard(
                icon = Icons.Outlined.GraphicEq,
                shape = MaterialShapes.Cookie9Sided,
                title = stringResource(R.string.recognition_button),
                summary = stringResource(R.string.recognition_summary),
                onClick = { recognizing = true },
                modifier = modifier,
            )
        }
        add { modifier ->
            ToolCard(
                icon = Icons.Outlined.SwapHoriz,
                shape = MaterialShapes.Cookie4Sided,
                title = stringResource(R.string.transfer_title),
                summary = stringResource(R.string.transfer_summary),
                onClick = onOpenTransfers,
                modifier = modifier,
            )
        }
    }
    val scrollState = rememberScrollState()
    ScrollToTopOnReselect(scrollState)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val width = maxWidth - EdgePadding * 2
        val tools = MediaTool.entries
        // As many as leave none of them alone in a row, so their edges are those of the large ones.
        val columns = when (columnsIn(width, VideoCardMinWidth)) {
            1 -> 1
            2, 3 -> 2
            else -> tools.size
        }
        Column(
            verticalArrangement = Arrangement.spacedBy(ItemGap),
            modifier = Modifier.fillMaxSize().verticalScroll(scrollState).padding(contentPadding).padding(EdgePadding),
        ) {
            Cards(large.size, columnsIn(width, LargeCardMinWidth).coerceAtMost(large.size)) { index, modifier -> large[index](modifier) }
            if (columns == 1) {
                Column(verticalArrangement = Arrangement.spacedBy(SegmentGap)) {
                    tools.forEachIndexed { index, tool -> ToolRow(tool, segmentedShape(index, tools.size), onOpenMediaTool) }
                }
            } else {
                Cards(tools.size, columns) { index, modifier -> ToolRow(tools[index], segmentedShape(0, 1), onOpenMediaTool, modifier) }
            }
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

/** How many cards of at least [min] fit side by side in [width]. */
private fun columnsIn(width: Dp, min: Dp): Int = ((width + ItemGap) / (min + ItemGap)).toInt().coerceAtLeast(1)

/** [count] cards in [columns], each as high as the highest beside it, which a lazy grid can't do. */
@Composable
private fun Cards(count: Int, columns: Int, card: @Composable (index: Int, modifier: Modifier) -> Unit) {
    for (row in (0 until count).chunked(columns)) {
        Row(horizontalArrangement = Arrangement.spacedBy(ItemGap), modifier = Modifier.height(IntrinsicSize.Min)) {
            for (index in row) card(index, Modifier.weight(1f).fillMaxHeight())
        }
    }
}

@Composable
private fun ToolRow(tool: MediaTool, shape: Shape, onOpen: (MediaTool) -> Unit, modifier: Modifier = Modifier) {
    ToolRow(
        icon = tool.icon,
        shape = tool.shape,
        title = stringResource(tool.title),
        summary = stringResource(tool.summary),
        rowShape = shape,
        onClick = { onOpen(tool) },
        modifier = modifier,
    )
}
