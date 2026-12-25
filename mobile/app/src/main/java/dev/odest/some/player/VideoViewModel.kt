package dev.odest.some.player

import android.app.Application
import android.content.ContentResolver
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.PlayerMessage
import androidx.media3.exoplayer.ScrubbingModeParameters
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import com.google.common.net.HttpHeaders
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.DefaultVideoQuality
import dev.odest.some.youtube.Chapter
import dev.odest.some.youtube.SkipSegment
import dev.odest.some.youtube.SponsorBlock
import dev.odest.some.youtube.Storyboard
import dev.odest.some.youtube.YouTube
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Something the video player can open. */
sealed interface VideoSource {
    /** A video file on the device. */
    data class Local(val uri: Uri) : VideoSource

    /**
     * A YouTube video or live stream, by its page URL. A shared link comes without its title,
     * channel and kind; the player learns them as the video loads.
     */
    data class YouTube(
        val url: String,
        val title: String?,
        val isLive: Boolean,
        val channelName: String? = null,
    ) : VideoSource {
        override fun toString() = "YouTube($url)"
    }
}

/**
 * The open video and whether it is ready to play.
 *
 * @property channelName The YouTube channel's name; local files have none.
 * @property storyboard Frames to preview the seek bar with, known once a YouTube video loads.
 * @property chapters The video's chapters, known once a YouTube video loads; empty for videos
 *   without chapters.
 * @property skipSegments The parts SponsorBlock skips, known a moment after a YouTube video
 *   loads; empty for videos without them.
 */
data class OpenVideo(
    val source: VideoSource,
    val title: String?,
    val status: Status,
    val isLive: Boolean = (source as? VideoSource.YouTube)?.isLive == true,
    val channelName: String? = (source as? VideoSource.YouTube)?.channelName,
    val storyboard: Storyboard? = null,
    val chapters: List<Chapter> = emptyList(),
    val skipSegments: List<SkipSegment> = emptyList(),
) {
    enum class Status { LOADING, ERROR, READY }
}

/** That the player just skipped [segment]; [id] tells two skips of the same segment apart. */
data class SkipNotice(val segment: SkipSegment, val id: Int)

/**
 * Owns the video player, which stays alive while the app's tabs are shown, so a video keeps
 * playing in the mini player. One video is open at a time.
 */
class VideoViewModel(application: Application) : AndroidViewModel(application) {

    private var exoPlayer: ExoPlayer? = null
    private var remainingVideos = emptyList<VideoSource>()
    fun playAll(sources: List<VideoSource>) {
        val first = sources.firstOrNull() ?: return
        open(first)
        remainingVideos = sources.drop(1)
    }

    /** The quality picked in Settings for videos to start in. */
    private val defaultQuality = AppSettings(application).videoQuality
        .stateIn(viewModelScope, SharingStarted.Eagerly, DefaultVideoQuality.AUTO)

    /** Whether to skip what SponsorBlock marks, as picked in Settings. */
    private val skipSponsors = AppSettings(application).skipSponsors
        .stateIn(viewModelScope, SharingStarted.Eagerly, true)

    private val watchPositions = WatchPositions(application)

    /**
     * The key the loaded video's position is kept under, or null while none is loaded and for live
     * streams, which have no position to come back to.
     */
    private var watchKey: String? = null

    /** Whether the loaded video still waits for its tracks to start in [defaultQuality]. */
    private var needsDefaultQuality = false

    private val tracksListener = object : Player.Listener {
        override fun onTracksChanged(tracks: Tracks) {
            if (needsDefaultQuality) applyDefaultQuality(tracks)
        }
    }

    /**
     * Whether playback may recover from an error by itself. It may once each time the video gets
     * going, so an error that keeps coming back stops at the play button rather than retrying
     * over and over.
     */
    private var canRecover = true

    private val connectivity = application.getSystemService(ConnectivityManager::class.java)

    /** Waits for a working connection to play on, after a lost one stopped the video. */
    private var networkCallback: ConnectivityManager.NetworkCallback? = null

    /**
     * Plays on by itself after errors that pass: falling behind what a live stream keeps, or a
     * lost connection. Only while the player still means to play, so a video the user or the app
     * paused stays paused.
     */
    private val recoveryListener = object : Player.Listener {
        override fun onPlayerError(error: PlaybackException) {
            if (exoPlayer?.playWhenReady != true || !canRecover) return
            when (error.errorCode) {
                // The connection is there, but too slow to keep up; catch up with the stream.
                PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW -> recover()
                PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED,
                PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_TIMEOUT,
                -> waitForNetwork()
            }
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            if (playbackState == Player.STATE_ENDED && remainingVideos.isNotEmpty()) {
                val next = remainingVideos.first()
                val rest = remainingVideos.drop(1)
                open(next)
                remainingVideos = rest
            }
            if (playbackState == Player.STATE_READY) {
                canRecover = true
                // Played on some other way, such as the play button.
                stopWaitingForNetwork()
            }
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (!playWhenReady) stopWaitingForNetwork()
        }

        // Paused, buffering, or at the end, which starts it over next time.
        override fun onIsPlayingChanged(isPlaying: Boolean) {
            if (!isPlaying) saveWatchPosition()
        }
    }

