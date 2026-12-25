package dev.odest.some.player

import android.app.Application
import android.content.Context
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.preload.DefaultPreloadManager
import androidx.media3.exoplayer.source.preload.DefaultPreloadManager.PreloadStatus
import androidx.media3.exoplayer.source.preload.TargetPreloadStatusControl
import dev.odest.some.share.parseYouTubeLink
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import java.io.File
import kotlin.math.abs

/** The Shorts opened together, which the player pages through, starting at [startIndex]. */
data class ShortsSession(val shorts: List<YouTubeVideo>, val startIndex: Int)

/** The Short on screen and whether it is ready to play. */
data class CurrentShort(val index: Int, val status: OpenVideo.Status)

/**
 * Plays Shorts one at a time with a single player, which moves to whichever Short is on screen,
 * the way Media3 recommends for short-form video:
 *
 * - The streams of the Shorts near the one on screen are looked up as soon as it is, in parallel.
 * - A [DefaultPreloadManager] gets them ready ahead: the first seconds of the ones either side
 *   are loaded, so swiping to them, or back, starts them at once.
 * - What is downloaded goes through a disk cache, so a Short seen before plays from it.
 */
@androidx.annotation.OptIn(UnstableApi::class)
class ShortsViewModel(application: Application) : AndroidViewModel(application) {

    private val _session = MutableStateFlow<ShortsSession?>(null)

    /** The open Shorts, or null while none are. */
    val session: StateFlow<ShortsSession?> = _session.asStateFlow()

    private val _current = MutableStateFlow<CurrentShort?>(null)
    val current: StateFlow<CurrentShort?> = _current.asStateFlow()

    private val _playbackSpeed = MutableStateFlow(1f)

    /**
     * The speed picked in the player. It stays for the Shorts after, as on YouTube, until the
     * Shorts close; the quality, audio, and subtitles picked are the Short's own.
     */
    val playbackSpeed: StateFlow<Float> = _playbackSpeed.asStateFlow()

    fun setPlaybackSpeed(speed: Float) {
        _playbackSpeed.value = speed
        playback?.player?.playbackParameters = PlaybackParameters(speed)
    }

    private val preloadControl = PreloadControl()
    private var playback: Playback? = null

    /** The player and the preload manager feeding it, made together so they share their parts. */
    private class Playback(val player: ExoPlayer, val preloadManager: DefaultPreloadManager)

    private fun playback(): Playback = playback ?: run {
        val context = getApplication<Application>()
        val seamlessQuality = SeamlessQuality()
        val builder = DefaultPreloadManager.Builder(context, preloadControl)
            .setTrackSelectorFactory(seamlessQuality)
            .setDataSourceFactory(
                CacheDataSource.Factory()
                    .setCache(ShortsCache.get(context))
                    .setUpstreamDataSourceFactory(youTubeDataSourceFactory(context)),
            )
        val player = builder.buildExoPlayer(
            ExoPlayer.Builder(context)
                // Taking audio focus pauses music and videos playing elsewhere.
                .setAudioAttributes(AudioAttributes.DEFAULT, /* handleAudioFocus = */ true)
                .setHandleAudioBecomingNoisy(true),
        ).apply {
            repeatMode = Player.REPEAT_MODE_ONE
            addListener(seamlessQuality)
        }
        Playback(player, builder.build()).also { playback = it }
    }

    /** The player. Only read it while Shorts are open. */
    val player: Player get() = playback().player

    /** Each Short's media item, by index, once its stream is known. */
    private val items = HashMap<Int, Deferred<MediaItem>>()

    /** The items in the preload manager, by index. */
    private val preloading = HashMap<Int, MediaItem>()

    private var playJob: Job? = null

    /** Opens [shorts] at [index]; the player starts once the page settles on it. */
    fun open(shorts: List<YouTubeVideo>, index: Int) {
        if (_session.value != null) close()
        _session.value = ShortsSession(shorts, index)
    }

    /** Plays the Short at [index], the one now on screen, in place of the one before. */
    fun select(index: Int) {
        val shorts = _session.value?.shorts ?: return
        if (index !in shorts.indices) return
        playJob?.cancel()
        val (player, preloadManager) = playback().let { it.player to it.preloadManager }
        player.pause()
        // The tracks picked for the Short before were its own; this one starts with the player's
        // choice. The speed is kept.
        player.trackSelectionParameters = player.trackSelectionParameters.buildUpon()
            .clearOverrides()
            .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, false)
            .build()

        preloadControl.currentIndex = index
        preloadManager.setCurrentPlayingIndex(index)
        // The neighbours start loading while this Short's stream is looked up.
        updatePreloadWindow(shorts, index)

