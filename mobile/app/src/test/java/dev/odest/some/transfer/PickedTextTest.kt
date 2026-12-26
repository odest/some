package dev.odest.some.transfer

import org.junit.Assert.assertEquals
import org.junit.Test

class PickedTextTest {

    @Test
    fun aTextIsCalledByHowItBegins() {
        assertEquals("“Hello”", beginning("  Hello\n"))
        assertEquals("“Hello…”", beginning("Hello\nand more"))
        assertEquals("“${"a".repeat(40)}…”", beginning("a".repeat(41)))
    }

    @Test
    fun aTextIsAsLargeAsItsBytes() {
        assertEquals(6L, PickedText("Hello!").size)
        assertEquals(3L, PickedText("€").size)
    }
}
