package dev.odest.some.player

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.TrackGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.RendererCapabilities
import androidx.media3.exoplayer.source.MediaSource.MediaPeriodId
import androidx.media3.exoplayer.source.chunk.Chunk
import androidx.media3.exoplayer.source.chunk.MediaChunk
import androidx.media3.exoplayer.source.chunk.MediaChunkIterator
import androidx.media3.exoplayer.trackselection.AdaptiveTrackSelection
import androidx.media3.exoplayer.trackselection.BaseTrackSelection
import androidx.media3.exoplayer.trackselection.DefaultTrackSelector
import androidx.media3.exoplayer.trackselection.ExoTrackSelection
import androidx.media3.exoplayer.trackselection.MappingTrackSelector.MappedTrackInfo
import androidx.media3.exoplayer.trackselection.TrackSelector
import androidx.media3.exoplayer.upstream.BandwidthMeter
import java.util.Collections
import java.util.WeakHashMap

/**
 * Makes the track selectors of a player that changes the video quality without a stop: the quality
 * before plays on until the new one has loaded.
 *
 * ExoPlayer drops all it has loaded once other tracks are selected, and waits for the new ones. So
 * here all the qualities of a video are selected all the time, which never changes, and what would
 * have been selected otherwise, the picked quality or those Auto adapts between, only tells which
 * of them to load from now on. Qualities are picked with the player's track selection parameters
 * as usual.
 *
 * While the video waits to load there is nothing to play on, so the quality changes at once. That
 * also helps out a video that is stuck in one too high for the connection. It does, too, once a
 * video that repeats has its next round loading: the player doesn't load on the one before.
 *
 * Add it to the player as a listener, too, to let it know when the video waits. One is for one
 * player and what preloads for it.
 */
@UnstableApi
class SeamlessQuality : TrackSelector.Factory, Player.Listener {

    /** Whether the video has something loaded to play on with. */
    @Volatile
    private var isReady = false

    /** What to load of each video, for as long as a selection uses it. */
    private val choices = Collections.newSetFromMap(WeakHashMap<Choice, Boolean>())

    override fun createTrackSelector(context: Context): TrackSelector = Selector(context, SelectionFactory())

    override fun onPlaybackStateChanged(playbackState: Int) {
        isReady = playbackState == Player.STATE_READY
    }

    /** Tells [factory] what the device can play before it is asked for selections. */
    private class Selector(
        context: Context,
        private val factory: SelectionFactory,
    ) : DefaultTrackSelector(context, factory) {
        override fun selectAllTracks(
            definitions: Array<ExoTrackSelection.Definition?>,
            mappedTrackInfo: MappedTrackInfo,
            rendererFormatSupports: Array<Array<IntArray>>,
            rendererMixedMimeTypeAdaptationSupports: IntArray,
            params: Parameters,
        ) {
            factory.tracks = mappedTrackInfo
            super.selectAllTracks(
                definitions,
                mappedTrackInfo,
                rendererFormatSupports,
                rendererMixedMimeTypeAdaptationSupports,
                params,
            )
        }
    }

    private inner class SelectionFactory : ExoTrackSelection.Factory {
        private val adaptive = AdaptiveTrackSelection.Factory()

        var tracks: MappedTrackInfo? = null

        override fun createTrackSelections(
            definitions: Array<ExoTrackSelection.Definition?>,
            bandwidthMeter: BandwidthMeter,
            mediaPeriodId: MediaPeriodId,
            timeline: Timeline,
        ): Array<ExoTrackSelection?> {
            val selections = adaptive.createTrackSelections(definitions, bandwidthMeter, mediaPeriodId, timeline)
            return Array(selections.size) { renderer ->
                val selection = selections[renderer]
                if (selection == null || selection.trackGroup.type != C.TRACK_TYPE_VIDEO) return@Array selection
                val selected = (0 until selection.length()).map(selection::getIndexInTrackGroup)
                val all = (playableTracks(renderer, selection.trackGroup) + selected).distinct().sorted()
                if (all.size == 1) {
                    selection
                } else {
                    SeamlessSelection(choose(selection, all, mediaPeriodId), mediaPeriodId, bandwidthMeter)
                }
            }
        }

        /**
         * The tracks the device's own decoder can play. The decoder is set up for the largest one,
         * so those that only a slower one is there for are left out.
         */
        private fun playableTracks(renderer: Int, group: TrackGroup): List<Int> {
            val tracks = tracks ?: return emptyList()
            val groupIndex = tracks.getTrackGroups(renderer).indexOf(group)
            if (groupIndex == C.INDEX_UNSET) return emptyList()
            return (0 until group.length).filter {
                val support = tracks.getCapabilities(renderer, groupIndex, it)
                RendererCapabilities.getFormatSupport(support) == C.FORMAT_HANDLED &&
                    RendererCapabilities.getDecoderSupport(support) == RendererCapabilities.DECODER_SUPPORT_PRIMARY
            }
        }
    }

    /**
     * Loads the video of [selection], which is to play as [period], as it says from now on.
     *
     * @param tracks All the tracks to choose from. The player starts over when they change, and asks
     * the selection before for its tracks once more, so that one keeps its own choice.
     */
    private fun choose(selection: ExoTrackSelection, tracks: List<Int>, period: MediaPeriodId): Choice {
        val choice = choices.firstOrNull { it.selection.trackGroup == selection.trackGroup && it.tracks == tracks }
            ?: return Choice(tracks, selection).also(choices::add)
        // One that stays the same keeps what it knows, such as which tracks failed.
        if (choice.selection != selection) {
            choice.selection = selection
            if (!isReady || choice.loadingPeriod != period) choice.restarts++
        }
        return choice
    }
}

