package dev.odest.some.media

import android.content.ContentUris
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import android.provider.MediaStore
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.MediaKeep
import dev.odest.some.core.MediaWork
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.last
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Makes new files of the core's test films, in the device's own Movies and Music. */
@RunWith(AndroidJUnit4::class)
class MediaToolsTest {

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val folder = File(context.cacheDir, "media-tools-test").apply { mkdirs() }

    @After
    fun deleteFiles() {
        folder.deleteRecursively()
        saved().forEach { context.contentResolver.delete(it, null, null) }
    }

    /** What the app has saved for this test, also what isn't finished. */
    @Suppress("DEPRECATION")
    private fun saved(): List<Uri> = listOf(
        MediaStore.Video.Media.EXTERNAL_CONTENT_URI,
        MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
    ).flatMap { collection ->
        val named = "${MediaStore.MediaColumns.DISPLAY_NAME} LIKE '%$NAME%'"
        context.contentResolver.query(
            MediaStore.setIncludePending(collection), arrayOf(MediaStore.MediaColumns._ID), named, null, null,
        )!!.use { cursor ->
            generateSequence { if (cursor.moveToNext()) ContentUris.withAppendedId(collection, cursor.getLong(0)) else null }.toList()
        }
    }

    /** One of the core's test files. */
    private fun film(name: String): Uri {
        val copy = File(folder, name)
        instrumentation.context.assets.open(name).use { film -> copy.outputStream().use(film::copyTo) }
        return Uri.fromFile(copy)
    }

    private fun make(film: Uri, tool: MediaTool, keep: MediaKeep, part: Span? = null, work: MediaWork = MediaWork()): NewMedia =
        runBlocking { openMedia(context, film, tool).use { it.make(context, keep, part, NAME, work) } }

    /** The kinds of the tracks of the file at [uri], and its length in seconds as the system reads them. */
    private fun read(uri: Uri): Pair<List<String>, Double> {
        val extractor = MediaExtractor()
        try {
            extractor.setDataSource(context, uri, null)
            val formats = (0 until extractor.trackCount).map(extractor::getTrackFormat)
            val kinds = formats.map { it.getString(MediaFormat.KEY_MIME)!!.substringBefore('/') }.filter { it == "video" || it == "audio" }
            return kinds to formats.filter { it.containsKey(MediaFormat.KEY_DURATION) }.maxOf { it.getLong(MediaFormat.KEY_DURATION) } / 1e6
        } finally {
            extractor.release()
        }
    }

    private fun troubleWith(uri: Uri, tool: MediaTool): MediaTrouble? =
        (runCatching { runBlocking { openMedia(context, uri, tool).close() } }.exceptionOrNull() as MediaTroubleException?)?.trouble

    @Test
    fun aPartOfAVideoIsAVideo() {
        for (name in listOf("film.mp4", "film.mkv")) {
            val film = film(name)
            val starts = runBlocking { openMedia(context, film, MediaTool.CUT).use { it.starts } }
            val part = Span(4.0, starts).startNear(2.0).endAt(3.5)
            assertNotEquals(name, 0.0, part.from, 0.0)

            val made = make(film, MediaTool.CUT, MediaKeep.All, part)

            assertEquals("$NAME.${name.substringAfter('.')}", made.name)
            assertEquals(false, made.isSong)
            assertTrue(made.size > 0)
            val (kinds, seconds) = read(made.uri)
            assertEquals(listOf("video", "audio", "audio"), kinds.sortedDescending())
            assertEquals(part.seconds, seconds, 0.2)
        }
    }

    /** With the ending of what is in it, among the songs. */
    @Test
    fun theSoundOfAVideoIsASong() {
        val sounds = listOf("film.mp4" to 1, "film.mkv" to 0, "film.mkv" to 1).map { (name, sound) ->
            val made = make(film(name), MediaTool.SOUND, MediaKeep.Sound(sound))
            assertTrue(made.isSong)
            assertEquals(listOf("audio"), read(made.uri).first)
            made.name.substringAfterLast('.')
        }
        assertEquals(listOf("m4a", "m4a", "opus"), sounds)
    }

    @Test
    fun aVideoWithoutItsSoundHasNoneToTake() {
        val made = make(film("film.mp4"), MediaTool.SILENT, MediaKeep.Silent)
        assertEquals(listOf("video"), read(made.uri).first)
        assertEquals(MediaTrouble.SILENT, troubleWith(made.uri, MediaTool.SOUND))
        assertEquals(null, troubleWith(made.uri, MediaTool.CUT))
    }

    @Test
    fun whatIsStoppedIsntLeft() {
        val film = film("film.mp4")
        val stopped = runCatching { make(film, MediaTool.CUT, MediaKeep.All, work = MediaWork().apply { stop() }) }
        assertTrue("${stopped.exceptionOrNull()}", stopped.exceptionOrNull() is CancellationException)
        assertEquals(emptyList<Uri>(), saved())
    }

    @Test
    fun whatCantBeOpenedSaysWhy() {
        val song = make(film("film.mp4"), MediaTool.SOUND, MediaKeep.Sound(0)).uri
        val text = File(folder, "text.mp4").apply { writeText("This is no video.") }
        val gone = File(folder, "gone.mp4")
        assertEquals(MediaTrouble.SONG, troubleWith(song, MediaTool.SILENT))
        assertEquals(MediaTrouble.UNSUPPORTED, troubleWith(Uri.fromFile(text), MediaTool.CUT))
        assertEquals(MediaTrouble.CLOSED, troubleWith(Uri.fromFile(gone), MediaTool.CUT))
    }

    @Test
    fun theTimelineHasSomethingToShow() = runBlocking {
        val film = film("film.mp4")
        val frames = framesOf(context, film, listOf(3.0, 1.0), height = 64).toList()
        assertEquals(listOf(0, 1), frames.map { it.index })
        assertTrue(frames.all { it.value.height <= 64 })

        val song = make(film, MediaTool.SOUND, MediaKeep.Sound(0))
        val loudness = loudnessOf(context, song.uri, song.seconds, parts = 40).last()
        assertEquals(40, loudness.size)
        assertEquals(1f, loudness.max(), 0.01f)
    }

    private companion object {
        const val NAME = "Media tools test"
    }
}
