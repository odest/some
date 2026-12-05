package dev.odest.remedia.share

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class YouTubeLinkTest {

    @Test
    fun readsSongLinks() {
        assertEquals(
            YouTubeLink.Song("JJPlzNajdUs"),
            parseYouTubeLink("https://music.youtube.com/watch?v=JJPlzNajdUs&si=abc123"),
        )
    }

    @Test
    fun readsVideoLinks() {
        val video = YouTubeLink.Video("dQw4w9WgXcQ")
        assertEquals(video, parseYouTubeLink("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s"))
        assertEquals(video, parseYouTubeLink("https://m.youtube.com/watch?feature=share&v=dQw4w9WgXcQ"))
        assertEquals(video, parseYouTubeLink("https://youtu.be/dQw4w9WgXcQ?si=xyz"))
        assertEquals(video, parseYouTubeLink("https://youtube.com/shorts/dQw4w9WgXcQ"))
        assertEquals(video, parseYouTubeLink("https://www.youtube.com/live/dQw4w9WgXcQ?feature=shared"))
    }

    @Test
    fun findsTheLinkInSharedText() {
        assertEquals(
            YouTubeLink.Video("dQw4w9WgXcQ"),
            parseYouTubeLink("Check this out: https://youtu.be/dQw4w9WgXcQ."),
        )
    }

    @Test
    fun ignoresOtherLinks() {
        assertNull(parseYouTubeLink("https://www.youtube.com/playlist?list=PL123"))
        assertNull(parseYouTubeLink("https://www.youtube.com/@channel"))
        assertNull(parseYouTubeLink("https://example.com/watch?v=dQw4w9WgXcQ"))
        assertNull(parseYouTubeLink("no link here"))
    }
}
