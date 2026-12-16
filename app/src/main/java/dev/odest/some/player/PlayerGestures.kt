package dev.odest.some.player

import android.content.Context
import android.media.AudioManager
import android.os.Build
import android.provider.Settings
import android.view.Window
import android.view.WindowManager
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.VolumeDown
import androidx.compose.material.icons.automirrored.filled.VolumeOff
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.filled.BrightnessHigh
import androidx.compose.material.icons.filled.BrightnessLow
import androidx.compose.material.icons.filled.BrightnessMedium
import androidx.compose.material.icons.filled.FastForward
import androidx.compose.material.icons.filled.FastRewind
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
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

/** Width of the bar showing the level of the brightness or volume being swiped. */
private val SwipeLevelBarWidth = 120.dp

/** The least window brightness a swipe sets, as some screens turn off entirely at none. */
private const val MIN_BRIGHTNESS = 0.01f

/** What a vertical swipe on a side of the video changes. */
enum class SwipeSetting { BRIGHTNESS, VOLUME }

/**
 * Changes the screen's brightness or the media volume while a side of the video is swiped up or
 * down. The brightness applies only to this window, and only until [resetBrightness]; the volume
 * is the device's media volume, the same as its volume keys change.
 */
@Stable
class SwipeAdjustState(private val window: Window?, private val audio: AudioManager?, private val context: Context) {

    /** The setting being swiped, or null while no swipe changes one. */
    var setting by mutableStateOf<SwipeSetting?>(null)
        private set

    /** The setting's level, from 0 to 1. */
    var level by mutableFloatStateOf(0f)
        private set

    private var brightnessSet = false

    /** Starts changing [setting] from its current level. Returns false if it can't be changed. */
    fun start(setting: SwipeSetting): Boolean {
        level = when (setting) {
            SwipeSetting.BRIGHTNESS -> brightness()
            SwipeSetting.VOLUME -> volume()
        } ?: return false
        this.setting = setting
        return true
    }

    /** Raises the level by [amount] of its whole range, or lowers it if negative. */
    fun adjust(amount: Float) {
        val setting = setting ?: return
        level = (level + amount).coerceIn(0f, 1f)
        when (setting) {
            SwipeSetting.BRIGHTNESS -> window?.let {
                it.attributes = it.attributes.apply { screenBrightness = level.coerceAtLeast(MIN_BRIGHTNESS) }
                brightnessSet = true
            }
            SwipeSetting.VOLUME -> audio?.let {
                val min = minVolume(it)
                val max = it.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
                // No flags: the indicator over the video stands in for the system's volume panel.
                it.setStreamVolume(AudioManager.STREAM_MUSIC, min + Math.round(level * (max - min)), 0)
            }
        }
    }

    fun stop() {
        setting = null
    }

    /** Gives the screen back the device's own brightness. */
    fun resetBrightness() {
        if (!brightnessSet) return
        window?.let {
            it.attributes = it.attributes.apply {
                screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
            }
        }
        brightnessSet = false
    }

    private fun brightness(): Float? {
        val window = window ?: return null
        val own = window.attributes.screenBrightness
        if (own >= 0f) return own
        val system = Settings.System.getInt(context.contentResolver, Settings.System.SCREEN_BRIGHTNESS, 128)
        return (system / 255f).coerceIn(0f, 1f)
    }

    private fun volume(): Float? {
        val audio = audio?.takeUnless { it.isVolumeFixed } ?: return null
        val min = minVolume(audio)
        val max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        if (max <= min) return null
        return (audio.getStreamVolume(AudioManager.STREAM_MUSIC) - min).toFloat() / (max - min)
    }

    private fun minVolume(audio: AudioManager): Int =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) audio.getStreamMinVolume(AudioManager.STREAM_MUSIC) else 0
}

/** Remembers a [SwipeAdjustState] whose brightness lasts only while it is in the composition. */
@Composable
fun rememberSwipeAdjustState(): SwipeAdjustState {
    val window = LocalActivity.current?.window
    val context = LocalContext.current
    val state = remember(window, context) {
        SwipeAdjustState(window, context.getSystemService(AudioManager::class.java), context)
    }
    DisposableEffect(state) {
        onDispose { state.resetBrightness() }
    }
    return state
}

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

/** Shows whether a pinch made the video fill the screen or fit it again. */
@Composable
fun ZoomIndicator(fill: Boolean, modifier: Modifier = Modifier) {
    IndicatorPill(modifier) {
        Text(
            text = stringResource(if (fill) R.string.player_zoom_fill else R.string.player_zoom_original),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** Shows the level of the brightness or volume being swiped. */
@Composable
fun SwipeAdjustIndicator(setting: SwipeSetting, level: Float, modifier: Modifier = Modifier) {
    IndicatorPill(modifier) {
        Icon(setting.icon(level), contentDescription = null, modifier = Modifier.size(IndicatorIconSize))
        LinearProgressIndicator(progress = { level }, modifier = Modifier.width(SwipeLevelBarWidth))
    }
}

private fun SwipeSetting.icon(level: Float): ImageVector = when (this) {
    SwipeSetting.BRIGHTNESS -> when {
        level < 1f / 3 -> Icons.Filled.BrightnessLow
        level < 2f / 3 -> Icons.Filled.BrightnessMedium
        else -> Icons.Filled.BrightnessHigh
    }
    SwipeSetting.VOLUME -> when {
        level <= 0f -> Icons.AutoMirrored.Filled.VolumeOff
        level < 0.5f -> Icons.AutoMirrored.Filled.VolumeDown
        else -> Icons.AutoMirrored.Filled.VolumeUp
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
