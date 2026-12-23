package dev.odest.some.ui.home

import android.app.Application
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.youtube.CachedMusicPage
import dev.odest.some.youtube.MusicHome
import dev.odest.some.youtube.MusicMood
import dev.odest.some.youtube.MusicPageCache
import dev.odest.some.youtube.MusicShelf
import dev.odest.some.youtube.YouTubeMusic
import dev.odest.some.youtube.isFresh
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.util.Locale

sealed interface MusicPageUiState {
    data object Loading : MusicPageUiState
    data object Error : MusicPageUiState

    /**
     * @property moods The moods the page can be narrowed to.
     * @property mood The mood shown, or null for the whole page.
     * @property shelves The shelves of [mood], or of the whole page.
     * @property isLoadingMood Whether [mood] is loading, with nothing of it to show yet.
     * @property isRefreshing Whether what is shown is being fetched again.
     */
    data class Loaded(
        val moods: List<MusicMood>,
        val mood: MusicMood? = null,
        val shelves: List<MusicShelf>,
        val isLoadingMood: Boolean = false,
        val isRefreshing: Boolean = false,
    ) : MusicPageUiState
}

/**
 * Loads the Music page: YouTube Music's home page as it shows without an account, followed by the
 * trending songs and new releases of its explore page. The page is kept on the device, shown at
 * once on launch and fetched again only once it is no longer fresh, or on a pull to refresh.
 * A mood narrows the page to YouTube Music's home for that mood; moods aren't kept.
 */
class MusicPageViewModel(application: Application) : AndroidViewModel(application) {

    private val cache = MusicPageCache(application)

    private val _uiState = MutableStateFlow<MusicPageUiState>(MusicPageUiState.Loading)
    val uiState: StateFlow<MusicPageUiState> = _uiState.asStateFlow()

    private val _failures = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

    /** Emits when a refresh or a mood fails, while what was there before stays on screen. */
    val failures: SharedFlow<Unit> = _failures.asSharedFlow()

    /** The whole page, to go back to from a mood. */
    private var page: MusicHome? = null
    private var loadJob: Job? = null
    private var moodJob: Job? = null

    init {
        loadJob = viewModelScope.launch {
            val saved = cache.read()
            if (saved != null) show(saved.home)
            if (saved == null || !isFresh(saved, System.currentTimeMillis(), Locale.getDefault().toLanguageTag())) fetch()
        }
    }

    /** Fetches the page again after it failed. */
    fun retry() {
        loadJob?.cancel()
        _uiState.value = MusicPageUiState.Loading
        loadJob = viewModelScope.launch { fetch() }
    }

    /** Fetches the mood shown, or else the whole page, again, keeping what is shown until it is in. */
    fun refresh() {
        val state = _uiState.value as? MusicPageUiState.Loaded ?: return retry()
        val mood = state.mood
        if (mood != null) {
            if (moodJob?.isActive != true) loadMood(mood, refreshing = true)
            return
        }
        if (loadJob?.isActive == true) return
        loadJob = viewModelScope.launch { fetch() }
    }

    /** Narrows the page to [mood], or with null, shows the whole page again. */
    fun select(mood: MusicMood?) {
        val state = _uiState.value as? MusicPageUiState.Loaded ?: return
        if (state.mood == mood) return
        moodJob?.cancel()
        val whole = page ?: return
        if (mood == null) {
            _uiState.value = state.copy(mood = null, shelves = whole.shelves, isLoadingMood = false, isRefreshing = false)
            return
        }
        _uiState.value = state.copy(mood = mood, shelves = emptyList(), isLoadingMood = true)
        loadMood(mood, refreshing = false)
    }

    /**
     * Loads the shelves of [mood]. If they don't load, a refresh keeps the mood's shelves shown,
     * and a newly picked mood goes back to the whole page.
     */
    private fun loadMood(mood: MusicMood, refreshing: Boolean) {
        moodJob?.cancel()
        if (refreshing) _uiState.update { if (it is MusicPageUiState.Loaded) it.copy(isRefreshing = true) else it }
        moodJob = viewModelScope.launch {
            val shelves = try {
                YouTubeMusic.home(mood).shelves.ifEmpty { null }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load the mood ${mood.title}", e)
                null
            }
            if (shelves == null) _failures.tryEmit(Unit)
            _uiState.update { current ->
                when {
                    current !is MusicPageUiState.Loaded || current.mood != mood -> current
                    shelves != null -> current.copy(shelves = shelves, isLoadingMood = false, isRefreshing = false)
                    refreshing -> current.copy(isRefreshing = false)
                    else -> current.copy(mood = null, shelves = page?.shelves.orEmpty(), isLoadingMood = false)
                }
            }
        }
    }

    /**
     * Fetches the home and explore pages together and saves them. A failure keeps what is shown,
     * and only fails the page when nothing is.
     */
    private suspend fun fetch() {
        _uiState.update { if (it is MusicPageUiState.Loaded) it.copy(isRefreshing = true) else it }
        try {
            val home = coroutineScope {
                val explore = async { YouTubeMusic.explore() }
                val home = YouTubeMusic.home()
                home.copy(shelves = home.shelves + explore.await())
            }
            cache.write(CachedMusicPage(System.currentTimeMillis(), home, Locale.getDefault().toLanguageTag()))
            show(home)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "Couldn't load the Music page", e)
            if (_uiState.value is MusicPageUiState.Loaded) {
                _failures.tryEmit(Unit)
                _uiState.update { if (it is MusicPageUiState.Loaded) it.copy(isRefreshing = false) else it }
            } else {
                _uiState.value = MusicPageUiState.Error
            }
        }
    }

    /** Shows the whole of [home], unless a mood is picked, which stays. */
    private fun show(home: MusicHome) {
        page = home
        _uiState.update { current ->
            if (current is MusicPageUiState.Loaded && current.mood != null) {
                current.copy(moods = home.moods, isRefreshing = false)
            } else {
                MusicPageUiState.Loaded(moods = home.moods, shelves = home.shelves)
            }
        }
    }

    private companion object {
        const val TAG = "MusicPageViewModel"
    }
}
