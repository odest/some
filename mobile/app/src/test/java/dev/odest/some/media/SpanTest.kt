package dev.odest.some.media

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SpanTest {

    /** A song, which can start anywhere. */
    private val song = Span(length = 60.0, starts = emptyList())

    /** A video, which starts at one of these. */
    private val video = Span(length = 20.04, starts = listOf(0.0, 4.0, 8.5, 12.0, 19.8))

    private fun assertSeconds(expected: Double, actual: Double) = assertEquals(expected, actual, 0.001)

    @Test
    fun beginsWithAllOfIt() {
        assertTrue(song.isWhole)
        assertTrue(video.isWhole)
        // As long as its ends say, which are shown in tenths
        assertSeconds(20.0, video.seconds)
        assertFalse(video.endAt(19.0).isWhole)
        // One that doesn't begin at 0 isn't cut by starting where it does.
        assertTrue(Span(10.0, listOf(0.08, 5.0)).isWhole)
    }

    @Test
    fun aSongStartsWhereItIsAskedTo() {
        assertSeconds(12.3, song.startNear(12.34).from)
        assertSeconds(12.3, song.startWith(12.34).from)
        assertSeconds(0.0, song.startNear(-3.0).from)
    }

    @Test
    fun aVideoStartsAtTheNearestPlaceWhileItIsDragged() {
        assertSeconds(4.0, video.startNear(5.9).from)
        assertSeconds(8.5, video.startNear(6.4).from)
        // The last place would leave less than can be kept.
        assertSeconds(12.0, video.startNear(20.0).from)
    }

    @Test
    fun aVideoStartsBeforeWhatShouldBeInIt() {
        assertSeconds(4.0, video.startWith(8.4).from)
        assertSeconds(8.5, video.startWith(8.5).from)
        // As it is shown, and typed, when it is 8.54 in the file
        assertSeconds(8.54, Span(20.0, listOf(0.0, 8.54)).startWith(8.5).from)
        assertSeconds(0.08, Span(20.0, listOf(0.08, 8.0)).startWith(0.0).from)
    }

    @Test
    fun somethingIsAlwaysLeft() {
        assertSeconds(59.5, song.startNear(70.0).from)
        assertSeconds(10.5, song.startNear(10.0).endAt(3.0).until)
        val short = video.startNear(8.5).endAt(0.0)
        assertSeconds(9.0, short.until)
        assertSeconds(8.5, short.startNear(12.0).from)
    }

    @Test
    fun endsWhereTheFileDoes() {
        assertSeconds(20.04, video.endAt(20.0).until)
        assertSeconds(20.04, video.endAt(99.0).until)
        assertSeconds(19.9, video.endAt(19.94).until)
    }

    @Test
    fun aPressMovesTheStartToTheNextPlace() {
        assertSeconds(0.1, song.moveStart(NUDGE).from)
        assertSeconds(4.0, video.moveStart(NUDGE).from)
        assertSeconds(8.5, video.moveStart(NUDGE).moveStart(NUDGE).from)
        assertSeconds(0.0, video.moveStart(NUDGE).moveStart(-NUDGE).from)
        assertSeconds(0.0, video.moveStart(-NUDGE).from)
        val last = video.startNear(12.0)
        assertSeconds(12.0, last.moveStart(NUDGE).from)
    }

    @Test
    fun aPressMovesTheEnd() {
        assertSeconds(59.9, song.moveEnd(-NUDGE).until)
        assertSeconds(60.0, song.moveEnd(-NUDGE).moveEnd(NUDGE).until)
        assertSeconds(60.0, song.moveEnd(NUDGE).until)
    }

    @Test
    fun saysTimesWithTheirTenths() {
        assertEquals("0:00.0", exactTime(0.0))
        assertEquals("1:02.4", exactTime(62.41))
        assertEquals("1:00.0", exactTime(59.96))
        assertEquals("1:02:03.4", exactTime(3723.4))
    }

    @Test
    fun readsTimes() {
        assertSeconds(62.4, readTime("1:02.4")!!)
        assertSeconds(62.4, readTime(" 1:02,4 ")!!)
        assertSeconds(62.4, readTime("62.4")!!)
        assertSeconds(3723.0, readTime("1:02:03")!!)
        listOf("", ":", "1:", "1:2:3:4", "a", "-3", "1e3", "NaN").forEach { assertNull(it, readTime(it)) }
    }
}
