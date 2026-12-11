package dev.odest.some.ui.home

import android.app.Application
import android.text.format.DateUtils
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.youtube.CachedAvatar
import dev.odest.some.youtube.CachedChannel
import dev.odest.some.youtube.CachedVideo
import dev.odest.some.youtube.FeedCache
import dev.odest.some.youtube.FeedVideo
import dev.odest.some.youtube.cachedChannel
import dev.odest.some.youtube.mergeFeeds
import dev.odest.some.youtube.outdatedAvatars
import dev.odest.some.youtube.outdatedChannels
import dev.odest.some.youtube.LiveStream
import dev.odest.some.youtube.LiveStreamsPage
import dev.odest.some.youtube.Subscriptions
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.withContext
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

/**
 * A subscribed channel as the subscriptions list shows it.
 *
 * @property avatarUrl The channel's picture, or null until it is fetched.
 * @property lastUploadAt When its newest video or Short was published, in epoch milliseconds, if known.
 */
data class FeedChannel(val id: String, val name: String, val avatarUrl: String?, val lastUploadAt: Long?) {
    /** The address of the channel's page. */
    val url: String get() = "https://www.youtube.com/channel/" + id
}

/** The newest videos of the imported subscriptions. */
sealed interface FeedUiState {
    /** No subscriptions are imported, so Home shows live streams instead. */
    data object Off : FeedUiState

    /** @property progress The share of channels fetched so far, or null before any is. */
    data class Loading(val progress: Float?) : FeedUiState
    data object Error : FeedUiState

    /**
     * @property videos The videos, newest first.
     * @property shorts The Shorts, newest first.
     * @property channels The subscribed channels, the one that uploaded last first.
     * @property isRefreshing Whether the channels are being fetched again.
     */
    data class Loaded(
        val videos: List<YouTubeVideo>,
        val shorts: List<YouTubeVideo>,
        val channels: List<FeedChannel> = emptyList(),
        val isRefreshing: Boolean = false,
    ) : FeedUiState
}

/**
 * Loads the videos for Home: the newest uploads of the imported subscriptions, kept on the device
 * between launches, or the streams
 * that are live on YouTube now, a page at a time, while nothing is imported.
 */
class HomeViewModel(application: Application) : AndroidViewModel(application) {

    private val subscriptions = Subscriptions(application)
    private val feedCache = FeedCache(application)

    private val _uiState = MutableStateFlow<HomeUiState>(HomeUiState.Loading)
    val uiState: StateFlow<HomeUiState> = _uiState.asStateFlow()

    // Loading until the imported subscriptions are read.
    private val _feed = MutableStateFlow<FeedUiState>(FeedUiState.Loading(progress = null))
    val feed: StateFlow<FeedUiState> = _feed.asStateFlow()

    private val _refreshFailures = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

    /** Emits when a refresh fails, while what was there before stays on screen. */
    val refreshFailures: SharedFlow<Unit> = _refreshFailures.asSharedFlow()

    /** The last loaded page, which knows where the next one starts. */
    private var lastPage: LiveStreamsPage? = null
    private var loadJob: Job? = null

    private var channelIds: List<String> = emptyList()
    private var channelNames: Map<String, String> = emptyMap()
    private var feedJob: Job? = null
    private var avatarJob: Job? = null

    /** The channels whose videos the feed shows. */
    private var shownChannels: Map<String, CachedChannel>? = null

    init {
        viewModelScope.launch {
            // A new import replaces the feed.
            subscriptions.channels
                .map { channels -> channels.associate { it.channelId to it.name } }
                .distinctUntilChanged()
                .collect { names ->
                    val ids = names.keys.toList()
                    channelNames = names
                    channelIds = ids
                    if (ids.isEmpty()) {
                        feedJob?.cancel()
                        avatarJob?.cancel()
                        _feed.value = FeedUiState.Off
                        // Live streams load only once they are what Home shows.
                        if (loadJob == null) load()
                    } else {
                        loadFeed()
                    }
                }
        }
    }

    /** Loads the videos again, keeping the ones shown until the new ones are in. */
    fun refreshVideos() {
        when {
            channelIds.isEmpty() -> refreshLive()
            // The feed is already being brought up to date.
            feedJob?.isActive == true -> return
            else -> loadFeed()
        }
    }

    /** Fetches the feed again after it failed. */
    fun retryFeed() = loadFeed()

    /** Unsubscribes from [channel]; its videos leave the feed. */
    fun unsubscribe(channel: FeedChannel) {
        viewModelScope.launch { subscriptions.remove(channel.id) }
    }

