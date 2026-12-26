package dev.odest.some.transfer

import android.content.ContentUris
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.download.SharedFolder
import dev.odest.some.download.saveFile
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.IOException

/** Saves files where received ones go, and reads them as picked ones are, in the device's own Downloads. */
@RunWith(AndroidJUnit4::class)
class SharedFilesTest {

    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val downloads = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)

    @After
    fun deleteFiles() = saved().forEach { (_, uri) -> context.contentResolver.delete(uri, null, null) }

    /** What the app has saved for this test, by the names it has. */
    private fun saved(): Map<String, Uri> {
        val columns = arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME)
        val named = "${MediaStore.MediaColumns.DISPLAY_NAME} LIKE '$NAME%'"
        return context.contentResolver.query(downloads, columns, named, null, null)!!.use { cursor ->
            generateSequence { if (cursor.moveToNext()) cursor.getString(1) to ContentUris.withAppendedId(downloads, cursor.getLong(0)) else null }
                .toMap()
        }
    }

    private fun save(name: String, write: suspend (ParcelFileDescriptor) -> Unit) =
        runBlocking { saveFile(context, SharedFolder.DOWNLOADS, name, mimeType(name), write = write) }

    private fun save(name: String, text: String) =
        save(name) { ParcelFileDescriptor.AutoCloseOutputStream(it.dup()).use { file -> file.write(text.toByteArray()) } }

    /** Lists of songs only name them, which MediaStore doesn't take for music. */
    @Test
    fun musicAndVideosGoWhereTheLibraryLooks() {
        val folders = listOf("a.MP3", "a.mp4", "a.m3u", "a.pdf", "a").associateWith { sharedFolder(mimeType(it)) }
        val expected = mapOf(
            "a.MP3" to SharedFolder.MUSIC,
            "a.mp4" to SharedFolder.MOVIES,
            "a.m3u" to SharedFolder.DOWNLOADS,
            "a.pdf" to SharedFolder.DOWNLOADS,
            "a" to SharedFolder.DOWNLOADS,
        )
        assertEquals(expected, folders)
    }

    @Test
    fun anEarlierFileStays() {
        save("$NAME.txt", "first")
        save("$NAME.txt", "the second")
        val picked = saved().values.mapNotNull(context.contentResolver::pickedFile)
        assertEquals(setOf(5L, 10L), picked.mapTo(HashSet()) { it.size })
        assertTrue("$NAME.txt" in picked.map { it.name })
        assertEquals(2, picked.distinctBy { it.name }.size)
    }

    @Test
    fun aFolderIsPutAmongTheDownloads() {
        runBlocking { saveFile(context, SharedFolder.DOWNLOADS, "$NAME.mp3", "audio/mpeg", "$NAME/inner") {} }
        val columns = arrayOf(MediaStore.MediaColumns.RELATIVE_PATH)
        val folder = context.contentResolver.query(saved().values.single(), columns, null, null, null)!!.use { cursor ->
            cursor.moveToFirst()
            cursor.getString(0)
        }
        assertEquals("Download/$NAME/inner/", folder)
    }

    @Test
    fun aFileThatBreaksOffIsntLeft() {
        val failed = runCatching {
            save("$NAME.bin") { file ->
                ParcelFileDescriptor.AutoCloseOutputStream(file.dup()).use { it.write(ByteArray(1000)) }
                throw IOException("the other side is gone")
            }
        }
        assertTrue(failed.isFailure)
        assertEquals(emptyMap<String, Uri>(), saved())
    }

    @Test
    fun aFileThatIsGoneCantBePicked() {
        save("$NAME.txt", "gone")
        val uri = saved().values.single()
        context.contentResolver.delete(uri, null, null)
        assertNull(context.contentResolver.pickedFile(uri))
    }

    private companion object {
        const val NAME = "some-shared-files-test"
    }
}
