package dev.odest.some.recognition

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ShazamTest {

    @Test
    fun readsTheMatchedSong() {
        val body = """
            {
              "matches": [{"id": "12345", "offset": 61.2, "timeskew": 0.0001, "frequencyskew": 0.0}],
              "track": {
                "key": "12345",
                "title": "Example Song",
                "subtitle": "Example Artist",
                "images": {
                  "background": "https://example.com/artist.jpg",
                  "coverart": "https://example.com/400x400cc.jpg",
                  "coverarthq": "https://example.com/400x400cc-hq.jpg"
                },
                "hub": {"type": "APPLEMUSIC"}
              },
              "tagid": "ABC"
            }
        """.trimIndent()

        assertEquals(
            RecognizedSong("Example Song", "Example Artist", "https://example.com/400x400cc-hq.jpg"),
            Shazam.parseTagResponse(body),
        )
    }

    @Test
    fun fallsBackToTheSmallCover() {
        val body = """{"matches": [{}], "track": {"title": "Song", "subtitle": "Artist", "images": {"coverart": "https://example.com/c.jpg"}}}"""
        assertEquals("https://example.com/c.jpg", Shazam.parseTagResponse(body)?.coverUrl)
    }

    @Test
    fun allowsASongWithoutCover() {
        val body = """{"matches": [{}], "track": {"title": "Song", "subtitle": "Artist"}}"""
        assertEquals(RecognizedSong("Song", "Artist", null), Shazam.parseTagResponse(body))
    }

    @Test
    fun noMatchIsNull() {
        val body = """{"matches": [], "retryms": 12000, "tagid": "ABC"}"""
        assertNull(Shazam.parseTagResponse(body))
    }

    @Test
    fun aTrackWithoutNamesIsNoMatch() {
        val body = """{"matches": [{}], "track": {"title": " ", "subtitle": "Artist"}}"""
        assertNull(Shazam.parseTagResponse(body))
    }
}
