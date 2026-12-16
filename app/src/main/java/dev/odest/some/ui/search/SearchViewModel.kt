package dev.odest.some.ui.search

import android.app.Application
import android.util.Log
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.search.SearchHistory
import dev.odest.some.youtube.MusicSearchItem
import dev.odest.some.youtube.MusicSearchKindPage
import dev.odest.some.youtube.MusicSearchSection
import dev.odest.some.youtube.SearchItem
import dev.odest.some.youtube.SearchKind
import dev.odest.some.youtube.SearchPage
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.mapLatest
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The results of one search on one service. */
sealed interface SearchResults<out T> {
    /** Nothing searched yet. */
    data object Idle : SearchResults<Nothing>
    data object Loading : SearchResults<Nothing>
    data object Error : SearchResults<Nothing>

    /**
     * @property hasMore Whether another page can be loaded.
     * @property isLoadingMore Whether the next page is being loaded.
     * @property loadMoreFailed Whether loading the next page failed; cleared on retry.
     */
    data class Loaded<T>(
        val items: List<T>,
        val hasMore: Boolean,
        val isLoadingMore: Boolean = false,
        val loadMoreFailed: Boolean = false,
    ) : SearchResults<T>
}

/**
 * Searches YouTube for videos, channels, and playlists and YouTube Music for songs and more, a page at a time, suggests searches
 * as they are typed, and keeps the history.
 */
class SearchViewModel(application: Application) : AndroidViewModel(application) {

    private val history = SearchHistory(application)

    /** The text in the search field; kept here so it survives leaving the tab. */
    val query = TextFieldState()

    val historyEntries: StateFlow<List<String>> =
        history.entries.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    /**
     * YouTube's suggestions for what is typed. They are fetched once typing pauses, and only while
     * someone is watching, which is while the search bar is expanded.
     */
    @OptIn(FlowPreview::class, ExperimentalCoroutinesApi::class)
    val suggestions: StateFlow<List<String>> = snapshotFlow { query.text.toString().trim() }
        // An emptied field clears them at once.
        .debounce { text -> if (text.isEmpty()) 0L else SUGGESTION_DELAY_MS }
        .distinctUntilChanged()
        .mapLatest { text -> if (text.isEmpty()) emptyList() else fetchSuggestions(text) }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    private suspend fun fetchSuggestions(text: String): List<String> = try {
        YouTube.searchSuggestions(text)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        // Suggestions are a convenience; the field still works without them.
        Log.w(TAG, "Couldn't get suggestions for \"$text\"", e)
        emptyList()
    }

    private val videoSearch = PagedSearch<SearchItem, SearchPage>(
        scope = viewModelScope,
        name = "YouTube",
        first = YouTube::searchAll,
        next = YouTube::searchAfter,
        items = SearchPage::items,
        hasNext = SearchPage::hasNext,
        key = SearchItem::url,
    )

    private val _videoFilter = MutableStateFlow<SearchKind?>(null)

    /** The kind the video results are narrowed to, or null for all of them mixed. */
    val videoFilter: StateFlow<SearchKind?> = _videoFilter.asStateFlow()

    private val filteredVideoSearch = PagedSearch<SearchItem, SearchPage>(
        scope = viewModelScope,
        name = "YouTube",
        first = { query -> YouTube.search(query, checkNotNull(_videoFilter.value)) },
        next = YouTube::searchAfter,
        items = SearchPage::items,
        hasNext = SearchPage::hasNext,
        key = SearchItem::url,
    )

    // The "All" search comes whole, so there is never a next page.
    private val musicSearch = PagedSearch<MusicSearchSection, List<MusicSearchSection>>(
        scope = viewModelScope,
        name = "YouTube Music",
        first = YouTubeMusic::searchAll,
        next = { it },
        items = { it },
        hasNext = { false },
        key = MusicSearchSection::key,
    )

    private val _musicFilter = MutableStateFlow<MusicSearchSection.Kind?>(null)

    /** The kind the music results are narrowed to, or null for all of them in sections. */
    val musicFilter: StateFlow<MusicSearchSection.Kind?> = _musicFilter.asStateFlow()

    /** The last search, which a filter picked later narrows. */
    private var lastQuery: String? = null

    private val filteredMusicSearch = PagedSearch<MusicSearchItem, MusicSearchKindPage>(
        scope = viewModelScope,
        name = "YouTube Music",
        first = { query -> YouTubeMusic.search(query, checkNotNull(_musicFilter.value)) },
        next = { page -> YouTubeMusic.searchAfter(page) },
        items = MusicSearchKindPage::items,
        hasNext = MusicSearchKindPage::hasNext,
        key = MusicSearchItem::key,
    )

    /** Videos, live streams, channels, and playlists on YouTube, mixed as YouTube orders them. */
    val videos: StateFlow<SearchResults<SearchItem>> = videoSearch.state

    /**
     * Songs, videos, albums, playlists, artists, and podcasts on YouTube Music, in the sections it
     * groups them into, as it orders them.
     */
    val music: StateFlow<SearchResults<MusicSearchSection>> = musicSearch.state

