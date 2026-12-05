package dev.odest.remedia.download

import dev.odest.remedia.youtube.YouTubeMusic
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Downloads a song from YouTube Music and tags it, as a download does on the device. */
class SongDownloadTest {

    @Test
    fun downloadsTaggedM4a() = runBlocking {
        val track = YouTubeMusic.search("tarkan şımarık").tracks.first()
        println(track)
        val stream = YouTubeMusic.m4aStream(track.videoId)
        assertEquals("audio/mp4", stream.mimeType?.substringBefore(';'))

        val audio = File.createTempFile("song", ".m4a").apply { deleteOnExit() }
        stream.toRemoteFile().downloadTo(audio)
        val cover = fetchBytes(checkNotNull(track.artworkUrl))
        val tagged = File(System.getProperty("java.io.tmpdir"), "remedia-tagged.m4a")
        tagged.outputStream().buffered().use {
            writeTagged(audio, it, SongTags(track.title, track.artists, track.album ?: track.title, cover))
        }
        println("tagged: $tagged (${audio.length()} -> ${tagged.length()} bytes)")

        val bytes = tagged.readBytes()
        val text = bytes.toString(Charsets.ISO_8859_1)
        assertTrue("No title tag", text.contains("©nam"))
        assertTrue("No cover tag", text.contains("covr"))
        // Everything behind the movie box is the same media, only moved.
        val original = audio.readBytes()
        val tail = original.size - original.indexOfBox("sidx")
        assertArrayEquals(
            original.copyOfRange(original.size - tail, original.size),
            bytes.copyOfRange(bytes.size - tail, bytes.size),
        )
    }

    private fun ByteArray.indexOfBox(type: String): Int =
        toString(Charsets.ISO_8859_1).indexOf(type) - 4
}
