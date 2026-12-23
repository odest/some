package dev.odest.some.ui.music

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.gestures.AnchoredDraggableState
import androidx.compose.foundation.gestures.DraggableAnchors
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.anchoredDraggable
import androidx.compose.foundation.gestures.animateTo
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.IntOffset
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

enum class PlayerSheetValue { Collapsed, Expanded }

/**
 * Where the full music player sits: off screen below when collapsed, covering the screen when
 * expanded, or in between while dragged from the mini player or back down.
 */
@Stable
class PlayerSheetState internal constructor(
    internal val draggable: AnchoredDraggableState<PlayerSheetValue>,
    private val scope: CoroutineScope,
    private val animate: suspend (PlayerSheetValue) -> Unit,
) {
    /** The distance the sheet travels, in pixels: the height of the screen. */
    internal var height = 0f

    /** 0 when collapsed, 1 when expanded. */
    val fraction: Float
        get() {
            val offset = draggable.offset
            return if (offset.isNaN() || height <= 0f) 0f else (1f - offset / height).coerceIn(0f, 1f)
        }

    val isExpanded: Boolean get() = draggable.targetValue == PlayerSheetValue.Expanded

    /**
     * Whether the full player is open: from the moment it is all the way up until it is all the
     * way down again. A drag or an animation in between, either way, leaves it as it was. What
     * follows it, such as the screen turning with the device, changes the screen's size and so
     * the sheet's anchors, which would break a drag or animation still underway; and turning the
     * screen doesn't move a sheet that is all the way up or down off its end.
     */
    var isOpen: Boolean by mutableStateOf(false)
        private set

    /** Keeps [isOpen] up to date while composed. */
    internal suspend fun trackOpen() {
        snapshotFlow { fraction }.collect { fraction ->
            if (fraction >= 1f) isOpen = true else if (fraction <= 0f) isOpen = false
        }
    }

    fun expand() {
        scope.launch { animate(PlayerSheetValue.Expanded) }
    }

    fun collapse() {
        scope.launch { animate(PlayerSheetValue.Collapsed) }
    }
}

@Composable
fun rememberPlayerSheetState(): PlayerSheetState {
    val draggable = rememberSaveable(saver = AnchoredDraggableState.Saver()) {
        AnchoredDraggableState(PlayerSheetValue.Collapsed)
    }
    val scope = rememberCoroutineScope()
    val spec = MaterialTheme.motionScheme.defaultSpatialSpec<Float>()
    val state = remember(draggable, scope, spec) {
        PlayerSheetState(draggable, scope) { target -> draggable.animateTo(target, spec) }
    }
    LaunchedEffect(state) { state.trackOpen() }
    return state
}

/** Lets a drag on this element move the player sheet. */
fun Modifier.playerSheetDrag(state: PlayerSheetState): Modifier =
    anchoredDraggable(state.draggable, Orientation.Vertical)

/**
 * Lays [content] out full screen with the expanded player above it. The player is only composed
 * while it is at least partly on screen.
 */
@Composable
fun PlayerSheetLayout(
    state: PlayerSheetState,
    enabled: Boolean,
    player: @Composable (Modifier) -> Unit,
    content: @Composable () -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val height = constraints.maxHeight.toFloat()
        LaunchedEffect(height) {
            state.height = height
            state.draggable.updateAnchors(
                DraggableAnchors {
                    PlayerSheetValue.Collapsed at height
                    PlayerSheetValue.Expanded at 0f
                },
            )
        }
        // Nothing left to show, e.g. after the queue is cleared.
        LaunchedEffect(enabled) {
            if (!enabled) state.collapse()
        }
        content()

        // Registered as the sheet opens, after the pages under it, so back closes the sheet first.
        if (enabled && state.isExpanded) {
            BackHandler { state.collapse() }
        }

        val visible by remember(state) { derivedStateOf { state.fraction > 0f } }
        if (enabled && visible) {
            Box(
                Modifier
                    .fillMaxSize()
                    .offset { IntOffset(0, state.draggable.offset.takeUnless(Float::isNaN)?.roundToInt() ?: 0) }
                    .playerSheetDrag(state),
            ) {
                player(Modifier.graphicsLayer { alpha = (state.fraction * 3f).coerceAtMost(1f) })
            }
        }
    }
}
