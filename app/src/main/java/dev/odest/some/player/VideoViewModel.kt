package dev.odest.some.player

import android.app.Application
import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.ScrubbingModeParameters
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import com.google.common.net.HttpHeaders
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.DefaultVideoQuality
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
 * @property chapterStartsMs Where the video's chapters after the first start, to divide the seek
 *   bar at; known once a YouTube video loads, and empty for videos without chapters.
 */
data class OpenVideo(
    val source: VideoSource,
    val title: String?,
    val status: Status,
    val isLive: Boolean = (source as? VideoSource.YouTube)?.isLive == true,
    val channelName: String? = (source as? VideoSource.YouTube)?.channelName,
    val storyboard: Storyboard? = null,
    val chapterStartsMs: List<Long> = emptyList(),
) {
    enum class Status { LOADING, ERROR, READY }
}

/**
 * Owns the video player, which stays alive while the app's tabs are shown, so a video keeps
 * playing in the mini player. One video is open at a time.
 */
class VideoViewModel(application: Application) : AndroidViewModel(application) {

    private var exoPlayer: ExoPlayer? = null

    /** The quality picked in Settings for videos to start in. */
    private val defaultQuality = AppSettings(application).videoQuality
        .stateIn(viewModelScope, SharingStarted.Eagerly, DefaultVideoQuality.AUTO)

    /** Whether the loaded video still waits for its tracks to start in [defaultQuality]. */
    private var needsDefaultQuality = false

    private val tracksListener = object : Player.Listener {
        override fun onTracksChanged(tracks: Tracks) {
            if (needsDefaultQuality) applyDefaultQuality(tracks)
        }
    }

    private val _playbackSpeed = MutableStateFlow(1f)

    /** The speed picked in the player. Live streams always play at normal speed. */
    val playbackSpeed: StateFlow<Float> = _playbackSpeed.asStateFlow()

    /** The player, created on first use. Only read it while a video is open. */
    val player: Player
        @androidx.annotation.OptIn(UnstableApi::class)
        get() = exoPlayer ?: ExoPlayer.Builder(getApplication())
            .setMediaSourceFactory(DefaultMediaSourceFactory(youTubeDataSourceFactory(getApplication())))
            .setAudioAttributes(AudioAttributes.DEFAULT, /* handleAudioFocus = */ true)
            .setHandleAudioBecomingNoisy(true)
            .setSeekBackIncrementMs(SEEK_INCREMENT_MS)
            .setSeekForwardIncrementMs(SEEK_INCREMENT_MS)
            .build()
            .also {
                it.scrubbingModeParameters = ScrubbingModeParameters.DEFAULT.buildUpon()
                    .setFractionalSeekTolerance(SCRUB_SEEK_TOLERANCE, SCRUB_SEEK_TOLERANCE)
                    .build()
                it.addListener(tracksListener)
                exoPlayer = it
            }

    private val _video = MutableStateFlow<OpenVideo?>(null)

    /** The open video, or null when none is. */
    val video: StateFlow<OpenVideo?> = _video.asStateFlow()

    private var loadJob: Job? = null

    /** Opens [source] in place of the current video and plays it, at normal speed. */
    fun open(source: VideoSource) {
        loadJob?.cancel()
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
    }

    /** Stops the video and closes it. */
    fun close() {
        loadJob?.cancel()
        exoPlayer?.run {
            stop()
            clearMediaItems()
        }
        _video.value = null
    }

    private fun load() {
        val opened = _video.value ?: return
        _video.value = opened.copy(status = OpenVideo.Status.LOADING)
        loadJob = viewModelScope.launch {
            val loaded = try {
                when (val source = opened.source) {
                    is VideoSource.Local -> {
                        val title = withContext(Dispatchers.IO) {
                            getApplication<Application>().contentResolver.displayName(source.uri)
                        }
                        MediaItem.Builder()
                            .setUri(source.uri)
                            .setMediaMetadata(MediaMetadata.Builder().setTitle(title).build())
                            .build() to opened.copy(title = title)
                    }
                    is VideoSource.YouTube -> {
                        val video = YouTube.playableVideo(source.url)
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
                            chapterStartsMs = video.chapterStartsMs,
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
            player.run {
                // A quality picked for the previous video doesn't carry over.
                trackSelectionParameters = trackSelectionParameters.buildUpon()
                    .clearOverridesOfType(C.TRACK_TYPE_VIDEO)
                    .build()
                needsDefaultQuality = true
                setMediaItem(mediaItem)
                prepare()
                playWhenReady = true
            }
            _video.value = ready.copy(status = OpenVideo.Status.READY)
        }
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

    fun setPlaybackSpeed(speed: Float) {
        _playbackSpeed.value = speed
        exoPlayer?.playbackParameters = PlaybackParameters(speed)
    }

    override fun onCleared() {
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

/**
 * Reads local files and the web, sending YouTube the User-Agent its streams need, the way
 * NewPipe does.
 */
@androidx.annotation.OptIn(UnstableApi::class)
internal fun youTubeDataSourceFactory(context: Context): DataSource.Factory {
    val http = ResolvingDataSource.Factory(DefaultHttpDataSource.Factory()) { dataSpec ->
        val userAgent = YouTube.userAgentFor(dataSpec.uri.toString())
        if (userAgent == null) dataSpec else dataSpec.withAdditionalHeaders(mapOf(HttpHeaders.USER_AGENT to userAgent))
    }
    return DefaultDataSource.Factory(context, http)
}

/** The file name of [uri] without its extension, or null if the provider doesn't report one. */
private fun ContentResolver.displayName(uri: Uri): String? =
    try {
        query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0)?.substringBeforeLast('.') else null
        }
    } catch (_: SecurityException) {
        // Read access can be revoked; the player then shows the error.
        null
    }
