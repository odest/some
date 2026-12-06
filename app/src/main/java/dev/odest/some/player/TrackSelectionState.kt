package dev.odest.some.player

import androidx.annotation.OptIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.listen
import androidx.media3.common.util.UnstableApi

/** One selectable track: the format at [index] inside [group]. */
class TrackOption(val group: Tracks.Group, val index: Int) {
    val format: Format get() = group.getTrackFormat(index)
    val isSelected: Boolean get() = group.isTrackSelected(index)
}

/**
 * One selectable video quality, backed by the highest-bitrate track with that resolution and
 * frame rate. Tracks that differ only in codec collapse into one quality.
 *
 * @property resolution The shorter side in pixels, as in "720p".
 * @property frameRate Rounded frames per second, or 0 if unknown.
 */
class VideoQuality(val resolution: Int, val frameRate: Int, internal val option: TrackOption)

/**
 * Remembers a [TrackSelectionState] for [player] and keeps it in sync with the player's tracks.
 */
@Composable
fun rememberTrackSelectionState(player: Player): TrackSelectionState {
    val state = remember(player) { TrackSelectionState(player) }
    LaunchedEffect(player) { state.observe() }
    return state
}

/**
 * Exposes the video qualities and the audio and text tracks of the current media and lets the
 * user choose between them.
 *
 * @property videoQualities Playable video qualities, best first.
 * @property isAutoQuality Whether the player picks the video quality itself.
 * @property audioTracks Playable audio tracks.
 * @property textTracks Playable subtitle tracks.
 * @property isEnabled Whether the player accepts track selection changes.
 */
@OptIn(UnstableApi::class)
class TrackSelectionState(private val player: Player) {

    var videoQualities by mutableStateOf(emptyList<VideoQuality>())
        private set

    var isAutoQuality by mutableStateOf(true)
        private set

    var audioTracks by mutableStateOf(emptyList<TrackOption>())
        private set

    var textTracks by mutableStateOf(emptyList<TrackOption>())
        private set

    var isEnabled by mutableStateOf(false)
        private set

    init {
        update()
    }

    /** Selects [option] in place of the other tracks of its type. */
    fun select(option: TrackOption) {
        val type = option.group.type
        player.trackSelectionParameters = player.trackSelectionParameters.buildUpon()
            .setOverrideForType(TrackSelectionOverride(option.group.mediaTrackGroup, option.index))
            .setTrackTypeDisabled(type, false)
            .build()
    }

    /** Plays [quality] only. */
    fun selectQuality(quality: VideoQuality) = select(quality.option)

    /** Lets the player pick the video quality, adapting to the connection. */
    fun selectAutoQuality() {
        player.trackSelectionParameters = player.trackSelectionParameters.buildUpon()
            .clearOverridesOfType(C.TRACK_TYPE_VIDEO)
            .build()
    }

    /** Turns subtitles off. */
    fun disableText() {
        player.trackSelectionParameters = player.trackSelectionParameters.buildUpon()
            .clearOverridesOfType(C.TRACK_TYPE_TEXT)
            .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, true)
            .build()
    }

    suspend fun observe(): Nothing = player.listen { events ->
        if (events.containsAny(
                Player.EVENT_TRACKS_CHANGED,
                Player.EVENT_TRACK_SELECTION_PARAMETERS_CHANGED,
                Player.EVENT_AVAILABLE_COMMANDS_CHANGED,
            )
        ) {
            update()
        }
    }

    private fun update() {
        val tracks =
            if (player.isCommandAvailable(Player.COMMAND_GET_TRACKS)) player.currentTracks else Tracks.EMPTY
        videoQualities = tracks.videoQualities()
        isAutoQuality = player.trackSelectionParameters.overrides.keys.none { it.type == C.TRACK_TYPE_VIDEO }
        audioTracks = tracks.optionsOfType(C.TRACK_TYPE_AUDIO)
        textTracks = tracks.optionsOfType(C.TRACK_TYPE_TEXT)
        isEnabled = player.isCommandAvailable(Player.COMMAND_SET_TRACK_SELECTION_PARAMETERS)
    }
}

/** Plays [quality] only, in place of the other video tracks. */
internal fun Player.selectQuality(quality: VideoQuality) {
    val option = quality.option
    trackSelectionParameters = trackSelectionParameters.buildUpon()
        .setOverrideForType(TrackSelectionOverride(option.group.mediaTrackGroup, option.index))
        .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, false)
        .build()
}

/** The playable video qualities, best first. */
@OptIn(UnstableApi::class)
internal fun Tracks.videoQualities(): List<VideoQuality> =
    optionsOfType(C.TRACK_TYPE_VIDEO)
        .filter { it.format.width > 0 && it.format.height > 0 }
        .groupBy { option ->
            val format = option.format
            minOf(format.width, format.height) to
                if (format.frameRate > 0) Math.round(format.frameRate) else 0
        }
        .map { (key, options) -> VideoQuality(key.first, key.second, options.maxBy { it.format.bitrate }) }
        .sortedWith(compareByDescending<VideoQuality> { it.resolution }.thenByDescending { it.frameRate })

/**
 * The resolution among [resolutions], best first, to start a video in when it should be at most
 * [max]: the best one up to [max], or the lowest if every one is higher.
 */
fun preferredResolution(resolutions: List<Int>, max: Int): Int? =
    resolutions.firstOrNull { it <= max } ?: resolutions.lastOrNull()

private fun Tracks.optionsOfType(type: @C.TrackType Int): List<TrackOption> =
    groups
        .filter { it.type == type }
        .flatMap { group ->
            (0 until group.length)
                .filter { group.isTrackSupported(it) }
                .map { TrackOption(group, it) }
        }
