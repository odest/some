package dev.odest.some.youtube

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.odest.some.core.CoreException
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

@RunWith(AndroidJUnit4::class)
class SubscriptionsTest {

    private val csv = """
        Channel Id,Channel Url,Channel Title
        UC-WYOGea_uGoGL9tvoFv2GA,http://www.youtube.com/channel/UC-WYOGea_uGoGL9tvoFv2GA,Science Channel
        UC07G4rT6ZvDv0lokaVHKeQw,http://www.youtube.com/channel/UC07G4rT6ZvDv0lokaVHKeQw,theSeniorDev
    """.trimIndent()

    private val expected = listOf(
        Subscription("UC-WYOGea_uGoGL9tvoFv2GA", "Science Channel"),
        Subscription("UC07G4rT6ZvDv0lokaVHKeQw", "theSeniorDev"),
    )

    @Test
    fun readsCsv() {
        assertEquals(expected, parseSubscriptions(csv.byteInputStream()))
    }

    @Test
    fun readsZip() {
        assertEquals(expected, parseSubscriptions(zip().inputStream()))
    }

    @Test
    fun readsBackWhatItWrites() {
        val withComma = expected + Subscription("UCFl7yKfcRcFmIUbKeCA-SJQ", "One, two")
        assertEquals(withComma, parseSubscriptions(subscriptionsCsv(withComma).byteInputStream()))
    }

    @Test(expected = CoreException.Unreadable::class)
    fun rejectsOtherFiles() {
        parseSubscriptions("hello".byteInputStream())
    }

    @Test(expected = CoreException.Unreadable::class)
    fun rejectsAnEmptyFile() {
        parseSubscriptions(ByteArray(0).inputStream())
    }

    @Test(expected = CoreException.Unreadable::class)
    fun rejectsAZipWithoutTheList() {
        parseSubscriptions(zip("Takeout/YouTube and YouTube Music/comments/comments.csv" to "Comment Id,Text").inputStream())
    }

    private fun zip(
        vararg files: Pair<String, String> = arrayOf(
            "Takeout/YouTube and YouTube Music/comments/comments.csv" to "Comment Id,Text",
            "Takeout/YouTube and YouTube Music/subscriptions/subscriptions.csv" to csv,
        ),
    ): ByteArray = ByteArrayOutputStream().also { bytes ->
        ZipOutputStream(bytes).use { zip ->
            files.forEach { (name, text) ->
                zip.putNextEntry(ZipEntry(name))
                zip.write(text.toByteArray())
                zip.closeEntry()
            }
        }
    }.toByteArray()
}
