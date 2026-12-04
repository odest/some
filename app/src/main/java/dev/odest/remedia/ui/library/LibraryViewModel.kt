package dev.odest.remedia.ui.library

import android.app.Application
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.remedia.library.LocalMedia
import dev.odest.remedia.library.LocalSong
import dev.odest.remedia.library.LocalVideo
import kotlinx.coroutines.CancellationException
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

    /** Reloads the kinds of media the app may read; call again when files or permissions change. */
    fun refresh(videos: Boolean, music: Boolean) {
        val resolver = getApplication<Application>().contentResolver
        if (videos) {
            viewModelScope.launch { load("videos") { _videos.value = LocalMedia.videos(resolver) } }
        }
        if (music) {
            viewModelScope.launch { load("music") { _music.value = LocalMedia.music(resolver) } }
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
