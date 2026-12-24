package dev.odest.some.youtube

import org.junit.Assert.assertEquals
import org.junit.Test

class SubscriptionsCsvTest {

    @Test
    fun writesCsvAsTakeoutDoes() {
        val channels = listOf(
            Subscription("UC-WYOGea_uGoGL9tvoFv2GA", "Science Channel"),
            Subscription("UC07G4rT6ZvDv0lokaVHKeQw", "theSeniorDev"),
        )
        val csv = """
            Channel Id,Channel Url,Channel Title
            UC-WYOGea_uGoGL9tvoFv2GA,http://www.youtube.com/channel/UC-WYOGea_uGoGL9tvoFv2GA,Science Channel
            UC07G4rT6ZvDv0lokaVHKeQw,http://www.youtube.com/channel/UC07G4rT6ZvDv0lokaVHKeQw,theSeniorDev
        """.trimIndent()
        assertEquals(csv + "\n", subscriptionsCsv(channels))
    }
}
