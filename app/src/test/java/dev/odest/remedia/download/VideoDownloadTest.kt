package dev.odest.remedia.download

import dev.odest.remedia.youtube.YouTube
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.RandomAccessFile

/** Picks and downloads a YouTube video's streams, as a download does on the device before muxing. */
class VideoDownloadTest {

    @Test
    fun picksAvcVideoUpTo1080pAndM4aAudio() = runBlocking {
        val download = YouTube.videoDownload("https://www.youtube.com/watch?v=aqz-KE-bpKQ")
        println("${download.title}: ${download.parts.map { it.itag }}")
        assertEquals(2, download.parts.size)
        // 1080p60 or 1080p H.264, then the original M4A audio.
        assertTrue(download.parts[0].itag in setOf(299, 137))
        assertEquals(140, download.parts[1].itag)
    }

    @Test
    fun downloadsAndResumesParts() = runBlocking {
        // "Me at the zoo": short, so both parts download quickly.
        val download = YouTube.videoDownload("https://www.youtube.com/watch?v=jNQXAC9IVRw")
        for (part in download.parts) {
            val file = File.createTempFile("part-${part.itag}", ".part").apply { deleteOnExit() }
            val remote = RemoteFile(part.url, part.headers, chunkBytes = 256L * 1024)
            var reportedTotal = 0L
            remote.downloadTo(file) { _, total -> reportedTotal = total }
            assertTrue(file.length() > 0)
            assertEquals(reportedTotal, file.length())
            val whole = file.readBytes()

            // A download cut off halfway carries on from where it stopped.
            RandomAccessFile(file, "rw").use { it.setLength(whole.size / 2L) }
            remote.downloadTo(file)
            assertArrayEquals(whole, file.readBytes())

            // A finished one has nothing left to fetch.
            remote.downloadTo(file)
            assertEquals(whole.size.toLong(), file.length())
            println("itag ${part.itag}: ${whole.size} bytes")
        }
    }
}
