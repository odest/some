package dev.odest.some.youtube

import org.junit.Assert.assertEquals
import org.junit.Test
import org.schabi.newpipe.extractor.exceptions.ExtractionException
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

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
        assertEquals(expected, parseSubscriptions(csv.byteInputStream(), "text/comma-separated-values", null))
    }

    @Test
    fun readsZipWithAnUnlistedMimeType() {
        assertEquals(expected, parseSubscriptions(zip().inputStream(), "application/x-zip-compressed", null))
    }

    @Test
    fun knowsTheFileByItsNameWhenTheMimeTypeIsGeneric() {
        assertEquals(expected, parseSubscriptions(zip().inputStream(), "application/octet-stream", "takeout.zip"))
    }

    @Test
    fun writesCsvAsTakeoutDoes() {
        assertEquals(csv + "\n", subscriptionsCsv(expected))
    }

    @Test
    fun readsBackWhatItWrites() {
        assertEquals(expected, parseSubscriptions(subscriptionsCsv(expected).byteInputStream(), "text/csv", "subscriptions.csv"))
    }

    @Test(expected = ExtractionException::class)
    fun rejectsOtherFiles() {
        parseSubscriptions("hello".byteInputStream(), "text/plain", "notes.txt")
    }

    private fun zip(): ByteArray = ByteArrayOutputStream().also { bytes ->
        ZipOutputStream(bytes).use { zip ->
            zip.putNextEntry(ZipEntry("Takeout/YouTube and YouTube Music/subscriptions/subscriptions.csv"))
            zip.write(csv.toByteArray())
            zip.closeEntry()
        }
    }.toByteArray()
}
