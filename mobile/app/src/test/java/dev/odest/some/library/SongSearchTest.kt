package dev.odest.some.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SongSearchTest {

    private data class Song(val title: String, val artist: String)

    private val songs = listOf(
        Song("Midnight Cafe", "The Lanterns"),
        Song("Café Noir", "Zoë Marlow"),
        Song("Don't Look Back", "Brightwater"),
        Song("Sunrise Over Water", "Brightwater"),
        Song("Wonderwood", "Pale Harbor"),
        Song("T.R.X.", "AB/CD"),
        Song("Stay", "Moon Shift"),
        Song("Stay Awake", "Moon Shift"),
        Song("Island Hopping", "Velo Tarski"),
        Song("Water Lily", "Björn Åkerlund"),
    )

    private fun search(query: String) = SongSearch.search(songs, query, Song::title, Song::artist)

    private fun top(query: String) = search(query).firstOrNull()?.song?.title

    @Test
    fun foldRemovesAccentsAndCase() {
        assertEquals("cafe noir", SongSearch.fold("Café NOIR"))
        assertEquals("bjorn akerlund", SongSearch.fold("Björn Åkerlund"))
    }

    @Test
    fun foldTurnsLettersWithoutAnAccentFormIntoPlainOnes() {
        // Dotless i, o with a stroke, l with a stroke, and the sharp s.
        assertEquals("ai oo ll ss", SongSearch.fold("aı øØ łŁ ß"))
        // A dotted capital I is a plain i once its dot is gone.
        assertEquals("i", SongSearch.fold("İ"))
    }

    @Test
    fun foldDropsApostrophesAndTurnsOtherMarksIntoSpaces() {
        assertEquals("dont look back", SongSearch.fold("Don't Look Back"))
        assertEquals("dont", SongSearch.fold("Don’t"))
        assertEquals("t r x", SongSearch.fold("T.R.X."))
        assertEquals("ab cd", SongSearch.fold("AB/CD"))
    }

    @Test
    fun foldKeepsAccentsOnLettersOfOtherScripts() {
        // The mark that makes a kana voiced is part of the letter.
        assertEquals("が", SongSearch.fold("が"))
        assertEquals("й", SongSearch.fold("Й"))
    }

    @Test
    fun anExactTitleWinsOverEverythingElse() {
        assertEquals("Stay", top("stay"))
        assertEquals("Stay", top("STAY"))
    }

    @Test
    fun accentsInTheQueryOrTheSongDoNotMatter() {
        assertEquals("Café Noir", top("cafe noir"))
        assertEquals("Café Noir", top("café noir"))
        assertEquals("Water Lily", top("bjorn akerlund water"))
    }

    @Test
    fun anApostropheDoesNotMatter() {
        assertEquals("Don't Look Back", top("dont look back"))
        assertEquals("Don't Look Back", top("don't look back"))
    }

    @Test
    fun wordsCanBeSplitOrJoinedDifferently() {
        val byArtist = search("velotarski").single()
        assertEquals("Island Hopping", byArtist.song.title)
        assertTrue(byArtist.byArtist)
        assertEquals("Island Hopping", top("velo tarski"))
        assertEquals("T.R.X.", top("trx"))
        assertEquals("T.R.X.", top("abcd trx"))
    }

    @Test
    fun aLetterOffStillMatchesLongerWords() {
        assertEquals("Wonderwood", top("wonderwod"))
        assertEquals("Sunrise Over Water", top("sunrize over water"))
        // Two letters swapped.
        assertEquals("Midnight Cafe", top("midnihgt cafe"))
    }

    @Test
    fun wordsSplitAndMisspeltTogetherStillMatch() {
        // As a speech recognizer may write a title: split in the wrong place, and a letter off.
        assertEquals("Sunrise Over Water", top("sunrize o ver water"))
        assertEquals("Sunrise Over Water", top("brightwater sunrise o ver water"))
        // A query far from every title stays unmatched.
        assertTrue(search("sunrise under mountains").isEmpty())
    }

    @Test
    fun aShortWordMustBeRight() {
        // A letter off in a three-letter word would turn it into another word.
        assertTrue(search("sty").isEmpty())
    }

    @Test
    fun aStartOfAWordMatches() {
        assertEquals("Wonderwood", top("wonderw"))
    }

    @Test
    fun anArtistAloneFindsTheirSongsAsAnArtistMatch() {
        val hits = search("brightwater")
        assertEquals(setOf("Don't Look Back", "Sunrise Over Water"), hits.map { it.song.title }.toSet())
        assertTrue(hits.all { it.byArtist })
    }

    @Test
    fun aTitleAndAnArtistTogetherPickTheSong() {
        val hit = search("brightwater sunrise").first()
        assertEquals("Sunrise Over Water", hit.song.title)
        assertFalse(hit.byArtist)
    }

    @Test
    fun aLongQueryMayMissOneWord() {
        assertEquals("Sunrise Over Water", top("play sunrise over water"))
        // But not one of two.
        assertTrue(search("play sunrise").isEmpty())
    }

    @Test
    fun aTitleOutranksALongerOne() {
        val titles = search("stay").map { it.song.title }
        assertEquals(listOf("Stay", "Stay Awake"), titles)
    }

    @Test
    fun nothingMatchesNonsense() {
        assertTrue(search("xylophone zebra").isEmpty())
        assertTrue(search("").isEmpty())
        assertTrue(search("  !! ").isEmpty())
    }
}
