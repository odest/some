package dev.odest.some.download

import android.media.MediaExtractor
import android.media.MediaFormat
import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.Download
import dev.odest.some.core.Saving
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Downloads a YouTube video into one file, as a download does. */
@RunWith(AndroidJUnit4::class)
class VideoDownloadTest {

    private val folder = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "video-download-test")
    private val parts = File(folder, "parts")

    @After
    fun deleteFiles() {
        folder.deleteRecursively()
    }

    @Test
    fun downloadsAvcVideoWithAacAudioAndResumes() = runBlocking {
        // "Me at the zoo": short, so it downloads quickly.
        startDownload("jNQXAC9IVRw", Saving.Video(1080)).use { download ->
            var reported = 0f
            download.fetchInto(parts) { reported = it }
            assertEquals(1f, reported, 0.001f)
            val whole = download.written("whole.mp4")
            assertEquals(listOf("audio/mp4a-latm", "video/avc"), whole.formats().map { it.getString(MediaFormat.KEY_MIME) }.sortedBy { it })
            whole.formats().forEach { assertEquals(19.0, it.getLong(MediaFormat.KEY_DURATION) / 1e6, 1.0) }

            // A download cut off halfway fetches only what is missing.
            val files = parts.listFiles().orEmpty().sortedBy { it.name }
            val (missing, kept) = files.withIndex().partition { it.index % 2 == 0 }
            missing.forEach { it.value.delete() }
            val times = kept.map { it.value.lastModified() }
            Thread.sleep(1_100)
            download.fetchInto(parts)
            assertEquals(files, parts.listFiles().orEmpty().sortedBy { it.name })
            assertEquals(times, kept.map { it.value.lastModified() })
            assertArrayEquals(whole.readBytes(), download.written("resumed.mp4").readBytes())
        }
    }

    @Test
    fun endsSoonWhenCancelled() = runBlocking {
        // Ten minutes long, so it can't be done before it is cancelled.
        startDownload("aqz-KE-bpKQ", Saving.Video(1080)).use { download ->
            val started = CompletableDeferred<Unit>()
            val fetching = launch(Dispatchers.Default) {
                download.fetchInto(parts) { if (it > 0) started.complete(Unit) }
            }
            started.await()
            val start = System.nanoTime()
            fetching.cancelAndJoin()
            val seconds = (System.nanoTime() - start) / 1e9
            // What is asked for right then is waited for, which can take seconds; the rest isn't.
            assertTrue("It went on for $seconds s", seconds < 10)
            assertTrue(download.fraction() < 0.5f)
        }
    }

    @Test
    fun savesTheQualityThatIsPicked() = runBlocking {
        // Twelve seconds long, and in up to 2160p.
        val video = VideoToDownload("w6uX9jamcwQ", title = null)
        val choices = downloadChoices(video, most = 1080)
        assertEquals(listOf(2160, 1440, 1080, 720, 480, 360, 240, 144), choices.qualities.map { it.lines })
        assertEquals(1080, choices.preselected.lines)
        startDownload(video.videoId, Saving.Video(144)).use { download ->
            download.fetchInto(parts)
            val file = download.written("small.mp4")
            val picture = file.formats().first { it.getString(MediaFormat.KEY_MIME) == "video/avc" }
            assertEquals(256, picture.getInteger(MediaFormat.KEY_WIDTH))
            // What was offered is what is saved, but for the headers.
            val offered = checkNotNull(choices.qualities.last().size)
            assertEquals(offered.toDouble(), file.length().toDouble(), offered * 0.05)
        }
    }

    private suspend fun Download.written(name: String): File {
        val file = File(folder, name)
        val mode = ParcelFileDescriptor.MODE_READ_WRITE or ParcelFileDescriptor.MODE_CREATE
        ParcelFileDescriptor.open(file, mode).use { writeTo(it, parts) }
        return file
    }

    private fun File.formats(): List<MediaFormat> {
        val extractor = MediaExtractor()
        extractor.setDataSource(path)
        return List(extractor.trackCount, extractor::getTrackFormat).also { extractor.release() }
    }
}