    /** The video results of the kind in [videoFilter], a page at a time; idle while there is none. */
    val filteredVideos: StateFlow<SearchResults<SearchItem>> = filteredVideoSearch.state

    /**
     * Narrows the video results to [kind], searching YouTube for that kind alone, or shows them
     * all again when it is null.
     */
    fun filterVideos(kind: SearchKind?) {
        if (kind == _videoFilter.value) return
        _videoFilter.value = kind
        val query = lastQuery
        if (kind == null || query == null) filteredVideoSearch.clear() else filteredVideoSearch.load(query)
    }

    fun retryFilteredVideos() = filteredVideoSearch.retry()

    fun loadMoreFilteredVideos() = filteredVideoSearch.loadMore()

    /** The music results of the kind in [musicFilter], a page at a time; idle while there is none. */
    val filteredMusic: StateFlow<SearchResults<MusicSearchItem>> = filteredMusicSearch.state

    /**
     * Narrows the music results to [kind], searching YouTube Music for that kind alone, or shows
     * them all again in sections when it is null.
     */
    fun filterMusic(kind: MusicSearchSection.Kind?) {
        if (kind == _musicFilter.value) return
        _musicFilter.value = kind
        val query = lastQuery
        if (kind == null || query == null) filteredMusicSearch.clear() else filteredMusicSearch.load(query)
    }

    fun retryFilteredMusic() = filteredMusicSearch.retry()

    fun loadMoreFilteredMusic() = filteredMusicSearch.loadMore()

    /** Searches both services for [text], replacing the results shown, and records it in the history. */
    fun search(text: String) {
        val query = text.trim().replace(Regex("\\s+"), " ")
        if (query.isEmpty()) return
        viewModelScope.launch { history.add(query) }
        lastQuery = query
        videoSearch.load(query)
        musicSearch.load(query)
        // A new search starts from all of them.
        _videoFilter.value = null
        filteredVideoSearch.clear()
        _musicFilter.value = null
        filteredMusicSearch.clear()
    }

    /** Runs the last search for videos again after an error. */
    fun retryVideos() = videoSearch.retry()

    /** Runs the last search for YouTube Music again after an error. */
    fun retryMusic() = musicSearch.retry()

    fun loadMoreVideos() = videoSearch.loadMore()

    /** Empties the field and drops the results, back to the history. */
    fun clear() {
        query.clearText()
        lastQuery = null
        videoSearch.clear()
        musicSearch.clear()
        _videoFilter.value = null
        filteredVideoSearch.clear()
        _musicFilter.value = null
        filteredMusicSearch.clear()
    }

    fun removeFromHistory(entry: String) {
        viewModelScope.launch { history.remove(entry) }
    }

    private companion object {
        const val TAG = "SearchViewModel"

        /** How long typing must pause before suggestions are fetched. */
        const val SUGGESTION_DELAY_MS = 250L
    }
}

/**
 * One service's results for the current search, a page of type [P] at a time.
 *
 * @param key Tells items apart, since result pages can overlap.
 */
private class PagedSearch<T, P>(
    private val scope: CoroutineScope,
    private val name: String,
    private val first: suspend (String) -> P,
    private val next: suspend (P) -> P,
    private val items: (P) -> List<T>,
    private val hasNext: (P) -> Boolean,
    private val key: (T) -> String,
) {
    private val _state = MutableStateFlow<SearchResults<T>>(SearchResults.Idle)
    val state: StateFlow<SearchResults<T>> = _state.asStateFlow()

    private var query: String? = null

    /** The last loaded page, which knows where the next one starts. */
    private var lastPage: P? = null
    private var job: Job? = null

    /** Searches for [query], replacing the results. */
    fun load(query: String) {
        this.query = query
        job?.cancel()
        _state.value = SearchResults.Loading
        job = scope.launch {
            _state.value = try {
                val page = first(query)
                lastPage = page
                SearchResults.Loaded(items(page).distinctBy(key), hasMore = hasNext(page))
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't search $name for \"$query\"", e)
                SearchResults.Error
            }
        }
    }

    fun retry() {
        query?.let(::load)
    }

    fun clear() {
        job?.cancel()
        query = null
        lastPage = null
        _state.value = SearchResults.Idle
    }

    /** Appends the next page, unless one is already loading or there is none. */
    fun loadMore() {
        val loaded = _state.value as? SearchResults.Loaded ?: return
        val page = lastPage ?: return
        if (loaded.isLoadingMore || !loaded.hasMore) return

        _state.value = loaded.copy(isLoadingMore = true, loadMoreFailed = false)
        job = scope.launch {
            try {
                val nextPage = next(page)
                lastPage = nextPage
                _state.update { current ->
                    if (current !is SearchResults.Loaded) return@update current
                    val known = current.items.mapTo(HashSet(), key)
                    current.copy(
                        items = current.items + items(nextPage).filter { known.add(key(it)) },
                        hasMore = hasNext(nextPage),
                        isLoadingMore = false,
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't load more $name", e)
                _state.update { current ->
                    if (current is SearchResults.Loaded) current.copy(isLoadingMore = false, loadMoreFailed = true) else current
                }
            }
        }
    }

    private companion object {
        const val TAG = "SearchViewModel"
    }
}