    private val _playbackSpeed = MutableStateFlow(1f)

    /** The speed picked in the player. Live streams always play at normal speed. */
    val playbackSpeed: StateFlow<Float> = _playbackSpeed.asStateFlow()

    /** The player, created on first use. Only read it while a video is open. */
    val player: Player
        @androidx.annotation.OptIn(UnstableApi::class)
        get() = exoPlayer ?: run {
            // Keeps the video playing while its quality changes.
            val seamlessQuality = SeamlessQuality()
            ExoPlayer.Builder(getApplication())
                .setMediaSourceFactory(DefaultMediaSourceFactory(youTubeDataSourceFactory(getApplication())))
                .setTrackSelector(seamlessQuality.createTrackSelector(getApplication()))
                .setAudioAttributes(AudioAttributes.DEFAULT, /* handleAudioFocus = */ true)
                .setHandleAudioBecomingNoisy(true)
                .setSeekBackIncrementMs(SEEK_INCREMENT_MS)
                .setSeekForwardIncrementMs(SEEK_INCREMENT_MS)
                .build()
                .also {
                    it.scrubbingModeParameters = ScrubbingModeParameters.DEFAULT.buildUpon()
                        .setFractionalSeekTolerance(SCRUB_SEEK_TOLERANCE, SCRUB_SEEK_TOLERANCE)
                        .build()
                    it.addListener(seamlessQuality)
                    it.addListener(tracksListener)
                    it.addListener(recoveryListener)
                    exoPlayer = it
                }
        }

    private val _video = MutableStateFlow<OpenVideo?>(null)

    /** The open video, or null when none is. */
    val video: StateFlow<OpenVideo?> = _video.asStateFlow()

    private var loadJob: Job? = null

    /** The messages that skip the open video's segments as playback reaches them. */
    private val skipMessages = mutableListOf<PlayerMessage>()

    /** Segments brought back with undo, which play from then on. */
    private val undoneSkips = mutableSetOf<SkipSegment>()

    private var skipCount = 0

    private val _skipNotice = MutableStateFlow<SkipNotice?>(null)

    /** The segment just skipped, while the player offers to undo it. */
    val skipNotice: StateFlow<SkipNotice?> = _skipNotice.asStateFlow()

    init {
        // Turning it off in Settings stops skipping in the open video too.
        viewModelScope.launch {
            skipSponsors.collect { skip ->
                if (!skip) {
                    clearSkips()
                    _video.value = _video.value?.copy(skipSegments = emptyList())
                }
            }
        }
    }

    /** Opens [source] in place of the current video and plays it, at normal speed. */
    fun open(source: VideoSource) {
        saveWatchPosition()
        watchKey = null
        remainingVideos = emptyList()
        loadJob?.cancel()
        clearSkips()
        stopWaitingForNetwork()
        canRecover = true
        exoPlayer?.run {
            stop()
            clearMediaItems()
            playbackParameters = PlaybackParameters.DEFAULT
        }
        _playbackSpeed.value = 1f
        _video.value = OpenVideo(source, title = (source as? VideoSource.YouTube)?.title, status = OpenVideo.Status.LOADING)
        load()
    }

    /** Tries loading the open video again after an error. */
    fun retry() = load()

    fun pause() {
        exoPlayer?.pause()
        // Already paused, as while buffering, which doesn't tell the listener again.
        saveWatchPosition()
    }

    /** Stops the video and closes it. */
    fun close() {
        saveWatchPosition()
        watchKey = null
        remainingVideos = emptyList()
        loadJob?.cancel()
        clearSkips()
        stopWaitingForNetwork()
        exoPlayer?.run {
            stop()
            clearMediaItems()
        }
        _video.value = null
    }

