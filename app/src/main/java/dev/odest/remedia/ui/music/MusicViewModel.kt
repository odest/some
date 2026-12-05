package dev.odest.remedia.ui.music

import android.app.Application
import android.content.ComponentName
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import dev.odest.remedia.library.LocalSong
import dev.odest.remedia.music.PlaybackService
import dev.odest.remedia.music.toMediaItem
import dev.odest.remedia.youtube.MusicTrack
import androidx.media3.common.MediaItem
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Connects to [PlaybackService]. Living in a ViewModel, the connection survives configuration
 * changes, so the player UI doesn't blink on rotation.
 */
class MusicViewModel(application: Application) : AndroidViewModel(application) {

    private val _controller = MutableStateFlow<MediaController?>(null)

    /** The connected controller, or null while connecting. */
    val controller: StateFlow<MediaController?> = _controller.asStateFlow()

    private val controllerFuture = MediaController.Builder(
        application,
        SessionToken(application, ComponentName(application, PlaybackService::class.java)),
    ).buildAsync()

    init {
        controllerFuture.addListener(
            {
                try {
                    _controller.value = controllerFuture.get()
                } catch (e: Exception) {
                    Log.e(TAG, "Couldn't connect to the playback service", e)
                }
            },
            ContextCompat.getMainExecutor(application),
        )
    }

    /**
     * Replaces the queue with [songs] and plays from [index].
     *
     * @return false if the service isn't connected yet, so nothing plays.
     */
    fun play(songs: List<LocalSong>, index: Int): Boolean = playItems(songs.map(LocalSong::toMediaItem), index)

    /**
     * Plays [track], followed by its YouTube Music radio, which the service queues as it loads.
     *
     * @return false if the service isn't connected yet, so nothing plays.
     */
    fun play(track: MusicTrack): Boolean = playItems(listOf(track.toMediaItem(startsRadio = true)), 0)

    /** Queues [track] right after the current song, or plays it if nothing is queued. */
    fun playNext(track: MusicTrack) = enqueue(track.toMediaItem()) { controller, item ->
        controller.addMediaItem(controller.currentMediaItemIndex + 1, item)
    }

    /** Queues [track] at the end, or plays it if nothing is queued. */
    fun addToQueue(track: MusicTrack) = enqueue(track.toMediaItem()) { controller, item ->
        controller.addMediaItem(item)
    }

    private fun enqueue(item: MediaItem, add: (MediaController, MediaItem) -> Unit): Boolean {
        val controller = _controller.value ?: return false
        if (controller.mediaItemCount == 0) return playItems(listOf(item), 0)
        add(controller, item)
        return true
    }

    private fun playItems(items: List<MediaItem>, index: Int): Boolean {
        val controller = _controller.value ?: return false
        controller.setMediaItems(items, index, 0)
        controller.prepare()
        controller.play()
        return true
    }

    override fun onCleared() {
        MediaController.releaseFuture(controllerFuture)
    }

    private companion object {
        const val TAG = "MusicViewModel"
    }
}
