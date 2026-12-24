package dev.odest.some.player

import org.junit.Assert.assertEquals
import org.junit.Test

class NamedResolutionTest {

    @Test
    fun namesWideVideosByTheirWidth() {
        assertEquals(2160, namedResolution(3840, 1920))
        assertEquals(1440, namedResolution(2560, 1066))
        assertEquals(1080, namedResolution(1920, 960))
        assertEquals(480, namedResolution(854, 428))
        assertEquals(240, namedResolution(426, 214))
    }

    @Test
    fun namesStandingVideosAsLyingOnes() {
        assertEquals(1080, namedResolution(1080, 1920))
        assertEquals(1080, namedResolution(886, 1920))
    }

    @Test
    fun namesOtherVideosByTheirShorterSide() {
        assertEquals(480, namedResolution(854, 480))
        assertEquals(1080, namedResolution(1440, 1080))
        assertEquals(1080, namedResolution(1080, 1080))
    }
}