    private fun load() {
        val opened = _video.value ?: return
        _video.value = opened.copy(status = OpenVideo.Status.LOADING)
        watchKey = null
        loadJob = viewModelScope.launch {
            var videoId: String? = null
            var key: String? = null
            val loaded = try {
                when (val source = opened.source) {
                    is VideoSource.Local -> {
                        val file = withContext(Dispatchers.IO) {
                            getApplication<Application>().contentResolver.localFile(source.uri)
                        }
                        key = file.watchKey ?: "local:${source.uri}"
                        val title = file.title
                        MediaItem.Builder()
                            .setUri(source.uri)
                            .setMediaMetadata(MediaMetadata.Builder().setTitle(title).build())
                            .build() to opened.copy(title = title)
                    }
                    is VideoSource.YouTube -> {
                        val video = YouTube.playableVideo(source.url)
                        videoId = video.videoId
                        if (!video.isLive) key = "youtube:${video.videoId}"
                        val title = source.title ?: video.title
                        MediaItem.Builder()
                            .setUri(video.hlsUrl)
                            .setMimeType(MimeTypes.APPLICATION_M3U8)
                            .setMediaMetadata(MediaMetadata.Builder().setTitle(title).build())
                            .build() to opened.copy(
                            title = title,
                            isLive = video.isLive,
                            channelName = source.channelName ?: video.channelName,
                            storyboard = video.storyboard,
                            chapters = video.chapters,
                        )
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load ${opened.source}", e)
                _video.value = opened.copy(status = OpenVideo.Status.ERROR)
                return@launch
            }
            val (mediaItem, ready) = loaded
            val startMs = key?.let { watchPositions.positionOf(it) }
            player.run {
                // A quality picked for the previous video doesn't carry over.
                trackSelectionParameters = trackSelectionParameters.buildUpon()
                    .clearOverridesOfType(C.TRACK_TYPE_VIDEO)
                    .build()
                needsDefaultQuality = true
                if (startMs != null) setMediaItem(mediaItem, startMs) else setMediaItem(mediaItem)
                prepare()
                playWhenReady = true
            }
            watchKey = key
            _video.value = ready.copy(status = OpenVideo.Status.READY)

            // Live streams have nothing to skip.
            if (videoId != null && !ready.isLive && skipSponsors.value) {
                val segments = try {
                    SponsorBlock.skipSegments(videoId)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    // The video plays on without skipping.
                    Log.w(TAG, "Couldn't load the segments to skip in $videoId", e)
                    return@launch
                }
                if (segments.isEmpty()) return@launch
                _video.value = _video.value?.copy(skipSegments = segments)
                scheduleSkips(segments)
            }
        }
    }

    /**
     * Skips each of [segments] as playback reaches its start. A segment playback is already in
     * is skipped at once: it most likely starts the video, which plays before they arrive. One the
     * user seeks into later plays, since playback didn't reach its start.
     */
    @androidx.annotation.OptIn(UnstableApi::class)
    private fun scheduleSkips(segments: List<SkipSegment>) {
        val exoPlayer = exoPlayer ?: return
        segments.forEach { segment ->
            skipMessages += exoPlayer.createMessage { _, _ -> skip(segment) }
                .setLooper(Looper.getMainLooper())
                .setPosition(0, segment.startMs)
                // Skips again if playback comes back to it.
                .setDeleteAfterDelivery(false)
                .send()
        }
        val position = exoPlayer.currentPosition
        segments.firstOrNull { position >= it.startMs && position < it.endMs }?.let(::skip)
    }

    private fun skip(segment: SkipSegment) {
        if (segment in undoneSkips) return
        exoPlayer?.seekTo(segment.endMs)
        _skipNotice.value = SkipNotice(segment, ++skipCount)
    }

    /** Goes back to the start of the segment just skipped, which plays from then on. */
    fun undoSkip() {
        val segment = _skipNotice.value?.segment ?: return
        undoneSkips += segment
        exoPlayer?.seekTo(segment.startMs)
        _skipNotice.value = null
    }

    /** Stops offering to undo the skip [id], once its notice has been shown long enough. */
    fun dismissSkipNotice(id: Int) {
        if (_skipNotice.value?.id == id) _skipNotice.value = null
    }

    @androidx.annotation.OptIn(UnstableApi::class)
    private fun clearSkips() {
        skipMessages.forEach { it.cancel() }
        skipMessages.clear()
        undoneSkips.clear()
        _skipNotice.value = null
    }

    /**
     * Switches the video to the quality picked in Settings once its qualities are known, after
     * which the player's quality menu takes over. A video with only one quality is left on Auto.
     */
    private fun applyDefaultQuality(tracks: Tracks) {
        val qualities = tracks.videoQualities()
        // The tracks of a video that is still loading come later.
        if (qualities.isEmpty()) return
        needsDefaultQuality = false
        val max = defaultQuality.value.resolution ?: return
        if (qualities.size < 2) return
        val resolution = preferredResolution(qualities.map { it.resolution }, max) ?: return
        player.selectQuality(qualities.first { it.resolution == resolution })
    }

    /**
     * Keeps where the loaded video is, to play on from there when it is opened again, however close
     * to the end. Only a video played to its very end starts over. Nothing is kept until the video
     * knows its length.
     */
    private fun saveWatchPosition() {
        val key = watchKey ?: return
        val player = exoPlayer ?: return
        if (player.duration == C.TIME_UNSET) return
        val positionMs = player.currentPosition
        val ended = player.playbackState == Player.STATE_ENDED
        viewModelScope.launch { watchPositions.save(key, positionMs, ended) }
    }

    fun setPlaybackSpeed(speed: Float) {
        _playbackSpeed.value = speed
        exoPlayer?.playbackParameters = PlaybackParameters(speed)
    }

    /**
     * Prepares the player again after an error, from the live edge for a live stream, which has
     * moved on in the meantime; a video plays on from where it stopped.
     */
    private fun recover() {
        stopWaitingForNetwork()
        val player = exoPlayer ?: return
        // Played on, paused or closed while waiting.
        if (!player.playWhenReady || player.playerError == null) return
        canRecover = false
        Log.i(TAG, "Recovering from ${player.playerError?.errorCodeName}")
        if (player.isCurrentMediaItemLive || _video.value?.isLive == true) player.seekToDefaultPosition()
        player.prepare()
    }

    /**
     * Recovers once a working connection is there: at once if there already is one, such as a
     * weak Wi-Fi that dropped a request.
     */
    private fun waitForNetwork() {
        if (networkCallback != null) return
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
                if (capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) && networkCallback === this) {
                    recover()
                }
            }
        }
        try {
            // On the main thread, where the player is used.
            connectivity.registerDefaultNetworkCallback(callback, Handler(Looper.getMainLooper()))
            networkCallback = callback
        } catch (e: RuntimeException) {
            // The video then waits for the play button, as without this.
            Log.w(TAG, "Couldn't watch for the connection to come back", e)
        }
    }

    private fun stopWaitingForNetwork() {
        val callback = networkCallback ?: return
        networkCallback = null
        try {
            connectivity.unregisterNetworkCallback(callback)
        } catch (e: IllegalArgumentException) {
            Log.w(TAG, "The connection callback was already gone", e)
        }
    }

    override fun onCleared() {
        stopWaitingForNetwork()
        exoPlayer?.release()
    }

    private companion object {
        const val TAG = "VideoViewModel"

        /** Seek step for the back and forward buttons; their icons show 10 seconds. */
        const val SEEK_INCREMENT_MS = 10_000L

        /**
         * How far, as a fraction of the duration, a seek while dragging the seek bar may land
         * from the thumb. Landing on the nearest key frame shows it without decoding the frames
         * after it, so the video keeps up with the thumb. Letting go seeks exactly.
         */
        const val SCRUB_SEEK_TOLERANCE = 0.01
    }
}

