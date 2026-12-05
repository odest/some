package dev.odest.remedia.youtube

import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import okhttp3.Request
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Talks to YouTube Music over the network, to check that InnerTubeX works from this app. */
class YouTubeMusicTest {

    @Test
    fun trendingSongsHavePlayableAudio() = runBlocking {
        val songs = YouTubeMusic.trending()
        songs.forEach(::println)
        assertTrue("No trending songs", songs.isNotEmpty())

        val stream = YouTubeMusic.audioStream(songs.first().videoId)
        println("client=${stream.clientName} mime=${stream.mimeType} boundedRange=${stream.requireBoundedRange} expires=${stream.expiresAtMs}")

        val request = Request.Builder()
            .url(stream.url)
            .apply { stream.headers.forEach { (name, value) -> header(name, value) } }
            .header("Range", "bytes=0-65535")
            .build()
        OkHttpClient().newCall(request).execute().use { response ->
            assertTrue("Audio request answered HTTP ${response.code}", response.isSuccessful)
            assertTrue("Audio response was empty", response.body.bytes().isNotEmpty())
        }
    }

    @Test
    fun searchFindsSongsAcrossPages() = runBlocking {
        val first = YouTubeMusic.search("tarkan")
        first.tracks.forEach(::println)
        assertTrue("No songs found", first.tracks.isNotEmpty())
        assertTrue("Songs have no duration", first.tracks.all { it.durationSeconds != null })
        assertTrue("No next page", first.hasNext)

        val second = YouTubeMusic.searchAfter(first)
        println("page 2: ${second.tracks.size} songs, more=${second.hasNext}")
        assertTrue("Second page is empty", second.tracks.isNotEmpty())
    }

    @Test
    fun findsSongByVideoId() = runBlocking {
        val found = YouTubeMusic.search("tarkan şımarık").tracks.first()
        val track = YouTubeMusic.track(found.videoId)
        println(track)
        assertEquals(found.videoId, track.videoId)
        assertEquals(found.title, track.title)
        assertTrue("No artists", track.artists != null)
    }

    @Test
    fun radioContinues() = runBlocking {
        val seed = YouTubeMusic.search("tarkan şımarık").tracks.first()
        val first = YouTubeMusic.radio(seed.videoId)
        println("radio for ${seed.title}:")
        first.tracks.forEach(::println)
        assertTrue("Radio is empty", first.tracks.isNotEmpty())
        assertTrue("Radio plays its own song again", first.tracks.none { it.videoId == seed.videoId })
        assertTrue("Radio has no next page", first.hasNext)

        val second = YouTubeMusic.radioAfter(first)
        println("radio page 2: ${second.tracks.size} songs, more=${second.hasNext}")
        assertTrue("Radio's second page is empty", second.tracks.isNotEmpty())
    }
}
