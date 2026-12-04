package dev.odest.remedia.player

import android.app.Application
import android.content.ContentResolver
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.AudioAttributes
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import dev.odest.remedia.youtube.YouTube
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Something the video player can open. */
sealed interface VideoSource {
    /** A video file on the device. */
    data class Local(val uri: Uri) : VideoSource

    /** A YouTube live stream, by its page URL. */
    data class Stream(val url: String, val title: String) : VideoSource {
        override fun toString() = "Stream($url)"
    }
}

/** The open video and whether it is ready to play. */
data class OpenVideo(val source: VideoSource, val title: String?, val status: Status) {
    enum class Status { LOADING, ERROR, READY }

    val isLive: Boolean get() = source is VideoSource.Stream
}

/**
 * Owns the video player, which stays alive while the app's tabs are shown, so a video keeps
 * playing in the mini player. One video is open at a time.
 */
class VideoViewModel(application: Application) : AndroidViewModel(application) {

    private var exoPlayer: ExoPlayer? = null

    /** The player, created on first use. Only read it while a video is open. */
    val player: Player
        get() = exoPlayer ?: ExoPlayer.Builder(getApplication())
            .setAudioAttributes(AudioAttributes.DEFAULT, /* handleAudioFocus = */ true)
            .setHandleAudioBecomingNoisy(true)
            .setSeekBackIncrementMs(SEEK_INCREMENT_MS)
            .setSeekForwardIncrementMs(SEEK_INCREMENT_MS)
            .build()
            .also { exoPlayer = it }

    private val _video = MutableStateFlow<OpenVideo?>(null)

    /** The open video, or null when none is. */
    val video: StateFlow<OpenVideo?> = _video.asStateFlow()

    private var loadJob: Job? = null

    /** Opens [source] in place of the current video and plays it. */
    fun open(source: VideoSource) {
        loadJob?.cancel()
        exoPlayer?.run {
            stop()
            clearMediaItems()
        }
        _video.value = OpenVideo(source, title = (source as? VideoSource.Stream)?.title, status = OpenVideo.Status.LOADING)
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
                            .build() to title
                    }
                    is VideoSource.Stream -> MediaItem.Builder()
                        .setUri(YouTube.liveHlsUrl(source.url))
                        .setMimeType(MimeTypes.APPLICATION_M3U8)
                        .setMediaMetadata(MediaMetadata.Builder().setTitle(source.title).build())
                        .build() to source.title
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load ${opened.source}", e)
                _video.value = opened.copy(status = OpenVideo.Status.ERROR)
                return@launch
            }
            val (mediaItem, title) = loaded
            player.run {
                setMediaItem(mediaItem)
                prepare()
                playWhenReady = true
            }
            _video.value = opened.copy(title = title, status = OpenVideo.Status.READY)
        }
    }

    override fun onCleared() {
        exoPlayer?.release()
    }

    private companion object {
        const val TAG = "VideoViewModel"

        /** Seek step for the back and forward buttons; their icons show 10 seconds. */
        const val SEEK_INCREMENT_MS = 10_000L
    }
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