/** Reads local files and the web, sending YouTube the User-Agent its streams need. */
@androidx.annotation.OptIn(UnstableApi::class)
internal fun youTubeDataSourceFactory(context: Context): DataSource.Factory {
    val http = ResolvingDataSource.Factory(DefaultHttpDataSource.Factory()) { dataSpec ->
        val userAgent = YouTube.userAgentFor(dataSpec.uri.toString())
        if (userAgent == null) dataSpec else dataSpec.withAdditionalHeaders(mapOf(HttpHeaders.USER_AGENT to userAgent))
    }
    return DefaultDataSource.Factory(context, http)
}

/** A file's name and size, as its provider reports them, either of which may be missing. */
private class LocalFile(val name: String?, val size: Long?) {

    /** The file name without its extension. */
    val title: String? get() = name?.substringBeforeLast('.')

    /**
     * Tells the file apart by its name and size rather than its URI, since an app that shares the
     * same file again may give it a different URI.
     */
    val watchKey: String? get() = if (name != null && size != null) "local:$name:$size" else null
}

private fun ContentResolver.localFile(uri: Uri): LocalFile =
    try {
        query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { cursor ->
            if (!cursor.moveToFirst()) return@use null
            val name = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 && !cursor.isNull(it) }
                ?.let(cursor::getString)
            val size = cursor.getColumnIndex(OpenableColumns.SIZE).takeIf { it >= 0 && !cursor.isNull(it) }
                ?.let(cursor::getLong)
            LocalFile(name, size)
        } ?: LocalFile(null, null)
    } catch (_: SecurityException) {
        // Read access can be revoked; the player then shows the error.
        LocalFile(null, null)
    }
