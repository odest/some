package dev.odest.remedia.ui.search

import android.app.Application
import android.util.Log
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.remedia.search.SearchHistory
import dev.odest.remedia.youtube.SearchPage
import dev.odest.remedia.youtube.YouTube
import dev.odest.remedia.youtube.YouTubeVideo
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

sealed interface SearchUiState {
    /** Nothing searched yet. */
    data object Idle : SearchUiState
    data object Loading : SearchUiState
    data object Error : SearchUiState

    /**
     * @property hasMore Whether another page can be loaded.
     * @property isLoadingMore Whether the next page is being loaded.
     * @property loadMoreFailed Whether loading the next page failed; cleared on retry.
     */
    data class Loaded(
        val videos: List<YouTubeVideo>,
        val hasMore: Boolean,
        val isLoadingMore: Boolean = false,
        val loadMoreFailed: Boolean = false,
    ) : SearchUiState
}

/** Searches YouTube a page at a time and keeps the search history. */
class SearchViewModel(application: Application) : AndroidViewModel(application) {

    private val history = SearchHistory(application)

    /** The text in the search field; kept here so it survives leaving the tab. */
    val query = TextFieldState()

    val historyEntries: StateFlow<List<String>> =
        history.entries.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    private val _uiState = MutableStateFlow<SearchUiState>(SearchUiState.Idle)
    val uiState: StateFlow<SearchUiState> = _uiState.asStateFlow()

    private var lastQuery: String? = null
    private var lastPage: SearchPage? = null
    private var loadJob: Job? = null

    /** Searches for [text], replacing the results shown, and records it in the history. */
    fun search(text: String) {
        val query = text.trim().replace(Regex("\\s+"), " ")
        if (query.isEmpty()) return
        lastQuery = query
        viewModelScope.launch { history.add(query) }
        load()
    }

    /** Runs the last search again after an error. */
    fun retry() = load()

    /** Empties the field and drops the results, back to the history. */
    fun clear() {
        loadJob?.cancel()
        query.clearText()
        lastQuery = null
        lastPage = null
        _uiState.value = SearchUiState.Idle
    }

    fun removeFromHistory(entry: String) {
        viewModelScope.launch { history.remove(entry) }
    }

    private fun load() {
        val query = lastQuery ?: return
        loadJob?.cancel()
        _uiState.value = SearchUiState.Loading
        loadJob = viewModelScope.launch {
            _uiState.value = try {
                val page = YouTube.search(query)
                lastPage = page
                SearchUiState.Loaded(page.videos.distinctBy { it.url }, hasMore = page.hasNext)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't search for \"$query\"", e)
                SearchUiState.Error
            }
        }
    }

    /** Appends the next page, unless one is already loading or there is none. */
    fun loadMore() {
        val state = _uiState.value as? SearchUiState.Loaded ?: return
        val page = lastPage ?: return
        if (state.isLoadingMore || !state.hasMore) return

        _uiState.value = state.copy(isLoadingMore = true, loadMoreFailed = false)
        loadJob = viewModelScope.launch {
            try {
                val next = YouTube.searchAfter(page)
                lastPage = next
                _uiState.update { current ->
                    if (current !is SearchUiState.Loaded) return@update current
                    // Result pages can overlap.
                    val known = current.videos.mapTo(HashSet()) { it.url }
                    current.copy(
                        videos = current.videos + next.videos.filter { known.add(it.url) },
                        hasMore = next.hasNext,
                        isLoadingMore = false,
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load more results", e)
                _uiState.update { current ->
                    if (current is SearchUiState.Loaded) current.copy(isLoadingMore = false, loadMoreFailed = true) else current
                }
            }
        }
    }

    private companion object {
        const val TAG = "SearchViewModel"
    }
}
