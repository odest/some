package dev.odest.some.media

import android.content.ContentUris
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import androidx.core.graphics.createBitmap
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.SongCover
import dev.odest.some.core.SongDetails
import dev.odest.some.download.SharedFolder
import dev.odest.some.download.saveFile
import dev.odest.some.library.LocalMedia
import dev.odest.some.transfer.mimeType
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.ByteArrayOutputStream
import java.io.File
import kotlin.random.Random

/** Corrects the core's test songs, in the device's own Music. */
@RunWith(AndroidJUnit4::class)
class SongFileTest {

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val resolver = context.contentResolver
    private val folder = File(context.cacheDir, "song-file-test").apply { mkdirs() }
    private val corrections = File(context.filesDir, "corrections")

    @After
    fun deleteFiles() {
        folder.deleteRecursively()
        saved().forEach { resolver.delete(it, null, null) }
    }

    private fun saved(): List<Uri> {
        val named = "${MediaStore.MediaColumns.DISPLAY_NAME} LIKE '$NAME%'"
        return resolver.query(LocalMedia.audioCollection, arrayOf(MediaStore.MediaColumns._ID), named, null, null)!!.use { cursor ->
            generateSequence { if (cursor.moveToNext()) ContentUris.withAppendedId(LocalMedia.audioCollection, cursor.getLong(0)) else null }
                .toList()
        }
    }

    private fun asset(name: String): ByteArray = instrumentation.context.assets.open(name).use { it.readBytes() }

    /** Puts a song of [bytes] into the library. */
    private fun save(ending: String, bytes: ByteArray): Uri = runBlocking {
        val name = "$NAME.$ending"
        saveFile(context, SharedFolder.MUSIC, name, mimeType(name)) { file ->
            ParcelFileDescriptor.AutoCloseOutputStream(file.dup()).use { it.write(bytes) }
        }!!
    }

    private fun bytesOf(uri: Uri): ByteArray = resolver.openInputStream(uri)!!.use { it.readBytes() }

    private fun picture(color: Int, side: Int, format: Bitmap.CompressFormat = Bitmap.CompressFormat.PNG): ByteArray {
        val picture = createBitmap(side, side).apply { eraseColor(color) }
        return ByteArrayOutputStream().also { picture.compress(format, 100, it) }.toByteArray()
    }

    /** A picture that takes much room. */
    private fun noise(side: Int): ByteArray {
        val random = Random(1)
        val picture = createBitmap(side, side)
        picture.setPixels(IntArray(side * side) { random.nextInt() or Color.BLACK }, 0, side, 0, 0, side, side)
        return ByteArrayOutputStream().also { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    private fun correct(song: SongFile, details: SongDetails, cover: SongCover = SongCover.Keep) = runBlocking {
        val access = accessTo(context, song) as Access.Allowed
        SongCorrections.correct(context, song, access.uri, details, cover)
    }

    /** It is the same song to MediaStore, so it stays in the likes and the playlists. */
    @Test
    fun aCorrectedSongStaysTheSameSong() {
        for (ending in listOf("flac", "opus")) {
            val uri = save(ending, asset("song.$ending"))
            val song = runBlocking { readSong(context, uri) }
            assertEquals(ContentUris.parseId(uri), song.mediaId)
            assertEquals("Example", song.details.title)
            assertNull(song.cover)

            val cover = noise(200)
            val corrected = correct(song, DETAILS, SongCover.Replace(cover))!!

            assertEquals(song.mediaId, corrected.id)
            assertEquals(DETAILS.title, corrected.title)
            assertEquals(DETAILS.artist, corrected.artist)
            assertEquals(DETAILS.album, corrected.album)
            val again = runBlocking { readSong(context, uri) }
            assertEquals(DETAILS, again.details)
            assertArrayEquals(cover, again.cover)

            // Shorter than it was, now without the cover
            correct(again, SongDetails(DETAILS.title, null, null, null, null, null), SongCover.Remove)
            val shorter = runBlocking { readSong(context, uri) }
            assertEquals(SongDetails(DETAILS.title, null, null, null, null, null), shorter.details)
            assertNull(shorter.cover)
            assertTrue(bytesOf(uri).size < cover.size)
            assertEquals(emptyList<String>(), corrections.list().orEmpty().toList())
            resolver.delete(uri, null, null)
        }
    }

    /** As if the app had ended in the middle of it. */
    @Test
    fun whatIsHalfWrittenIsFinished() {
        val whole = asset("song.flac")
        val broken = whole.copyOf().apply { fill(0, 0, size / 2) }
        val uri = save("flac", broken)
        corrections.mkdirs()
        File(corrections, "a.song").writeBytes(whole)
        File(corrections, "a.note").writeText("$uri\n$NAME.flac")
        // Of this one, nothing was written yet.
        File(corrections, "b.song").writeBytes(whole)

        runBlocking { SongCorrections.finish(context) }

        assertArrayEquals(whole, bytesOf(uri))
        assertEquals(emptyList<String>(), corrections.list().orEmpty().toList())
    }

    /** A song that is gone, or that the app may not write any more, comes back as a new file. */
    @Test
    fun whatCantBeWrittenAnyMoreIsSavedAnew() {
        val whole = asset("song.flac")
        val gone = save("flac", whole).also { resolver.delete(it, null, null) }
        corrections.mkdirs()
        File(corrections, "a.song").writeBytes(whole)
        File(corrections, "a.note").writeText("$gone\n$NAME.flac")

        runBlocking { SongCorrections.finish(context) }

        assertArrayEquals(whole, bytesOf(saved().single()))
        assertEquals(emptyList<String>(), corrections.list().orEmpty().toList())
    }

    @Test
    fun aCoverIsNoLargerThanItHasToBe() = runBlocking {
        fun file(name: String, bytes: ByteArray) = Uri.fromFile(File(folder, name).apply { writeBytes(bytes) })
        val small = picture(Color.BLUE, 400)
        assertArrayEquals(small, coverFrom(context, file("small.png", small)))

        // Not every player knows this kind.
        val webp = coverFrom(context, file("large.webp", picture(Color.BLUE, 2000, Bitmap.CompressFormat.WEBP_LOSSLESS)))
        assertNotNull(webp)
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(webp, 0, webp!!.size, options)
        assertEquals(listOf("image/jpeg", 1500, 1500), listOf(options.outMimeType, options.outWidth, options.outHeight))

        assertNull(coverFrom(context, file("text.png", "This is no picture.".toByteArray())))
    }

    private companion object {
        const val NAME = "Song file test"
        val DETAILS = SongDetails("Example Song", "Example Artist", "Example Album", "Example Band", 2020, 7)
    }
}
