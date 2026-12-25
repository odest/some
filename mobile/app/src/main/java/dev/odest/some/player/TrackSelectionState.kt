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

/**
 * One selectable choice: the tracks at [indices] inside [group], between which the player picks.
 * [format] describes the first of them.
 */
class TrackOption(val group: Tracks.Group, val indices: List<Int>) {
    val format: Format get() = group.getTrackFormat(indices.first())
    val isSelected: Boolean get() = indices.any(group::isTrackSelected)
}

/**
 * One selectable video quality, backed by the highest-bitrate track with that resolution and
 * frame rate. Tracks that differ only in codec collapse into one quality, and so do tracks at
 * [STANDARD_FRAME_RATE] or below, which are named by their resolution alone.
 *
 * @property resolution The number in "720p", from [namedResolution].
 * @property frameRate Rounded frames per second when above [STANDARD_FRAME_RATE], as in "720p60";
 * otherwise 0.
 */
class VideoQuality(val resolution: Int, val frameRate: Int, internal val option: TrackOption)

/** The highest frame rate a quality isn't named by, as YouTube names "720p" and "720p60". */
const val STANDARD_FRAME_RATE = 30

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
 * @property pickedQuality The picked quality, which the video changes to once it has loaded, or
 * null on Auto, where the player picks it itself.
 * @property audioTracks Playable audio tracks.
 * @property textTracks Playable subtitle tracks.
 * @property isEnabled Whether the player accepts track selection changes.
 */
@OptIn(UnstableApi::class)
class TrackSelectionState(private val player: Player) {

    var videoQualities by mutableStateOf(emptyList<VideoQuality>())
        private set

    var pickedQuality by mutableStateOf<VideoQuality?>(null)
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
            .setOverrideForType(TrackSelectionOverride(option.group.mediaTrackGroup, option.indices))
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
        // Not from the tracks: more than the picked one may be selected there.
        val picked = player.trackSelectionParameters.overrides.values.firstOrNull { it.type == C.TRACK_TYPE_VIDEO }
        pickedQuality = videoQualities.firstOrNull { it.option.isIn(picked) }
        audioTracks = tracks.groupOptionsOfType(C.TRACK_TYPE_AUDIO)
        textTracks = tracks.groupOptionsOfType(C.TRACK_TYPE_TEXT)
        isEnabled = player.isCommandAvailable(Player.COMMAND_SET_TRACK_SELECTION_PARAMETERS)
    }
}

private fun TrackOption.isIn(override: TrackSelectionOverride?) =
    override != null && override.mediaTrackGroup == group.mediaTrackGroup && override.trackIndices.containsAll(indices)

/** Plays [quality] only, in place of the other video tracks. */
internal fun Player.selectQuality(quality: VideoQuality) {
    val option = quality.option
    trackSelectionParameters = trackSelectionParameters.buildUpon()
        .setOverrideForType(TrackSelectionOverride(option.group.mediaTrackGroup, option.indices))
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
            val frameRate = if (format.frameRate > 0) Math.round(format.frameRate) else 0
            namedResolution(format.width, format.height) to (frameRate.takeIf { it > STANDARD_FRAME_RATE } ?: 0)
        }
        .map { (key, options) -> VideoQuality(key.first, key.second, options.maxBy { it.format.bitrate }) }
        .sortedWith(compareByDescending<VideoQuality> { it.resolution }.thenByDescending { it.frameRate })

/**
 * What a quality of this size is called by: the shorter side of the 16:9 picture it fits in,
 * whether that lies or stands. So a wide 1920x960 is 1080, as on YouTube, and a vertical 1080x1920
 * is too.
 */
fun namedResolution(width: Int, height: Int): Int =
    maxOf(minOf(width, height), (maxOf(width, height) * 9 + 7) / 16)

/**
 * The resolution among [resolutions], best first, to start a video in when it should be at most
 * [max]: the best one up to [max], or the lowest if every one is higher.
 */
fun preferredResolution(resolutions: List<Int>, max: Int): Int? =
    resolutions.firstOrNull { it <= max } ?: resolutions.lastOrNull()

/** One option per playable track of [type]. */
private fun Tracks.optionsOfType(type: @C.TrackType Int): List<TrackOption> =
    groups
        .filter { it.type == type }
        .flatMap { group -> group.supportedIndices().map { TrackOption(group, listOf(it)) } }

/**
 * One option per group of [type]. A group holds the same audio or subtitles in different
 * encodings: YouTube's HLS manifests list every audio track twice, once in HE-AAC and once in
 * AAC-LC, and the player puts both into one group by name. The player picks the encoding that
 * goes with the video quality.
 */
private fun Tracks.groupOptionsOfType(type: @C.TrackType Int): List<TrackOption> =
    groups
        .filter { it.type == type }
        .mapNotNull { group -> group.supportedIndices().takeIf { it.isNotEmpty() }?.let { TrackOption(group, it) } }

private fun Tracks.Group.supportedIndices(): List<Int> = (0 until length).filter(::isTrackSupported)
