package dev.odest.some.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PreferredResolutionTest {

    private val resolutions = listOf(1080, 720, 480, 360, 144)

    @Test
    fun picksTheOneAsked() {
        assertEquals(720, preferredResolution(resolutions, max = 720))
    }

    @Test
    fun picksTheBestBelowWhenTheOneAskedIsMissing() {
        assertEquals(480, preferredResolution(listOf(1080, 480, 360), max = 720))
    }

    @Test
    fun picksTheBestWhenAllAreBelow() {
        assertEquals(720, preferredResolution(listOf(720, 360), max = 1080))
    }

    @Test
    fun picksTheLowestWhenAllAreAbove() {
        assertEquals(720, preferredResolution(listOf(1080, 720), max = 360))
    }

    @Test
    fun picksNothingWithoutResolutions() {
        assertNull(preferredResolution(emptyList(), max = 720))
    }
}
