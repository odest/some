package dev.odest.some.youtube

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MusicPageCacheTest {

    private val home = MusicHome(moods = emptyList(), shelves = emptyList())

    @Test
    fun aRecentPageInTheSameLanguageIsFresh() {
        val page = CachedMusicPage(fetchedAt = 1_000, home = home, language = "en")
        assertTrue(isFresh(page, now = 1_000 + MUSIC_PAGE_FRESH_MILLIS - 1, language = "en"))
    }

    @Test
    fun anOldPageIsNotFresh() {
        val page = CachedMusicPage(fetchedAt = 1_000, home = home, language = "en")
        assertFalse(isFresh(page, now = 1_000 + MUSIC_PAGE_FRESH_MILLIS, language = "en"))
    }

    @Test
    fun aPageInAnotherLanguageIsNotFresh() {
        val page = CachedMusicPage(fetchedAt = 1_000, home = home, language = "en")
        assertFalse(isFresh(page, now = 1_000, language = "tr"))
    }

    @Test
    fun aPageSavedWithoutItsLanguageIsNotFresh() {
        val page = CachedMusicPage(fetchedAt = 1_000, home = home)
        assertFalse(isFresh(page, now = 1_000, language = "en"))
    }
}
