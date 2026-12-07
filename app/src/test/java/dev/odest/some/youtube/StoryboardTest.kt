package dev.odest.some.youtube

import org.junit.Assert.assertEquals
import org.junit.Test

class StoryboardTest {

    // Shaped like a real 25-minute video's: 156 frames of 160x90, one per 10 s, 5x5 per page.
    private val storyboard = Storyboard(
        pageUrls = (0 until 7).map { "page$it" },
        frameWidth = 160,
        frameHeight = 90,
        frameCount = 156,
        frameDurationMs = 10_000,
        columns = 5,
        rows = 5,
    )

    @Test
    fun `the start is the first frame of the first page`() {
        assertEquals(StoryboardFrame("page0", 0, 0), storyboard.frameAt(0))
    }

    @Test
    fun `a position inside a frame's interval maps to that frame`() {
        // Frame 7: second row, third column.
        assertEquals(StoryboardFrame("page0", 320, 90), storyboard.frameAt(79_999))
    }

    @Test
    fun `frames continue on the next page`() {
        // Frame 26: second frame of the second page.
        assertEquals(StoryboardFrame("page1", 160, 0), storyboard.frameAt(260_000))
    }

    @Test
    fun `columns and rows are counted separately`() {
        val wide = Storyboard(listOf("page0"), 10, 10, frameCount = 6, frameDurationMs = 1_000, columns = 3, rows = 2)
        // Frame 4: second row, second column.
        assertEquals(StoryboardFrame("page0", 10, 10), wide.frameAt(4_000))
    }

    @Test
    fun `positions past either end are clamped`() {
        assertEquals(StoryboardFrame("page0", 0, 0), storyboard.frameAt(-5_000))
        // Frame 155: sixth frame of the seventh page.
        assertEquals(StoryboardFrame("page6", 0, 90), storyboard.frameAt(10_000_000))
    }
}
