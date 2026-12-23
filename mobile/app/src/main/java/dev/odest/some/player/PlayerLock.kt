package dev.odest.some.player

import android.content.pm.ActivityInfo
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** Width of the track the lock slides along to unlock the player. */
private val UnlockTrackWidth = 240.dp

/** Height of that track, a pill around the lock. */
private val UnlockTrackHeight = 56.dp

/** Gap between the lock and the track's edges, equal on every side. */
private val UnlockHandlePadding = 4.dp

/** The lock, a circle inside the track. */
private val UnlockHandleSize = UnlockTrackHeight - UnlockHandlePadding * 2

/**
 * The control of a locked player: a pill with a lock at its start that unlocks the player once
 * it is slid all the way to the end. Let go before that, it slides back. Taps on it do nothing,
 * so they don't reach the player under it.
 *
 * @param onTouchingChange Called with true while the lock is being slid, and false once let go.
 */
@Composable
internal fun SwipeToUnlock(
    onUnlock: () -> Unit,
    onTouchingChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val currentOnUnlock by rememberUpdatedState(onUnlock)
    val currentOnTouchingChange by rememberUpdatedState(onTouchingChange)
    val scope = rememberCoroutineScope()
    val offset = remember { Animatable(0f) }
    val maxOffsetPx = with(LocalDensity.current) { (UnlockTrackWidth - UnlockTrackHeight).toPx() }
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val returnSpec = MaterialTheme.motionScheme.defaultSpatialSpec<Float>()
    val unlockLabel = stringResource(R.string.player_unlock)

    Surface(
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        modifier = modifier
            .size(UnlockTrackWidth, UnlockTrackHeight)
            .semantics {
                onClick(label = unlockLabel) {
                    currentOnUnlock()
                    true
                }
            }
            .pointerInput(Unit) { detectTapGestures {} }
            .pointerInput(maxOffsetPx, rtl) {
                var unlocked = false
                detectHorizontalDragGestures(
                    onDragStart = {
                        unlocked = false
                        currentOnTouchingChange(true)
                    },
                    onDragEnd = {
                        currentOnTouchingChange(false)
                        if (!unlocked) scope.launch { offset.animateTo(0f, returnSpec) }
                    },
                    onDragCancel = {
                        currentOnTouchingChange(false)
                        scope.launch { offset.animateTo(0f, returnSpec) }
                    },
                ) { change, dragAmount ->
                    change.consume()
                    if (unlocked) return@detectHorizontalDragGestures
                    // Slides toward the end side, which is the left one in a right-to-left layout.
                    val target = (offset.value + if (rtl) -dragAmount else dragAmount).coerceIn(0f, maxOffsetPx)
                    scope.launch { offset.snapTo(target) }
                    if (target >= maxOffsetPx) {
                        unlocked = true
                        currentOnUnlock()
                    }
                }
            },
    ) {
        Box(contentAlignment = Alignment.CenterStart) {
            val progress = if (maxOffsetPx > 0f) offset.value / maxOffsetPx else 0f
            Text(
                text = stringResource(R.string.player_swipe_to_unlock),
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = UnlockTrackHeight, end = UnlockHandlePadding * 4)
                    // Fades as the lock slides over it.
                    .alpha(1f - progress),
            )
            Surface(
                shape = CircleShape,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier
                    .padding(UnlockHandlePadding)
                    .offset { IntOffset(offset.value.roundToInt(), 0) }
                    .size(UnlockHandleSize),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(Icons.Filled.Lock, contentDescription = null)
                }
            }
        }
    }
}

/**
 * Keeps the screen in the orientation it is in while in composition, so a locked player doesn't
 * turn. Afterwards the screen turns with the device again, as the full-screen player has it.
 */
@Composable
internal fun LockOrientation() {
    val activity = LocalActivity.current ?: return
    DisposableEffect(activity) {
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LOCKED
        onDispose {
            // If the player closed along with the lock, whoever turned the screen with the device
            // sets it back on its own.
            if (!activity.isChangingConfigurations &&
                activity.requestedOrientation == ActivityInfo.SCREEN_ORIENTATION_LOCKED
            ) {
                activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR
            }
        }
    }
}