        _current.value = CurrentShort(index, OpenVideo.Status.LOADING)
        playJob = viewModelScope.launch {
            val item = try {
                item(shorts, index).await()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load ${shorts[index].url}", e)
                // Looked up again on retry.
                items -= index
                _current.value = CurrentShort(index, OpenVideo.Status.ERROR)
                return@launch
            }
            if (index !in preloading) {
                preloadManager.add(item, index)
                preloading[index] = item
            }
            val source = preloadManager.getMediaSource(item)
            if (source != null) player.setMediaSource(source) else player.setMediaItem(item)
            player.prepare()
            player.play()
            preloadManager.invalidate()
            _current.value = CurrentShort(index, OpenVideo.Status.READY)
        }
    }

    /**
     * Looks up the streams of the Shorts within [PRELOAD_DISTANCE] of [index] and hands them to
     * the preload manager as they come in; Shorts farther away leave it, freeing what they hold.
     */
    private fun updatePreloadWindow(shorts: List<YouTubeVideo>, index: Int) {
        val preloadManager = playback().preloadManager
        preloading.keys.filter { abs(it - index) > PRELOAD_DISTANCE }.forEach { far ->
            preloading.remove(far)?.let(preloadManager::remove)
        }
        for (near in (index - PRELOAD_DISTANCE)..(index + PRELOAD_DISTANCE)) {
            if (near == index || near !in shorts.indices) continue
            val item = item(shorts, near)
            viewModelScope.launch {
                val ready = try {
                    item.await()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    Log.d(TAG, "Couldn't look ahead at ${shorts[near].url}", e)
                    // Looked up again once the Short is on screen.
                    items -= near
                    return@launch
                }
                // The Shorts may have closed, or the window moved on, while the stream was looked up.
                if (playback?.preloadManager !== preloadManager) return@launch
                if (abs(near - preloadControl.currentIndex) > PRELOAD_DISTANCE || near in preloading) return@launch
                preloadManager.add(ready, near)
                preloading[near] = ready
                preloadManager.invalidate()
            }
        }
    }

    /** The media item of the Short at [index], its stream looked up in the background the first time. */
    private fun item(shorts: List<YouTubeVideo>, index: Int): Deferred<MediaItem> =
        items.getOrPut(index) {
            val url = shorts[index].url
            viewModelScope.async {
                val videoId = checkNotNull(parseYouTubeLink(url)?.videoId) { "No video ID in $url" }
                MediaItem.Builder()
                    .setMediaId(url)
                    .setUri(YouTube.hlsUrl(videoId))
                    .setMimeType(MimeTypes.APPLICATION_M3U8)
                    .build()
            }
        }

    /** Tries the Short on screen again after an error. */
    fun retry() {
        _current.value?.let { select(it.index) }
    }

    fun pause() {
        playback?.player?.pause()
    }

    /** Stops playing and closes the Shorts, freeing the player and everything preloaded. */
    fun close() {
        playJob?.cancel()
        items.values.forEach { it.cancel() }
        items.clear()
        preloading.clear()
        release()
        _current.value = null
        _session.value = null
        _playbackSpeed.value = 1f
    }

    private fun release() {
        playback?.run {
            preloadManager.release()
            player.release()
        }
        playback = null
        preloadControl.currentIndex = C.INDEX_UNSET
    }

    override fun onCleared() = release()

    /**
     * How far ahead each Short is got ready, by its distance from the one on screen: the first
     * seconds of the ones either side, so they start at once, and just the tracks of the ones
     * after them.
     */
    private class PreloadControl : TargetPreloadStatusControl<Int, PreloadStatus> {
        var currentIndex = C.INDEX_UNSET

        override fun getTargetPreloadStatus(rankingData: Int): PreloadStatus {
            if (currentIndex == C.INDEX_UNSET) return PreloadStatus.PRELOAD_STATUS_NOT_PRELOADED
            return when (abs(rankingData - currentIndex)) {
                1 -> PreloadStatus.specifiedRangeLoaded(PRELOAD_LENGTH_MS)
                2 -> PreloadStatus.PRELOAD_STATUS_TRACKS_SELECTED
                // The one on screen is the player's.
                else -> PreloadStatus.PRELOAD_STATUS_NOT_PRELOADED
            }
        }
    }

    private companion object {
        const val TAG = "ShortsViewModel"

        /** How many Shorts either side of the one on screen are got ready. */
        const val PRELOAD_DISTANCE = 2

        /** How much of the Shorts either side is loaded ahead. */
        const val PRELOAD_LENGTH_MS = 3_000L
    }
}

/**
 * The disk cache Shorts play through. Only one [SimpleCache] may use a directory, so the app
 * keeps one for as long as it runs. The least recently played go once it is full.
 */
@androidx.annotation.OptIn(UnstableApi::class)
private object ShortsCache {
    private const val MAX_BYTES = 100L * 1024 * 1024

    @Volatile
    private var cache: SimpleCache? = null

    fun get(context: Context): SimpleCache = cache ?: synchronized(this) {
        cache ?: SimpleCache(
            File(context.cacheDir, "shorts"),
            LeastRecentlyUsedCacheEvictor(MAX_BYTES),
            StandaloneDatabaseProvider(context),
        ).also { cache = it }
    }
}
