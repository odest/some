package dev.odest.some.settings

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.TimeUnit

class KnownUpdatesTest {

    private val now = TimeUnit.DAYS.toMillis(1_000)
    private val known = KnownUpdates(
        askedBy = "1.0.0",
        askedAt = now - TimeUnit.HOURS.toMillis(23),
        found = NewVersion("1.1.0", "https://example.com"),
    )

    @Test
    fun anAnswerHoldsForADay() {
        assertTrue(known.isFresh(now))
        assertFalse(known.isFresh(now + TimeUnit.HOURS.toMillis(1)))
        // The clock was set back.
        assertFalse(known.isFresh(now - TimeUnit.DAYS.toMillis(2)))
    }

    @Test
    fun whatIsKeptIsReadAgain() {
        assertEquals(known, Json.decodeFromString<KnownUpdates>(Json.encodeToString(known)))
    }

    @Test
    fun anUpdatedAppLooksAnew() {
        assertEquals(known, known.readBy("1.0.0"))
        val updated = known.copy(told = "1.1.0").readBy("1.1.0")
        assertNull(updated.found)
        assertFalse(updated.isFresh(now))
        assertEquals("1.1.0", updated.told)
    }

    @Test
    fun aClosedVersionIsNoNewsUntilTheNext() {
        val closed = known.copy(closed = "1.1.0")
        assertNull(closed.news)
        val next = NewVersion("1.2.0", "https://example.com")
        assertEquals(next, closed.copy(found = next).news)
    }
}
