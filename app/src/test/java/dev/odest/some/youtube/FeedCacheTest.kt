package dev.odest.some.youtube

import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.concurrent.TimeUnit

class FeedCacheTest {

    private val now = TimeUnit.DAYS.toMillis(1_000)

    private fun video(id: String, publishedAt: Long?) = CachedVideo(
        url = "https://www.youtube.com/watch?v=$id",
        title = id,
        channelName = null,
        thumbnailUrl = null,
        viewCount = null,
        publishedAt = publishedAt,
        isShort = false,
    )

    @Test
    fun missingAndStaleChannelsAreOutdated() {
        val cached = mapOf(
            "fresh" to CachedChannel(now - TimeUnit.MINUTES.toMillis(5), emptyList()),
            "stale" to CachedChannel(now - TimeUnit.MINUTES.toMillis(20), emptyList()),
            // A clock set back makes a fetch look like it happened later; it is fetched again.
            "future" to CachedChannel(now + TimeUnit.MINUTES.toMillis(5), emptyList()),
        )
        assertEquals(
            listOf("stale", "future", "missing"),
            outdatedChannels(listOf("fresh", "stale", "future", "missing"), cached, now),
        )
    }

    @Test
    fun missingAndOldAvatarsAreOutdated() {
        val day = TimeUnit.DAYS.toMillis(1)
        val cached = mapOf(
            "fresh" to CachedChannel(now, emptyList(), CachedAvatar("https://example.com/a.jpg", now - day)),
            // A channel without a picture isn't asked again until its answer is old.
            "none" to CachedChannel(now, emptyList(), CachedAvatar(null, now - day)),
            "old" to CachedChannel(now, emptyList(), CachedAvatar("https://example.com/b.jpg", now - AVATAR_FRESH_MILLIS - day)),
            "missing" to CachedChannel(now, emptyList()),
        )
        assertEquals(listOf("old", "missing"), outdatedAvatars(cached, now))
    }

    @Test
    fun mergesNewestFirstWithoutRepeatsOrOldVideos() {
        val hour = TimeUnit.HOURS.toMillis(1)
        val channels = listOf(
            CachedChannel(now, listOf(video("a", now - 3 * hour), video("old", now - FEED_MAX_AGE_MILLIS - hour))),
            CachedChannel(now, listOf(video("b", now - hour), video("undated", null), video("a", now - 3 * hour))),
        )
        assertEquals(
            listOf("b", "a", "undated"),
            mergeFeeds(channels, now).map { it.title },
        )
    }
}
