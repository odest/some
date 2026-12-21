package dev.odest.some.ui.library

import android.app.Application
import android.database.ContentObserver
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.library.LocalMedia
import dev.odest.some.library.LocalSong
import dev.odest.some.library.LocalVideo
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Loads the videos and music on the device. A null list means it hasn't loaded yet. */
class LibraryViewModel(application: Application) : AndroidViewModel(application) {

    private val _videos = MutableStateFlow<List<LocalVideo>?>(null)
    val videos: StateFlow<List<LocalVideo>?> = _videos.asStateFlow()

    private val _music = MutableStateFlow<List<LocalSong>?>(null)
    val music: StateFlow<List<LocalSong>?> = _music.asStateFlow()

    private var videoLoad: Job? = null
    private var musicLoad: Job? = null

    /** Observe before the initial read so a download finishing during that read isn't missed. */
    fun observeMedia(videos: Boolean, music: Boolean): () -> Unit {
        val resolver = getApplication<Application>().contentResolver
        val handler = Handler(Looper.getMainLooper())
        fun observer(video: Boolean) = object : ContentObserver(handler) {
            override fun onChange(selfChange: Boolean) {
                refresh(videos = video, music = !video)
            }
        }

        val videoObserver = if (videos) observer(true) else null
        val musicObserver = if (music) observer(false) else null
        videoObserver?.let { resolver.registerContentObserver(LocalMedia.videoCollection, true, it) }
        musicObserver?.let { resolver.registerContentObserver(LocalMedia.audioCollection, true, it) }
        refresh(videos, music)
        return {
            videoObserver?.let(resolver::unregisterContentObserver)
            musicObserver?.let(resolver::unregisterContentObserver)
        }
    }

    /** Reloads the kinds of media the app may read; call again when files or permissions change. */
    fun refresh(videos: Boolean, music: Boolean) {
        val resolver = getApplication<Application>().contentResolver
        if (videos) {
            videoLoad?.cancel()
            videoLoad = viewModelScope.launch { load("videos") { _videos.value = LocalMedia.videos(resolver) } }
        }
        if (music) {
            musicLoad?.cancel()
            musicLoad = viewModelScope.launch { load("music") { _music.value = LocalMedia.music(resolver) } }
        }
    }

    private suspend fun load(kind: String, block: suspend () -> Unit) {
        try {
            block()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // MediaStore throws SecurityException if access is revoked mid-query; the next refresh retries.
            Log.w(TAG, "Couldn't load $kind", e)
        }
    }

    private companion object {
        const val TAG = "LibraryViewModel"
    }
}
