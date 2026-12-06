package dev.odest.remedia.ui.home

import android.app.Application
import android.text.format.DateUtils
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.remedia.youtube.FeedVideo
import dev.odest.remedia.youtube.LiveStream
import dev.odest.remedia.youtube.LiveStreamsPage
import dev.odest.remedia.youtube.MusicTrack
import dev.odest.remedia.youtube.Subscriptions
import dev.odest.remedia.youtube.YouTube
import dev.odest.remedia.youtube.YouTubeMusic
import dev.odest.remedia.youtube.YouTubeVideo
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import java.util.concurrent.atomic.AtomicInteger

sealed interface HomeUiState {
    data object Loading : HomeUiState
    data object Error : HomeUiState

    /**
     * @property hasMore Whether another page can be loaded.
     * @property isLoadingMore Whether the next page is being loaded.
     * @property loadMoreFailed Whether loading the next page failed; cleared on retry.
     * @property isRefreshing Whether the streams are being loaded again from the first page.
     */
    data class Loaded(
        val streams: List<LiveStream>,
        val hasMore: Boolean,
        val isLoadingMore: Boolean = false,
        val loadMoreFailed: Boolean = false,
        val isRefreshing: Boolean = false,
    ) : HomeUiState
}

/** The newest videos of the imported subscriptions. */
sealed interface FeedUiState {
    /** No subscriptions are imported, so Home shows live streams instead. */
    data object Off : FeedUiState

    /** @property progress The share of channels fetched so far, or null before any is. */
    data class Loading(val progress: Float?) : FeedUiState
    data object Error : FeedUiState

    /** @property isRefreshing Whether the channels are being fetched again. */
    data class Loaded(val videos: List<YouTubeVideo>, val isRefreshing: Boolean = false) : FeedUiState
}

sealed interface TrendingMusicUiState {
    data object Loading : TrendingMusicUiState
    data object Error : TrendingMusicUiState
    data class Loaded(val songs: List<MusicTrack>) : TrendingMusicUiState
}

/**
 * Loads the videos for Home: the newest uploads of the imported subscriptions, or the streams
 * that are live on YouTube now, a page at a time, while nothing is imported. Also loads YouTube
 * Music's trending songs.
 */
class HomeViewModel(application: Application) : AndroidViewModel(application) {

    private val subscriptions = Subscriptions(application)

    private val _uiState = MutableStateFlow<HomeUiState>(HomeUiState.Loading)
    val uiState: StateFlow<HomeUiState> = _uiState.asStateFlow()

    // Loading until the imported subscriptions are read.
    private val _feed = MutableStateFlow<FeedUiState>(FeedUiState.Loading(progress = null))
    val feed: StateFlow<FeedUiState> = _feed.asStateFlow()

    private val _music = MutableStateFlow<TrendingMusicUiState>(TrendingMusicUiState.Loading)
    val music: StateFlow<TrendingMusicUiState> = _music.asStateFlow()
    private var musicJob: Job? = null

    private val _refreshFailures = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

    /** Emits when a refresh fails, while what was there before stays on screen. */
    val refreshFailures: SharedFlow<Unit> = _refreshFailures.asSharedFlow()

    /** The last loaded page, which knows where the next one starts. */
    private var lastPage: LiveStreamsPage? = null
    private var loadJob: Job? = null

    private var channelIds: List<String> = emptyList()
    private var feedJob: Job? = null

    init {
        viewModelScope.launch {
            // A new import replaces the feed.
            subscriptions.channels
                .map { channels -> channels.map { it.channelId } }
                .distinctUntilChanged()
                .collect { ids ->
                    channelIds = ids
                    if (ids.isEmpty()) {
                        feedJob?.cancel()
                        _feed.value = FeedUiState.Off
                        // Live streams load only once they are what Home shows.
                        if (loadJob == null) load()
                    } else {
                        loadFeed(refresh = false)
                    }
                }
        }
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

    /** Loads the videos again, keeping the ones shown until the new ones are in. */
    fun refreshVideos() {
        if (channelIds.isNotEmpty()) loadFeed(refresh = true) else refreshLive()
    }

    /** Fetches the feed again after it failed. */
    fun retryFeed() = loadFeed(refresh = false)

    /**
     * Fetches every subscribed channel's feed, a few at a time, and merges them newest first. A
     * channel that fails is left out; only when all fail does the feed fail.
     *
     * @param refresh Whether to keep the videos shown while fetching, rather than show progress.
     */
    private fun loadFeed(refresh: Boolean) {
        val ids = channelIds
        if (ids.isEmpty()) return
        feedJob?.cancel()
        val shown = _feed.value as? FeedUiState.Loaded
        _feed.value = if (refresh && shown != null) shown.copy(isRefreshing = true) else FeedUiState.Loading(progress = null)
        feedJob = viewModelScope.launch {
            val fetched = AtomicInteger()
            val permits = Semaphore(FEED_PARALLELISM)
            val feeds = coroutineScope {
                ids.map { id ->
                    async {
                        permits.withPermit { channelFeed(id) }.also {
                            val progress = fetched.incrementAndGet().toFloat() / ids.size
                            _feed.update { state -> if (state is FeedUiState.Loading) FeedUiState.Loading(progress) else state }
                        }
                    }
                }.awaitAll()
            }.filterNotNull()

            _feed.value = when {
                feeds.isNotEmpty() -> FeedUiState.Loaded(merge(feeds.flatten()))
                refresh && shown != null -> {
                    _refreshFailures.tryEmit(Unit)
                    shown
                }
                else -> FeedUiState.Error
            }
        }
    }

    /** The channel's feed, or null if it couldn't be fetched. */
    private suspend fun channelFeed(channelId: String): List<FeedVideo>? = try {
        YouTube.channelFeed(channelId)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't load the feed of $channelId", e)
        null
    }

    /** The videos newest first, each with how long ago it was published. */
    private fun merge(videos: List<FeedVideo>): List<YouTubeVideo> {
        val now = System.currentTimeMillis()
        return videos
            .distinctBy { it.video.url }
            .sortedWith(compareByDescending(nullsFirst()) { it.publishedAt })
            .map { feedVideo ->
                val published = feedVideo.publishedAt ?: return@map feedVideo.video
                feedVideo.video.copy(
                    uploaded = DateUtils.getRelativeTimeSpanString(
                        published.toEpochMilli(),
                        now,
                        DateUtils.MINUTE_IN_MILLIS,
                    ).toString(),
                )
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

    /** Loads the first page again, keeping the streams shown until it is in. */
    private fun refreshLive() {
        val shown = _uiState.value as? HomeUiState.Loaded ?: return load()
        loadJob?.cancel()
        _uiState.value = shown.copy(isRefreshing = true, isLoadingMore = false, loadMoreFailed = false)
        loadJob = viewModelScope.launch {
            _uiState.value = try {
                val page = YouTube.liveStreams()
                lastPage = page
                HomeUiState.Loaded(page.streams.distinctBy { it.url }, hasMore = page.hasNext)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't refresh live streams", e)
                _refreshFailures.tryEmit(Unit)
                shown
            }
        }
    }

    /** Appends the next page, unless one is already loading or there is none. */
    fun loadMore() {
        val state = _uiState.value as? HomeUiState.Loaded ?: return
        val page = lastPage ?: return
        if (state.isLoadingMore || state.isRefreshing || !state.hasMore) return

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

        /** How many channel feeds are fetched at once. */
        const val FEED_PARALLELISM = 8
    }
}
