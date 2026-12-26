package dev.odest.some.download

import android.media.MediaMetadataRetriever
import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.Saving
import dev.odest.some.youtube.MusicShelf
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale

/** Downloads a song from YouTube Music and tags it, as a download does. */
@RunWith(AndroidJUnit4::class)
class SongDownloadTest {

    private val folder = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "song-download-test")

    /** Not every region has a shelf of songs. */
    @Before
    fun askForTheUnitedStates() = Locale.setDefault(Locale.US)

    @After
    fun deleteFiles() {
        folder.deleteRecursively()
    }

    @Test
    fun downloadsTaggedM4a() = runBlocking {
        // A song that is surely on YouTube Music today, so no real name is written here.
        val track = YouTubeMusic.explore().filterIsInstance<MusicShelf.Songs>().first().tracks.first()
        val parts = File(folder, "parts").apply { mkdirs() }
        val audio = File(folder, "song.m4a")
        startDownload(track.videoId, Saving.Sound).use { download ->
            download.fetchInto(parts)
            val mode = ParcelFileDescriptor.MODE_READ_WRITE or ParcelFileDescriptor.MODE_CREATE
            ParcelFileDescriptor.open(audio, mode).use { download.writeTo(it, parts) }
        }
        val cover = fetchBytes(checkNotNull(track.artworkUrl))
        val tagged = File(folder, "tagged.m4a")
        tagged.outputStream().buffered().use {
            writeTagged(audio, it, SongTags(track.title, track.artists, track.album ?: track.title, cover))
        }

        assertNull(audio.tag(MediaMetadataRetriever.METADATA_KEY_TITLE))
        assertEquals(track.title, tagged.tag(MediaMetadataRetriever.METADATA_KEY_TITLE))
        assertEquals(track.artists, tagged.tag(MediaMetadataRetriever.METADATA_KEY_ARTIST))
        assertEquals(track.album ?: track.title, tagged.tag(MediaMetadataRetriever.METADATA_KEY_ALBUM))
        assertEquals("audio/mp4", tagged.tag(MediaMetadataRetriever.METADATA_KEY_MIMETYPE))
        val seconds = checkNotNull(tagged.tag(MediaMetadataRetriever.METADATA_KEY_DURATION)).toLong() / 1000
        track.durationSeconds?.let { assertTrue("$seconds s instead of $it s", seconds in it - 2..it + 2) }
        assertArrayEquals(cover, tagged.read { embeddedPicture })
        // The media is the same, wherever it moved.
        assertNotEquals(0, audio.mediaBytes().size)
        assertArrayEquals(audio.mediaBytes(), tagged.mediaBytes())
    }

    private fun File.tag(key: Int): String? = read { extractMetadata(key) }

    private fun <T> File.read(what: MediaMetadataRetriever.() -> T): T {
        val retriever = MediaMetadataRetriever()
        retriever.setDataSource(path)
        return retriever.what().also { retriever.release() }
    }

    /** What the file's "mdat" box holds. */
    private fun File.mediaBytes(): ByteArray {
        val bytes = readBytes()
        val buffer = ByteBuffer.wrap(bytes)
        var at = 0
        while (at + 8 <= bytes.size) {
            var size = buffer.getInt(at).toLong() and 0xffffffffL
            if (size == 1L) size = buffer.getLong(at + 8)
            if (String(bytes, at + 4, 4, Charsets.ISO_8859_1) == "mdat") return bytes.copyOfRange(at + 8, (at + size).toInt())
            at += size.toInt()
        }
        error("No media in $this")
    }
}
