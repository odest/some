package dev.odest.some.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.FastRewind
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import dev.odest.some.R
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.time.Duration.Companion.milliseconds

/** The speed a video plays at while it is held down. */
private const val HOLD_SPEED = 2f

/** How long after a seeking tap another tap still seeks at once, without a double tap. */
private val SeekTapWindow = 800.milliseconds

private val IndicatorHorizontalPadding = 16.dp
private val IndicatorVerticalPadding = 8.dp
private val IndicatorIconSize = 20.dp
private val IndicatorIconSpacing = 8.dp

/** Plays a video at [HOLD_SPEED] while it is held down, then at the speed it had before. */
@Stable
class HoldToSpeedUpState(private val player: Player) {

    /** Whether the video is held down and plays faster. */
    var isActive by mutableStateOf(false)
        private set

    private var speedBefore = 1f

    /** Speeds the video up if it is playing. Returns whether it did. */
    fun start(): Boolean {
        if (isActive || !player.isPlaying) return false
        speedBefore = player.playbackParameters.speed
        player.setPlaybackSpeed(HOLD_SPEED)
        isActive = true
        return true
    }

    fun stop() {
        if (!isActive) return
        isActive = false
        player.setPlaybackSpeed(speedBefore)
    }
}

@Composable
fun rememberHoldToSpeedUpState(player: Player): HoldToSpeedUpState = remember(player) { HoldToSpeedUpState(player) }

/**
 * Seeks by the player's seek increment on a double tap, the way YouTube does: once a double tap
 * has seeked, each further tap within [SeekTapWindow] seeks again at once, and the seconds add up
 * while the taps stay on the same side.
 */
@Stable
class DoubleTapSeekState(private val player: Player, private val scope: CoroutineScope) {

    /** The side seeked to last: true for forward, false for back, null once the taps stop. */
    var forward by mutableStateOf<Boolean?>(null)
        private set

    /** The seconds seeked by the taps so far, on the [forward] side. */
    var seconds by mutableIntStateOf(0)
        private set

    /** Whether a tap now seeks without waiting for a second tap. */
    val isActive: Boolean get() = forward != null

    private var endJob: Job? = null

    fun seek(forward: Boolean) {
        val command = if (forward) Player.COMMAND_SEEK_FORWARD else Player.COMMAND_SEEK_BACK
        if (!player.isCommandAvailable(command)) return
        if (forward) player.seekForward() else player.seekBack()
        val step = ((if (forward) player.seekForwardIncrement else player.seekBackIncrement) / 1_000).toInt()
        seconds = if (this.forward == forward) seconds + step else step
        this.forward = forward
        endJob?.cancel()
        endJob = scope.launch {
            delay(SeekTapWindow)
            this@DoubleTapSeekState.forward = null
            seconds = 0
        }
    }
}

@Composable
fun rememberDoubleTapSeekState(player: Player): DoubleTapSeekState {
    val scope = rememberCoroutineScope()
    return remember(player, scope) { DoubleTapSeekState(player, scope) }
}

/** Shows that the video plays at [HOLD_SPEED] while held down. */
@Composable
fun SpeedUpIndicator(modifier: Modifier = Modifier) {
    IndicatorPill(modifier) {
        Text(
            text = stringResource(R.string.player_speed_value, "2"),
            style = MaterialTheme.typography.labelLarge,
        )
        Icon(Icons.Filled.FastForward, contentDescription = null, modifier = Modifier.size(IndicatorIconSize))
    }
}

/** Shows how far the double taps seeked, such as "⏪ 20 s". */
@Composable
fun SeekIndicator(forward: Boolean, seconds: Int, modifier: Modifier = Modifier) {
    IndicatorPill(modifier) {
        if (!forward) {
            Icon(Icons.Filled.FastRewind, contentDescription = null, modifier = Modifier.size(IndicatorIconSize))
        }
        Text(
            text = stringResource(R.string.player_seek_seconds, seconds),
            style = MaterialTheme.typography.labelLarge,
        )
        if (forward) {
            Icon(Icons.Filled.FastForward, contentDescription = null, modifier = Modifier.size(IndicatorIconSize))
        }
    }
}

@Composable
private fun IndicatorPill(modifier: Modifier, content: @Composable () -> Unit) {
    Surface(
        shape = CircleShape,
        color = Color.Black.copy(alpha = 0.6f),
        contentColor = Color.White,
        modifier = modifier,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = IndicatorHorizontalPadding, vertical = IndicatorVerticalPadding),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(IndicatorIconSpacing),
        ) {
            content()
        }
    }
}
