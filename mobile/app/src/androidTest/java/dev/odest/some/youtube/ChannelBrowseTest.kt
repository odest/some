package dev.odest.some.youtube

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.odest.some.core.ChannelTab
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Checks the anonymous channel and playlist routes against YouTube. */
@RunWith(AndroidJUnit4::class)
class ChannelBrowseTest {
    @Test
    fun channelTabsAndPlaylistHavePlayableVideos() = runBlocking {
        val channel = YouTube.channel("https://www.youtube.com/@IGN")
        assertTrue(channel.name.isNotBlank())
        assertTrue(ChannelTab.VIDEOS in channel.tabs)
        val first = YouTube.channelItems(channel, ChannelTab.VIDEOS)
        val videos = YouTube.videos(first.items)
        assertTrue(videos.isNotEmpty())
        assertTrue(videos.all { it.channelUrl?.isNotBlank() == true })
        first.next?.let {
            val second = YouTube.channelItems(channel, ChannelTab.VIDEOS, it)
            assertTrue(YouTube.videos(second.items).any { video -> videos.none { old -> old.url == video.url } })
        }
        val shorts = YouTube.videos(YouTube.channelItems(channel, ChannelTab.SHORTS).items)
        assertTrue(shorts.isNotEmpty())
        val playlists = YouTube.channelItems(channel, ChannelTab.PLAYLISTS).items.filterIsInstance<SearchItem.Playlist>()
        assertTrue(playlists.isNotEmpty())
        val playlist = YouTube.playlist(playlists.first().url)
        assertTrue(YouTube.videos(playlist.videos.items).isNotEmpty())
    }

    @Test
    fun aMixGoesOnFromItsAddress() = runBlocking {
        val mix = YouTube.playlist("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ")
        assertEquals("YouTube", mix.channelName)
        val known = mix.videos.items.map { it.url }
        val more = YouTube.playlistAfter(checkNotNull(mix.videos.next)).items
        assertTrue(more.any { it.url !in known })
    }
}