    /**
     * Shows the saved feed at once, then fetches the channels that are no longer fresh, a few at a
     * time, and saves them. Fresh channels aren't fetched, since YouTube would answer with the same
     * copy. A channel that fails keeps what was saved for it; only when nothing is saved and every
     * channel fails does the feed fail. Then [loadAvatars] fetches the pictures the channels lack.
     */
    private fun loadFeed() {
        val ids = channelIds
        if (ids.isEmpty()) return
        feedJob?.cancel()
        feedJob = viewModelScope.launch {
            // Channels no longer subscribed to drop out.
            val subscribed = ids.toSet()
            val saved = feedCache.read().filterKeys { it in subscribed }
            val outdated = outdatedChannels(ids, saved, System.currentTimeMillis())
            if (saved.isNotEmpty()) show(saved, isRefreshing = outdated.isNotEmpty()) else _feed.value = FeedUiState.Loading(progress = null)

            val channels = if (outdated.isEmpty()) saved else {
                val fetched = AtomicInteger()
                val permits = Semaphore(FEED_PARALLELISM)
                val fresh = coroutineScope {
                    outdated.map { id ->
                        async {
                            val videos = permits.withPermit { channelFeed(id) }
                            val progress = fetched.incrementAndGet().toFloat() / outdated.size
                            _feed.update { state -> if (state is FeedUiState.Loading) FeedUiState.Loading(progress) else state }
                            videos?.let { id to cachedChannel(it, System.currentTimeMillis()) }
                        }
                    }.awaitAll()
                }.filterNotNull().toMap()

                val merged = if (fresh.isEmpty()) saved else feedCache.update { current ->
                    val kept = current.filterKeys { it in subscribed }
                    // The feed has no picture, so the one kept, perhaps fetched meanwhile, stays.
                    kept + fresh.mapValues { (id, channel) -> channel.copy(avatar = kept[id]?.avatar) }
                }
                if (fresh.isEmpty() && saved.isNotEmpty()) _refreshFailures.tryEmit(Unit)
                if (merged.isEmpty()) _feed.value = FeedUiState.Error else show(merged, isRefreshing = false)
                merged
            }
            loadAvatars(channels)
        }
    }

    /**
     * Fetches the pictures of [channels] that are missing or old, which the feeds leave out, then
     * saves and shows them. The first time that is every channel, so it runs apart from the feed,
     * after the videos are on screen, and a refresh meanwhile isn't held up.
     */
    private fun loadAvatars(channels: Map<String, CachedChannel>) {
        if (avatarJob?.isActive == true) return
        val missing = outdatedAvatars(channels, System.currentTimeMillis())
        if (missing.isEmpty()) return
        avatarJob = viewModelScope.launch {
            val permits = Semaphore(FEED_PARALLELISM)
            val avatars = coroutineScope {
                missing.map { id -> async { permits.withPermit { channelAvatar(id) }?.let { id to it } } }.awaitAll()
            }.filterNotNull().toMap()
            if (avatars.isEmpty()) return@launch
            val subscribed = channelIds.toSet()
            val updated = feedCache.update { current ->
                current.filterKeys { it in subscribed }
                    .mapValues { (id, channel) -> avatars[id]?.let { channel.copy(avatar = it) } ?: channel }
            }
            // While a new import loads, its feed shows once it is in, with these pictures.
            val shown = _feed.value as? FeedUiState.Loaded ?: return@launch
            show(updated, isRefreshing = shown.isRefreshing)
        }
    }

    /**
     * Shows the videos of [channels]. Listing thousands of videos is slow, so it happens off the
     * main thread, and not at all when the channels are the ones already shown; on the main
     * thread it froze a pull to refresh for a second.
     */
    private suspend fun show(channels: Map<String, CachedChannel>, isRefreshing: Boolean) {
        val shown = _feed.value as? FeedUiState.Loaded
        val shownFrom = shownChannels
        val loaded = withContext(Dispatchers.Default) {
            if (shown != null && channels == shownFrom) shown else toFeed(channels)
        }
        shownChannels = channels
        _feed.value = loaded.copy(isRefreshing = isRefreshing)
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

    /** The channel's picture, or null if it couldn't be fetched. */
    private suspend fun channelAvatar(channelId: String): CachedAvatar? = try {
        CachedAvatar(YouTube.channelAvatarUrl(channelId), System.currentTimeMillis())
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't load the picture of $channelId", e)
        null
    }

    /**
     * The videos and Shorts of [channels] newest first. Videos say how long ago they were
     * published; Shorts, like on YouTube, don't.
     */
    private fun toFeed(channels: Map<String, CachedChannel>): FeedUiState.Loaded {
        val now = System.currentTimeMillis()
        // The videos don't say which channel they are from, so their pictures go by video.
        val avatars = HashMap<String, String>()
        val channelUrls = HashMap<String, String>()
        channels.forEach { (id, channel) ->
            channel.videos.forEach {
                channelUrls[it.url] = "https://www.youtube.com/channel/" + id
                channel.avatar?.url?.let { avatar -> avatars[it.url] = avatar }
            }
        }
        val (shorts, videos) = mergeFeeds(channels.values, now).partition { it.isShort }
        val subscribed = channelIds.map { id ->
            val channel = channels[id]
            FeedChannel(
                id = id,
                name = channelNames[id].orEmpty(),
                avatarUrl = channel?.avatar?.url,
                lastUploadAt = channel?.videos?.maxOfOrNull { it.publishedAt ?: Long.MIN_VALUE }?.takeIf { it != Long.MIN_VALUE },
            )
        }.sortedWith(compareByDescending(nullsFirst<Long>()) { it.lastUploadAt })
        return FeedUiState.Loaded(
            videos = videos.map { it.toYouTubeVideo(now, avatars[it.url], withUploaded = true).copy(channelUrl = channelUrls[it.url]) },
            shorts = shorts.map { it.toYouTubeVideo(now, avatars[it.url], withUploaded = false).copy(channelUrl = channelUrls[it.url]) },
            channels = subscribed,
        )
    }

    private fun CachedVideo.toYouTubeVideo(now: Long, avatarUrl: String?, withUploaded: Boolean) = YouTubeVideo(
        url = url,
        title = title,
        channelName = channelName,
        channelAvatarUrl = avatarUrl,
        thumbnailUrl = thumbnailUrl,
        isLive = false,
        durationSeconds = null,
        viewCount = viewCount,
        uploaded = publishedAt?.takeIf { withUploaded }?.let { published ->
            DateUtils.getRelativeTimeSpanString(published, now, DateUtils.MINUTE_IN_MILLIS).toString()
        },
    )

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
