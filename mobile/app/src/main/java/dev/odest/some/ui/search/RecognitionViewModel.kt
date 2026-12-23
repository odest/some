package dev.odest.some.ui.search

import android.Manifest
import android.util.Log
import androidx.annotation.RequiresPermission
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.recognition.Microphone
import dev.odest.some.recognition.MicrophoneException
import dev.odest.some.recognition.RecognizedSong
import dev.odest.some.recognition.Shazam
import dev.odest.some.recognition.SongRecognizer
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The song recognised, looked up on YouTube Music so it can be played and downloaded. */
sealed interface MusicMatch {
    data object Searching : MusicMatch
    data class Found(val track: MusicTrack) : MusicMatch

    /** YouTube Music had nothing for it, or couldn't be reached; it can still be searched for. */
    data object Missing : MusicMatch
}

/** How identifying the song playing around the phone is going. */
sealed interface RecognitionState {
    /** Not listening: not started yet, or stopped while the app was away. */
    data object Idle : RecognitionState
    data object Listening : RecognitionState

    /** Done listening without a match, while the last lookup is still out. */
    data object Identifying : RecognitionState
    data class Found(val song: RecognizedSong, val match: MusicMatch) : RecognitionState
    data object NotFound : RecognitionState

    /** The microphone couldn't be used. */
    data object MicrophoneFailed : RecognitionState

    /** Shazam couldn't be reached or answered with an error. */
    data object Failed : RecognitionState
}

/**
 * Identifies the song playing around the phone: listens through the microphone, asks Shazam
 * while listening, and once it knows the song, finds it on YouTube Music.
 */
class RecognitionViewModel : ViewModel() {

    private val recognizer = SongRecognizer(identify = Shazam::identify)

    private val _state = MutableStateFlow<RecognitionState>(RecognitionState.Idle)
    val state: StateFlow<RecognitionState> = _state.asStateFlow()

    private var job: Job? = null

    /** Starts listening, unless it already is or has come to an outcome. */
    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun start() {
        if (_state.value == RecognitionState.Idle) listen()
    }

    /** Listens again from the start. */
    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun retry() = listen()

    /**
     * Stops listening while the app is away, where Android hears nothing anyway; [start] begins
     * again. An outcome already reached is kept.
     */
    fun pause() {
        val current = _state.value
        if (current == RecognitionState.Listening || current == RecognitionState.Identifying) {
            job?.cancel()
            _state.value = RecognitionState.Idle
        }
    }

    /** Stops and forgets the outcome, so the panel opens fresh next time. */
    fun reset() {
        job?.cancel()
        _state.value = RecognitionState.Idle
    }

    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    private fun listen() {
        job?.cancel()
        _state.value = RecognitionState.Listening
        job = viewModelScope.launch {
            val song = try {
                recognizer.recognize(Microphone.listen(), onListened = { _state.value = RecognitionState.Identifying })
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't identify the song", e)
                // Taking the permission away while listening ends in a SecurityException.
                val microphone = e is MicrophoneException || e is SecurityException
                _state.value = if (microphone) RecognitionState.MicrophoneFailed else RecognitionState.Failed
                return@launch
            }
            if (song == null) {
                _state.value = RecognitionState.NotFound
                return@launch
            }
            _state.value = RecognitionState.Found(song, MusicMatch.Searching)
            val match = findOnYouTubeMusic(song)
            _state.update { current ->
                if (current is RecognitionState.Found && current.song == song) current.copy(match = match) else current
            }
        }
    }

    /** The first song YouTube Music finds for the name and artist, which is nearly always the one. */
    private suspend fun findOnYouTubeMusic(song: RecognizedSong): MusicMatch = try {
        YouTubeMusic.search(searchText(song)).tracks.firstOrNull()?.let(MusicMatch::Found) ?: MusicMatch.Missing
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't find \"${song.title}\" on YouTube Music", e)
        MusicMatch.Missing
    }

    companion object {
        private const val TAG = "RecognitionViewModel"

        /** What to search YouTube Music for to find [song]. */
        fun searchText(song: RecognizedSong) = "${song.title} ${song.artist}"
    }
}