/**
 * What to load of a video.
 *
 * @property tracks All the tracks to choose from.
 * @property selection The tracks to load, and which of them is next.
 * @property restarts How often the video was to drop what it has loaded for [selection].
 * @property loadingPeriod Which round of the video the player loads, if any.
 */
@UnstableApi
private class Choice(val tracks: List<Int>, var selection: ExoTrackSelection) {
    var restarts = 0
    var loadingPeriod: MediaPeriodId? = null
}

/**
 * All the tracks of [choice], of which those it has chosen are loaded.
 *
 * The player compares selections to find out whether to start over, so this one is the same as any
 * other of the same tracks until its choice asks for a restart.
 */
@UnstableApi
private class SeamlessSelection(
    private val choice: Choice,
    private val period: MediaPeriodId,
    private val bandwidthMeter: BandwidthMeter,
) : BaseTrackSelection(choice.selection.trackGroup, *choice.tracks.toIntArray()) {

    private val restarts = choice.restarts
    private var playbackSpeed = 1f

    private val chosen get() = choice.selection

    override fun getSelectedIndex() = indexOf(chosen.selectedIndexInTrackGroup)

    override fun getSelectionReason() = chosen.selectionReason

    override fun getSelectionData() = chosen.selectionData

    override fun updateSelectedTrack(
        playbackPositionUs: Long,
        bufferedDurationUs: Long,
        availableDurationUs: Long,
        queue: List<MediaChunk>,
        mediaChunkIterators: Array<MediaChunkIterator>,
    ) = chosen.updateSelectedTrack(
        playbackPositionUs,
        bufferedDurationUs,
        availableDurationUs,
        queue,
        Array(chosen.length()) { mediaChunkIterators[indexOf(chosen.getIndexInTrackGroup(it))] },
    )

    /** Drops what is loaded of another quality, but for what plays until the chosen one is there. */
    override fun evaluateQueueSize(playbackPositionUs: Long, queue: List<MediaChunk>): Int {
        val last = queue.lastOrNull()
        if (last == null || last.isChosen()) return chosen.evaluateQueueSize(playbackPositionUs, queue)
        val firstReplaceable = queue.indexOfFirst { !it.isChosen() && it.isReplaceable(playbackPositionUs) }
        return when {
            firstReplaceable != -1 -> firstReplaceable
            // What came of a canceled one.
            !last.isLoadCompleted -> queue.size - 1
            else -> queue.size
        }
    }

    override fun shouldCancelChunkLoad(playbackPositionUs: Long, loadingChunk: Chunk, queue: List<MediaChunk>) =
        loadingChunk is MediaChunk && !loadingChunk.isChosen() && loadingChunk.isReplaceable(playbackPositionUs)

    /**
     * Whether it is in a chosen quality. The formats of the source aren't those of the group: an HLS
     * source leaves out their IDs and keeps the sound's codec in them.
     */
    private fun MediaChunk.isChosen() = (0 until chosen.length()).map(chosen::getFormat).any {
        it.bitrate == trackFormat.bitrate && it.width == trackFormat.width && it.height == trackFormat.height
    }

    /** Whether the chosen quality can be loaded in its place before it is to play. */
    private fun MediaChunk.isReplaceable(playbackPositionUs: Long): Boolean {
        val bits = chosen.selectedFormat.bitrate.coerceAtLeast(0) * ((endTimeUs - startTimeUs) / C.MICROS_PER_SECOND.toFloat())
        val loadTimeUs = bits / bandwidthMeter.bitrateEstimate.coerceAtLeast(1) * C.MICROS_PER_SECOND
        return (startTimeUs - playbackPositionUs) / playbackSpeed >= loadTimeUs + SWITCH_MARGIN_US
    }

    override fun excludeTrack(index: Int, exclusionDurationMs: Long): Boolean {
        val chosenIndex = chosen.indexOf(getIndexInTrackGroup(index))
        return chosenIndex != C.INDEX_UNSET && chosen.excludeTrack(chosenIndex, exclusionDurationMs)
    }

    override fun isTrackExcluded(index: Int, nowMs: Long): Boolean {
        val chosenIndex = chosen.indexOf(getIndexInTrackGroup(index))
        return chosenIndex != C.INDEX_UNSET && chosen.isTrackExcluded(chosenIndex, nowMs)
    }

    override fun clearTrackExclusions() = chosen.clearTrackExclusions()

    /** The player enables only the selections of what it loads. */
    override fun enable() {
        choice.loadingPeriod = period
        chosen.enable()
    }

    override fun disable() {
        if (choice.loadingPeriod == period) choice.loadingPeriod = null
        chosen.disable()
    }

    override fun onPlaybackSpeed(playbackSpeed: Float) {
        this.playbackSpeed = playbackSpeed
        chosen.onPlaybackSpeed(playbackSpeed)
    }

    override fun onPlayWhenReadyChanged(playWhenReady: Boolean) {
        super.onPlayWhenReadyChanged(playWhenReady)
        chosen.onPlayWhenReadyChanged(playWhenReady)
    }

    override fun onDiscontinuity() = chosen.onDiscontinuity()

    override fun onRebuffer() = chosen.onRebuffer()

    override fun getLatestBitrateEstimate() = chosen.latestBitrateEstimate

    override fun equals(other: Any?) = super.equals(other) && restarts == (other as SeamlessSelection).restarts

    override fun hashCode() = super.hashCode()

    private companion object {
        /** What a switch may take on top of the loading itself, such as asking for the quality's list. */
        const val SWITCH_MARGIN_US = 3_000_000L
    }
}
