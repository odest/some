package dev.odest.some.youtube

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException
import java.util.concurrent.TimeUnit

/** A video or Short of a channel's feed as kept on the device. */
@Serializable
data class CachedVideo(
    val url: String,
    val title: String,
    val channelName: String?,
    val thumbnailUrl: String?,
    val viewCount: Long?,
    /** When it was published, in epoch milliseconds, if known. */
    val publishedAt: Long?,
    val isShort: Boolean,
)

/**
 * A channel's picture as last fetched.
 *
 * @property url Null if the channel has none.
 * @property fetchedAt When it was fetched, in epoch milliseconds.
 */
@Serializable
data class CachedAvatar(val url: String?, val fetchedAt: Long)

/**
 * A channel's feed as last fetched.
 *
 * @property fetchedAt When it was fetched, in epoch milliseconds.
 * @property avatar The channel's picture, which the feed leaves out, so it is fetched on its own;
 * null until it is.
 */
@Serializable
data class CachedChannel(val fetchedAt: Long, val videos: List<CachedVideo>, val avatar: CachedAvatar? = null)

/**
 * How long a fetched feed stays fresh. YouTube serves the feeds with `max-age=900`, so fetching
 * one again sooner would only bring back the same copy.
 */
val FEED_FRESH_MILLIS = TimeUnit.MINUTES.toMillis(15)

/**
 * How long a channel's picture is kept before it is fetched again. Channels rarely change it, and
 * fetching all of them takes a request per channel.
 */
val AVATAR_FRESH_MILLIS = TimeUnit.DAYS.toMillis(30)

/** Videos older than this drop out of the feed, as in NewPipe, which keeps 13 weeks. */
val FEED_MAX_AGE_MILLIS = TimeUnit.DAYS.toMillis(13 * 7)

/** The channels of [channelIds] whose feed is missing from [cached] or no longer fresh at [now]. */
fun outdatedChannels(channelIds: List<String>, cached: Map<String, CachedChannel>, now: Long): List<String> =
    channelIds.filter { id ->
        val fetchedAt = cached[id]?.fetchedAt ?: return@filter true
        now - fetchedAt !in 0 until FEED_FRESH_MILLIS
    }

/** The channels of [cached] whose picture is missing or no longer fresh at [now]. */
fun outdatedAvatars(cached: Map<String, CachedChannel>, now: Long): List<String> =
    cached.filterValues { channel ->
        val fetchedAt = channel.avatar?.fetchedAt ?: return@filterValues true
        now - fetchedAt !in 0 until AVATAR_FRESH_MILLIS
    }.keys.toList()

/** The videos of [channels] newest first, without repeats or videos too old to show at [now]. */
fun mergeFeeds(channels: Collection<CachedChannel>, now: Long): List<CachedVideo> =
    channels.asSequence()
        .flatMap { it.videos }
        .filter { video -> video.publishedAt == null || now - video.publishedAt < FEED_MAX_AGE_MILLIS }
        .distinctBy { it.url }
        .sortedWith(compareByDescending(nullsFirst()) { it.publishedAt })
        .toList()

/** [videos] as kept on the device, fetched at [now], without those too old to show. */
fun cachedChannel(videos: List<FeedVideo>, now: Long): CachedChannel = CachedChannel(
    fetchedAt = now,
    videos = videos.map { feedVideo ->
        val video = feedVideo.video
        CachedVideo(
            url = video.url,
            title = video.title,
            channelName = video.channelName,
            thumbnailUrl = video.thumbnailUrl,
            viewCount = video.viewCount,
            publishedAt = feedVideo.publishedAt?.toEpochMilli(),
            isShort = feedVideo.isShort,
        )
    }.filter { it.publishedAt == null || now - it.publishedAt < FEED_MAX_AGE_MILLIS },
)

/**
 * The subscriptions' feeds as last fetched, by channel ID, kept in the app's cache directory so
 * Home can show them at once and fetch only the channels that are no longer fresh. The system
 * may clear the cache; then every channel is fetched again. Every instance shares one copy, so
 * clearing it in Settings reaches Home.
 */
class FeedCache(context: Context) {

    private val cacheDir = context.applicationContext.cacheDir
    private val file = AtomicFile(File(cacheDir, FILE_NAME))

    suspend fun read(): Map<String, CachedChannel> = lock.withLock {
        memory ?: withContext(Dispatchers.IO) { load() }.also { memory = it }
    }

    /**
     * Puts what [transform] makes of what is kept in its place, and returns it. Nothing else is
     * written in between, so the feeds and the channels' pictures, fetched apart, don't undo each
     * other.
     */
    suspend fun update(transform: (Map<String, CachedChannel>) -> Map<String, CachedChannel>) = lock.withLock {
        val current = memory ?: withContext(Dispatchers.IO) { load() }
        val channels = transform(current)
        memory = channels
        withContext(Dispatchers.IO) {
            val stream = file.startWrite()
            try {
                stream.write(json.encodeToString(channels).toByteArray())
                file.finishWrite(stream)
            } catch (e: IOException) {
                file.failWrite(stream)
                Log.w(TAG, "Couldn't save the feed", e)
            }
        }
        channels
    }

    /** Drops what is kept, so every channel is fetched again on the next refresh. */
    suspend fun clear() = lock.withLock {
        memory = emptyMap()
        withContext(Dispatchers.IO) { file.delete() }
    }

    private fun load(): Map<String, CachedChannel> = if (!file.baseFile.exists()) {
        // A feed saved by an earlier version, without Shorts, is fetched again in full.
        LEGACY_FILE_NAMES.forEach { File(cacheDir, it).delete() }
        emptyMap()
    } else try {
        json.decodeFromString(file.readFully().decodeToString())
    } catch (e: IOException) {
        Log.w(TAG, "Couldn't read the saved feed", e)
        emptyMap()
    } catch (e: SerializationException) {
        Log.w(TAG, "Couldn't read the saved feed", e)
        emptyMap()
    }

    private companion object {
        const val TAG = "FeedCache"
        const val FILE_NAME = "feed-2.json"
        val LEGACY_FILE_NAMES = listOf("feed.json")
        val json = Json { ignoreUnknownKeys = true }
        val lock = Mutex()

        /** What was last read or written, so the file is read only once. */
        var memory: Map<String, CachedChannel>? = null
    }
}
