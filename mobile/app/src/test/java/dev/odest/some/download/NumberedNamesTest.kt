package dev.odest.some.download

import org.junit.Assert.assertEquals
import org.junit.Test

class NumberedNamesTest {

    @Test
    fun aNumberComesBeforeTheEnding() {
        assertEquals(listOf("song.mp3", "song (2).mp3", "song (3).mp3"), numberedNames("song.mp3").take(3).toList())
        assertEquals("two.dots (2).txt", numberedNames("two.dots.txt").elementAt(1))
        assertEquals("noending (2)", numberedNames("noending").elementAt(1))
        assertEquals(".hidden (2)", numberedNames(".hidden").elementAt(1))
    }
}
