package dev.odest.some.ui.components

import android.content.res.Configuration
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animate
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** Width of the panel while the screen is sideways. */
private val SidePanelWidth = 360.dp

/** Rounding of the side panel's inner corners, as a sheet's. */
private val SidePanelCornerRadius = 28.dp

/** How dark the screen gets behind the side panel. */
private const val SidePanelScrimAlpha = 0.32f

/** How far the side panel must be dragged toward its edge, as a share of its width, to close. */
private const val SidePanelDismissFraction = 0.3f

/** How fast a fling toward the side panel's edge must be to close it, however far it went. */
private val SidePanelDismissVelocity = 400.dp

/** Padding around the title; the side panel's close button sits closer to the edge. */
private val TitleStartPadding = 24.dp
private val TitleEndPadding = 24.dp
private val CloseButtonEndPadding = 16.dp
private val TitleTopPadding = 8.dp
private val TitleBottomPadding = 8.dp

/** Gap between the side panel's top and its title. */
private val SidePanelTopPadding = 16.dp

/**
 * A panel with a [title] over [content], such as a list of choices. While the screen is upright,
 * it is a bottom sheet; while it is sideways, where a bottom sheet would cover most of the
 * screen, it slides in along the end side over a scrim, full height. The side panel closes with
 * its close button, a tap on the scrim, a drag toward its edge, or going back.
 *
 * It draws over the box it is placed in, which should fill the screen.
 *
 * @param content Given a function that closes the panel with its animation, then calls
 *   [onDismiss]; call it once a choice is made.
 */
@Composable
fun BoxScope.AdaptiveSheet(
    visible: Boolean,
    title: String,
    onDismiss: () -> Unit,
    content: @Composable (close: () -> Unit) -> Unit,
) {
    val isSideways = LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE
    if (visible && !isSideways) BottomPanel(title, onDismiss, content)
    SidePanel(visible && isSideways, title, onDismiss, content)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BottomPanel(
    title: String,
    onDismiss: () -> Unit,
    content: @Composable (close: () -> Unit) -> Unit,
) {
    val sheetState = rememberBottomSheetState(initialValue = SheetValue.Hidden)
    val scope = rememberCoroutineScope()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(
                start = TitleStartPadding,
                end = TitleEndPadding,
                top = TitleTopPadding,
                bottom = TitleBottomPadding,
            ),
        )
        // Slides the sheet away before it leaves the composition.
        content { scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() } }
    }
}

@Composable
private fun BoxScope.SidePanel(
    visible: Boolean,
    title: String,
    onDismiss: () -> Unit,
    content: @Composable (close: () -> Unit) -> Unit,
) {
    BackHandler(enabled = visible, onBack = onDismiss)
    AnimatedVisibility(visible = visible, modifier = Modifier.matchParentSize(), enter = fadeIn(), exit = fadeOut()) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = SidePanelScrimAlpha))
                .pointerInput(onDismiss) { detectTapGestures { onDismiss() } },
        )
    }
    // Slides in from the end side, whichever way the layout runs.
    val fromEnd = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1 else 1
    AnimatedVisibility(
        visible = visible,
        modifier = Modifier
            .align(Alignment.CenterEnd)
            .fillMaxHeight(),
        enter = slideInHorizontally { it * fromEnd },
        exit = slideOutHorizontally { it * fromEnd },
    ) {
        // How far the panel is dragged toward its edge.
        var dragOffset by remember { mutableFloatStateOf(0f) }
        LaunchedEffect(visible) { if (visible) dragOffset = 0f }
        val density = LocalDensity.current
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            shape = RoundedCornerShape(topStart = SidePanelCornerRadius, bottomStart = SidePanelCornerRadius),
            modifier = Modifier
                .width(SidePanelWidth)
                .fillMaxHeight()
                .offset { IntOffset((dragOffset * fromEnd).roundToInt(), 0) }
                .draggable(
                    orientation = Orientation.Horizontal,
                    state = rememberDraggableState { delta ->
                        dragOffset = (dragOffset + delta * fromEnd).coerceAtLeast(0f)
                    },
                    onDragStopped = { velocity ->
                        val widthPx = with(density) { SidePanelWidth.toPx() }
                        val flungAway = velocity * fromEnd > with(density) { SidePanelDismissVelocity.toPx() }
                        if (flungAway || dragOffset > widthPx * SidePanelDismissFraction) {
                            onDismiss()
                        } else {
                            animate(dragOffset, 0f) { value, _ -> dragOffset = value }
                        }
                    },
                ),
        ) {
            Column(
                Modifier
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End + WindowInsetsSides.Vertical))
                    .padding(top = SidePanelTopPadding),
            ) {
                Row(
                    modifier = Modifier.padding(
                        start = TitleStartPadding,
                        end = CloseButtonEndPadding,
                        top = TitleTopPadding,
                        bottom = TitleBottomPadding,
                    ),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleLarge,
                        modifier = Modifier.weight(1f),
                    )
                    IconButton(onClick = onDismiss, shapes = IconButtonDefaults.shapes()) {
                        Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.close))
                    }
                }
                content(onDismiss)
            }
        }
    }
}
