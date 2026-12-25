package dev.odest.some.media

import android.content.Context
import androidx.annotation.OptIn
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.mp3.Mp3Extractor

/** How far before the end of a file its last picture is looked for, in seconds. */
private const val LAST_PICTURE = 0.04

/**
 * Plays the file that something is made of. It is a player of its own, so the queue and the video
 * that is open stay as they are; the system lets only one of them be heard.
 *
 * @param at Where to start, in seconds.
 */
@OptIn(UnstableApi::class)
@Stable
internal class MediaPreview(context: Context, media: OpenMedia, at: Double) {

    private val length = media.seconds
    private val exoPlayer = ExoPlayer.Builder(context)
        .setMediaSourceFactory(
            DefaultMediaSourceFactory(
                context,
                // Where an MP3 file plays has to be where it is cut, however its bit rate varies.
                DefaultExtractorsFactory()
                    .setMp3ExtractorFlags(Mp3Extractor.FLAG_ENABLE_INDEX_SEEKING)
                    .setConstantBitrateSeekingEnabled(true),
            ),
        )
        .setAudioAttributes(AudioAttributes.DEFAULT, /* handleAudioFocus = */ true)
        .setHandleAudioBecomingNoisy(true)
        .build()

    val player: Player get() = exoPlayer

    /** Where it is, in seconds. */
    var at by mutableDoubleStateOf(at)
        private set

    var playing by mutableStateOf(false)
        private set

    /** Whether this device can't play the file. It can be cut all the same. */
    var failed by mutableStateOf(false)
        private set

    /** Where it stops by itself. */
    private var stop: Double? = null

    /** Which of the sounds is heard, by its place in the file, or null for the one the player picks. */
    private var sound: Int? = null

    init {
        exoPlayer.addListener(object : Player.Listener {
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) = follow()
            override fun onPlaybackStateChanged(playbackState: Int) = follow()

            override fun onPlayerError(error: PlaybackException) {
                failed = true
                playing = false
            }

            override fun onTracksChanged(tracks: Tracks) = pickSound(tracks)

            override fun onSurfaceSizeChanged(width: Int, height: Int) {
                if (width > 0 && exoPlayer.playbackState == Player.STATE_IDLE && !failed) exoPlayer.prepare()
            }
        })
        exoPlayer.setMediaItem(MediaItem.fromUri(media.uri), (at * 1_000).toLong())
        // The first picture of a video is lost if there is nothing to show it on yet.
        if (!media.isVideo) exoPlayer.prepare()
    }

    private fun follow() {
        if (exoPlayer.playbackState == Player.STATE_ENDED) exoPlayer.pause()
        playing = exoPlayer.playWhenReady && exoPlayer.playbackState != Player.STATE_IDLE
    }

    /** Takes over where the player is. Call it in every frame while it is [playing]. */
    fun tick() {
        if (!playing) return
        at = exoPlayer.currentPosition / 1_000.0
        val end = stop ?: return
        if (at < end) return
        pause()
        seek(end)
    }

    /** Plays [span] from where it is, or from its start once it has ended. */
    fun play(span: Span) {
        if (at >= span.until - AT_END && at <= span.until + AT_END || at >= length - AT_END) seek(span.from)
        // What lies after the part can be heard too.
        stop = span.until.takeIf { at < it }
        exoPlayer.play()
    }

    fun pause() = exoPlayer.pause()

    fun seek(second: Double) {
        at = second.coerceIn(0.0, length)
        // There is no picture at the very end.
        exoPlayer.seekTo((at.coerceAtMost(length - LAST_PICTURE).coerceAtLeast(0.0) * 1_000).toLong())
    }

    /** Goes to [second], and stops at the end of [span] if that is still to come. */
    fun seek(second: Double, span: Span) {
        seek(second)
        stop = span.until.takeIf { at < it }
    }

    /** Whether many seeks follow each other, as while something is dragged. */
    fun scrub(on: Boolean) {
        exoPlayer.isScrubbingModeEnabled = on
    }

    /** Lets the sound at [index] of a video be heard. */
    fun pick(index: Int) {
        sound = index
        pickSound(exoPlayer.currentTracks)
    }

    private fun pickSound(tracks: Tracks) {
        val groups = tracks.groups.filter { it.type == C.TRACK_TYPE_AUDIO }
        val group = groups.getOrNull(sound ?: return) ?: return
        val override = TrackSelectionOverride(group.mediaTrackGroup, 0)
        val parameters = exoPlayer.trackSelectionParameters
        if (parameters.overrides[group.mediaTrackGroup] == override) return
        exoPlayer.trackSelectionParameters = parameters.buildUpon().setOverrideForType(override).build()
    }

    /** Leaves its sound out. */
    fun mute() {
        exoPlayer.trackSelectionParameters = exoPlayer.trackSelectionParameters.buildUpon()
            .setTrackTypeDisabled(C.TRACK_TYPE_AUDIO, true)
            .build()
    }

    fun release() = exoPlayer.release()
}
