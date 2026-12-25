package dev.odest.some.ui.music

import android.app.Application
import android.content.ComponentName
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.youtube.RadioPage
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import dev.odest.some.library.LocalSong
import dev.odest.some.music.LikedSong
import dev.odest.some.music.PlaybackService
import dev.odest.some.music.toMediaItem
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.MusicCollection
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import android.net.Uri
import dev.odest.some.music.audioFileMediaItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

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

    /**
     * Replaces the queue with [tracks] and plays them from the first, without a radio after them.
     *
     * @return false if the service isn't connected yet, so nothing plays.
     */
    fun playAll(tracks: List<MusicTrack>, index: Int = 0, collection: MusicCollection? = null): Boolean =
        playItems(tracks.map { it.toMediaItem(collection = collection) }, index)

    private var playlistJob: Job? = null

    /**
     * Plays the album or playlist with [playlistId] from its first song. Its first page plays as
     * soon as it is in; the pages after it join the queue in the background.
     *
     * @return false if it couldn't be loaded or the service isn't connected, so nothing plays.
     */
    suspend fun playPlaylist(playlistId: String): Boolean {
        val page = try {
            YouTubeMusic.playlist(playlistId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "Couldn't load the playlist $playlistId", e)
            return false
        }
        if (page.tracks.isEmpty() || !playItems(page.tracks.map { it.toMediaItem() }, 0)) return false
        queueRest(page)
        return true
    }

    /**
     * Adds the pages that follow [first] to the queue, up to [PLAYLIST_MAX_SONGS] songs, and stops
     * once something else replaces the queue.
     */
    private fun queueRest(first: RadioPage) {
        val firstId = first.tracks.first().toMediaItem().mediaId
        playlistJob = viewModelScope.launch {
            var page = first
            var queued = page.tracks.size
            while (page.hasNext && queued < PLAYLIST_MAX_SONGS) {
                page = try {
                    YouTubeMusic.radioAfter(page)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    Log.w(TAG, "Couldn't load the rest of the playlist", e)
                    return@launch
                }
                val controller = _controller.value ?: return@launch
                if (controller.mediaItemCount == 0 || controller.getMediaItemAt(0).mediaId != firstId) return@launch
                // A playlist's later pages can repeat songs already queued.
                val known = (0 until controller.mediaItemCount).mapTo(HashSet()) { controller.getMediaItemAt(it).mediaId }
                val items = page.tracks.map { it.toMediaItem() }.filter { known.add(it.mediaId) }
                if (items.isEmpty()) return@launch
                controller.addMediaItems(items)
                queued += items.size
            }
        }
    }

    /**
     * Plays a music file another app shared, once the service is connected.
     *
     * @return false if it couldn't connect, so nothing plays.
     */
    suspend fun playFile(uri: Uri): Boolean {
        val item = withContext(Dispatchers.IO) { audioFileMediaItem(getApplication(), uri) }
        awaitController()
        return playItems(listOf(item), 0)
    }

    /**
     * Plays [track] like [play], once the service is connected, as it may not be yet when a share
     * opens the app.
     */
    suspend fun playWhenConnected(track: MusicTrack): Boolean {
        awaitController()
        return play(track)
    }

    /**
     * Plays [songs] from [index] like [play], once the service is connected, as the assistant ends
     * its conversation first.
     */
    suspend fun playWhenConnected(songs: List<LocalSong>, index: Int): Boolean {
        awaitController()
        return play(songs, index)
    }

    /**
     * Plays [tracks] from the first like [playAll], once the service is connected, as the assistant
     * ends its conversation first.
     */
    suspend fun playAllWhenConnected(tracks: List<MusicTrack>): Boolean {
        awaitController()
        return playAll(tracks)
    }

    private suspend fun awaitController() {
        // A failed connection never arrives; the caller then gives up after the timeout.
        withTimeoutOrNull(CONNECT_TIMEOUT_MS) { controller.filterNotNull().first() }
    }

    /** Queues [track] right after the current song, or plays it if nothing is queued. */
    fun playNext(track: MusicTrack) = enqueue(track.toMediaItem()) { controller, item ->
        controller.addMediaItem(controller.currentMediaItemIndex + 1, item)
    }

    /** Queues [track] at the end, or plays it if nothing is queued. */
    fun addToQueue(track: MusicTrack) = enqueue(track.toMediaItem()) { controller, item ->
        controller.addMediaItem(item)
    }

    /** Queues [song] right after the current song, or plays it if nothing is queued. */
    fun playNext(song: LocalSong) = enqueue(song.toMediaItem()) { controller, item ->
        controller.addMediaItem(controller.currentMediaItemIndex + 1, item)
    }

    /** Queues [song] at the end, or plays it if nothing is queued. */
    fun addToQueue(song: LocalSong) = enqueue(song.toMediaItem()) { controller, item ->
        controller.addMediaItem(item)
    }

    /** Queues [songs] in order right after the current song, or plays them if nothing is queued. */
    fun playNext(songs: List<LocalSong>) = enqueueAll(songs.map { it.toMediaItem() }, next = true)

    /** Queues [songs] in order at the end, or plays them if nothing is queued. */
    fun addToQueue(songs: List<LocalSong>) = enqueueAll(songs.map { it.toMediaItem() }, next = false)

    /** Queues the kept [songs] in order right after the current song, or plays them if nothing is queued. */
    @JvmName("playNextKept")
    fun playNext(songs: List<LikedSong>) = enqueueAll(songs.mapNotNull { it.toMediaItem() }, next = true)

    /** Queues the kept [songs] in order at the end, or plays them if nothing is queued. */
    @JvmName("addKeptToQueue")
    fun addToQueue(songs: List<LikedSong>) = enqueueAll(songs.mapNotNull { it.toMediaItem() }, next = false)

    private fun enqueueAll(items: List<MediaItem>, next: Boolean): Boolean {
        val controller = _controller.value ?: return false
        if (items.isEmpty()) return false
        if (controller.mediaItemCount == 0) return playItems(items, 0)
        if (next) controller.addMediaItems(controller.currentMediaItemIndex + 1, items) else controller.addMediaItems(items)
        return true
    }

    /** Appends the collection in order, or starts it if the queue is empty. */
    fun addToQueue(tracks: List<MusicTrack>, collection: MusicCollection): Boolean {
        val controller = _controller.value
        if (controller == null || tracks.isEmpty()) {
            val reason = if (controller == null) "playback controller disconnected" else "collection is empty"
            Log.w(TAG, "Could not queue ${collection.playlistId}: $reason")
            return false
        }
        val items = tracks.map { it.toMediaItem(collection = collection) }
        if (controller.mediaItemCount == 0) {
            if (!playItems(items, 0)) {
                Log.w(TAG, "Could not start ${collection.playlistId}: playback controller disconnected")
                return false
            }
        } else {
            controller.addMediaItems(items)
        }
        return true
    }

    /** Queues the collection in order right after the current song, or starts it if the queue is empty. */
    fun playNext(tracks: List<MusicTrack>, collection: MusicCollection): Boolean {
        val controller = _controller.value
        if (controller == null || tracks.isEmpty()) return false
        val items = tracks.map { it.toMediaItem(collection = collection) }
        if (controller.mediaItemCount == 0) return playItems(items, 0)
        controller.addMediaItems(controller.currentMediaItemIndex + 1, items)
        return true
    }

    private fun enqueue(item: MediaItem, add: (MediaController, MediaItem) -> Unit): Boolean {
        val controller = _controller.value ?: return false
        if (controller.mediaItemCount == 0) return playItems(listOf(item), 0)
        add(controller, item)
        return true
    }

    /**
     * Replaces the queue with the liked [songs] and plays them from the one at [index].
     *
     * @return false if the service isn't connected yet, so nothing plays.
     */
    fun playLiked(songs: List<LikedSong>, index: Int): Boolean {
        val items = songs.mapNotNull { it.toMediaItem() }
        if (items.isEmpty()) return false
        // A song that can't be queued is left out, so the tapped one keeps its place.
        val start = songs.take(index).count { it.toMediaItem() != null }
        return playItems(items, start.coerceAtMost(items.lastIndex))
    }

    /**
     * Runs [rewrite], which writes the file of the song with [mediaId] anew and gives the song as it
     * is then. The queue shows it so from then on. If it plays, or is about to, it stops for that long:
     * the player would read a file that is half the old one and half the new.
     */
    suspend fun rewriting(mediaId: String, rewrite: suspend () -> LocalSong?) {
        val controller = _controller.value
        if (controller == null) {
            rewrite()
            return
        }
        val isRead = controller.playbackState != Player.STATE_IDLE &&
            listOf(controller.currentMediaItemIndex, controller.nextMediaItemIndex)
                .any { it in 0 until controller.mediaItemCount && controller.getMediaItemAt(it).mediaId == mediaId }
        if (isRead) controller.stop()
        try {
            val item = rewrite()?.toMediaItem() ?: return
            for (index in 0 until controller.mediaItemCount) {
                if (controller.getMediaItemAt(index).mediaId == mediaId) controller.replaceMediaItem(index, item)
            }
        } finally {
            // It plays on from where it was, unless it was paused.
            if (isRead) controller.prepare()
        }
    }

    private fun playItems(items: List<MediaItem>, index: Int): Boolean {
        val controller = _controller.value ?: return false
        // A new queue ends the one a playlist was still filling.
        playlistJob?.cancel()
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
        const val CONNECT_TIMEOUT_MS = 10_000L

        /** How many songs of an album or playlist are queued at most. */
        const val PLAYLIST_MAX_SONGS = 200
    }
}
