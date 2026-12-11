package dev.odest.some.youtube

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertTrue
import org.junit.Test
import org.schabi.newpipe.extractor.playlist.PlaylistInfoItem

/** Checks the anonymous channel and playlist routes against YouTube, like YouTubeMusicTest. */
class ChannelBrowseTest {
    @Test
    fun channelTabsAndPlaylistHavePlayableVideos() = runBlocking {
        val channel = YouTube.channel("https://www.youtube.com/@IGN")
        assertTrue(channel.name.isNotBlank())
        val videosTab = channel.tabs.first { it.contentFilters.contains("videos") }
        val first = YouTube.channelItems(videosTab)
        val videos = YouTube.videos(first.items)
        assertTrue(videos.isNotEmpty())
        assertTrue(videos.all { it.channelUrl?.isNotBlank() == true })
        first.next?.let {
            val second = YouTube.channelItems(videosTab, it)
            assertTrue(YouTube.videos(second.items).any { video -> videos.none { old -> old.url == video.url } })
        }
        val shortsTab = channel.tabs.first { it.contentFilters.contains("shorts") }
        val shorts = YouTube.videos(YouTube.channelItems(shortsTab).items)
        assertTrue(shorts.isNotEmpty())
        val playlistsTab = channel.tabs.first { it.contentFilters.contains("playlists") }
        val playlists = YouTube.channelItems(playlistsTab).items.filterIsInstance<PlaylistInfoItem>()
        assertTrue(playlists.isNotEmpty())
        val playlist = YouTube.playlist(playlists.first().url)
        assertTrue(YouTube.videos(playlist.relatedItems).isNotEmpty())
    }
}
