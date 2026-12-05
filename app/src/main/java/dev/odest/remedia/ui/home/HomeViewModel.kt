package dev.odest.remedia.ui.home

import android.util.Log
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.remedia.youtube.LiveStream
import dev.odest.remedia.youtube.LiveStreamsPage
import dev.odest.remedia.youtube.MusicTrack
import dev.odest.remedia.youtube.YouTube
import dev.odest.remedia.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

sealed interface HomeUiState {
    data object Loading : HomeUiState
    data object Error : HomeUiState

    /**
     * @property hasMore Whether another page can be loaded.
     * @property isLoadingMore Whether the next page is being loaded.
     * @property loadMoreFailed Whether loading the next page failed; cleared on retry.
     */
    data class Loaded(
        val streams: List<LiveStream>,
        val hasMore: Boolean,
        val isLoadingMore: Boolean = false,
        val loadMoreFailed: Boolean = false,
    ) : HomeUiState
}

sealed interface TrendingMusicUiState {
    data object Loading : TrendingMusicUiState
    data object Error : TrendingMusicUiState
    data class Loaded(val songs: List<MusicTrack>) : TrendingMusicUiState
}

/** Loads the streams that are live on YouTube now, a page at a time, and YouTube Music's trending songs. */
class HomeViewModel : ViewModel() {

    private val _uiState = MutableStateFlow<HomeUiState>(HomeUiState.Loading)
    val uiState: StateFlow<HomeUiState> = _uiState.asStateFlow()

    private val _music = MutableStateFlow<TrendingMusicUiState>(TrendingMusicUiState.Loading)
    val music: StateFlow<TrendingMusicUiState> = _music.asStateFlow()
    private var musicJob: Job? = null

    /** The last loaded page, which knows where the next one starts. */
    private var lastPage: LiveStreamsPage? = null
    private var loadJob: Job? = null

    init {
        load()
        loadMusic()
    }

    /** Loads the trending music, replacing what is shown. */
    fun loadMusic() {
        musicJob?.cancel()
        _music.value = TrendingMusicUiState.Loading
        musicJob = viewModelScope.launch {
            _music.value = try {
                TrendingMusicUiState.Loaded(YouTubeMusic.trending().distinctBy { it.videoId })
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load trending music", e)
                TrendingMusicUiState.Error
            }
        }
    }

    /** Loads the first page, replacing everything shown. */
    fun load() {
        loadJob?.cancel()
        _uiState.value = HomeUiState.Loading
        loadJob = viewModelScope.launch {
            _uiState.value = try {
                val page = YouTube.liveStreams()
                lastPage = page
                HomeUiState.Loaded(page.streams.distinctBy { it.url }, hasMore = page.hasNext)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load live streams", e)
                HomeUiState.Error
            }
        }
    }

    /** Appends the next page, unless one is already loading or there is none. */
    fun loadMore() {
        val state = _uiState.value as? HomeUiState.Loaded ?: return
        val page = lastPage ?: return
        if (state.isLoadingMore || !state.hasMore) return

        _uiState.value = state.copy(isLoadingMore = true, loadMoreFailed = false)
        loadJob = viewModelScope.launch {
            try {
                val next = YouTube.liveStreamsAfter(page)
                lastPage = next
                _uiState.update { current ->
                    if (current !is HomeUiState.Loaded) return@update current
                    // Live rankings shift between requests, so a stream can come back on a later page.
                    val known = current.streams.mapTo(HashSet()) { it.url }
                    current.copy(
                        streams = current.streams + next.streams.filter { known.add(it.url) },
                        hasMore = next.hasNext,
                        isLoadingMore = false,
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load more live streams", e)
                _uiState.update { current ->
                    if (current is HomeUiState.Loaded) current.copy(isLoadingMore = false, loadMoreFailed = true) else current
                }
            }
        }
    }

    private companion object {
        const val TAG = "HomeViewModel"
    }
}
