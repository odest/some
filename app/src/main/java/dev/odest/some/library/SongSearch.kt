package dev.odest.some.library

import java.text.Normalizer
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * A song [SongSearch] found. [score] says how well it matches, up to [SongSearch.EXACT_TITLE_SCORE];
 * [byArtist] is true when every word of the query matched the artist rather than the title, as when
 * asking for an artist's songs.
 */
internal data class SongHit<T>(val song: T, val score: Float, val byArtist: Boolean)

/**
 * Finds songs by what was typed or said, which is often not spelled as the song is: accents left
 * out, a word split or joined, a letter wrong. Nothing here knows about Android, so it takes the
 * title and artist of whatever a song is.
 *
 * The query and the song are both folded to plain lowercase words (see [fold]). Each word of the
 * query then scores against the words of the title and the artist, best first: the same word, a
 * start of one, a piece inside one, or one a letter or two off. Title words count a little more than
 * artist words. A query whose words all match scores the average; a long query may miss one word.
 * Words run together or apart ("velo tarski" and "velotarski") match through the letters alone.
 */
internal object SongSearch {

    /** The score of a title that is the query exactly, whichever way it is spelled. */
    const val EXACT_TITLE_SCORE = 1.1f

    /** The songs for [query], best first; none if nothing matches well enough. */
    fun <T> search(
        songs: List<T>,
        query: String,
        title: (T) -> String,
        artist: (T) -> String?,
    ): List<SongHit<T>> {
        val words = words(query)
        if (words.isEmpty()) return emptyList()
        val letters = words.joinToString("")
        return songs
            .mapNotNull { song -> hit(song, words, letters, Field(title(song)), Field(artist(song).orEmpty())) }
            .sortedWith(compareByDescending<SongHit<T>> { it.score }.thenBy { title(it.song) })
    }

    /** One part of a song, its title or its artist, folded to words. */
    private class Field(text: String) {
        val words = words(text)

        /** The words run together, so a query split differently still lines up. */
        val letters = words.joinToString("")
    }

    private fun <T> hit(song: T, query: List<String>, queryLetters: String, title: Field, artist: Field): SongHit<T>? {
        if (title.letters.isNotEmpty() && title.letters == queryLetters) return SongHit(song, EXACT_TITLE_SCORE, false)
        var total = 0f
        var matched = 0
        var fromArtist = 0
        for (word in query) {
            val inTitle = fieldScore(word, title) * TITLE_WEIGHT
            val inArtist = fieldScore(word, artist) * ARTIST_WEIGHT
            val score = max(inTitle, inArtist)
            if (score >= MIN_SCORE) {
                total += score
                matched++
                if (inArtist > inTitle) fromArtist++
            }
        }
        // Past two words, a word the song doesn't have may be the user's, or the speech's, doing.
        val allowedMisses = if (query.size > 2) 1 else 0
        var score = if (matched > 0 && query.size - matched <= allowedMisses) total / query.size else 0f
        var byArtist = matched > 0 && fromArtist == matched
        if (queryLetters.length >= LETTERS_MIN) {
            val inTitle = if (title.letters.contains(queryLetters)) LETTERS_SCORE * TITLE_WEIGHT else 0f
            val inArtist = if (artist.letters.contains(queryLetters)) LETTERS_SCORE * ARTIST_WEIGHT else 0f
            if (max(inTitle, inArtist) > score) {
                score = max(inTitle, inArtist)
                byArtist = inArtist > inTitle
            }
        }
        // Words split or heard wrong in several places at once, as "neye" heard as "ne yere": the
        // whole query's letters against the title's, or the artist's and title's, a few letters off.
        if (score < LETTERS_OFF_SCORE && queryLetters.length >= LETTERS_OFF_MIN) {
            val off = max(
                lettersOff(queryLetters, title.letters),
                max(
                    lettersOff(queryLetters, artist.letters + title.letters),
                    lettersOff(queryLetters, title.letters + artist.letters),
                ),
            )
            if (off > score) {
                score = off
                byArtist = false
            }
        }
        return if (score >= MIN_SCORE) SongHit(song, score, byArtist) else null
    }

    /** [LETTERS_OFF_SCORE] if [letters] are [target] a few letters off, or 0. */
    private fun lettersOff(letters: String, target: String): Float {
        val allowed = min(LETTERS_OFF_MAX_EDITS, letters.length / LETTERS_PER_EDIT)
        if (allowed == 0 || abs(letters.length - target.length) > allowed) return 0f
        return if (distance(letters, target) <= allowed) LETTERS_OFF_SCORE else 0f
    }

    /** How well the query's [query] word matches [field]: its best word, or all its letters together. */
    private fun fieldScore(query: String, field: Field): Float {
        // "tnt" for "T.N.T.": a word that is the whole field's letters run together.
        var best = if (field.words.size > 1 && query == field.letters) RUN_TOGETHER_SCORE else 0f
        for (word in field.words) {
            best = max(best, wordScore(query, word))
            if (best >= 1f) break
        }
        return best
    }

    /** How well the query's [query] word matches one [word] of a song, from 0 to 1. */
    private fun wordScore(query: String, word: String): Float {
        if (query == word) return 1f
        if (query.length >= PREFIX_MIN && word.startsWith(query)) {
            // The more of the word was typed, the better.
            return PREFIX_SCORE + ((1f - PREFIX_SCORE) * query.length / word.length)
        }
        if (query.length >= INSIDE_MIN && word.contains(query)) return INSIDE_SCORE
        val edits = allowedEdits(query.length)
        if (edits > 0 && abs(query.length - word.length) <= edits) {
            val distance = distance(query, word)
            if (distance == 1) return ONE_EDIT_SCORE
            if (distance in 2..edits) return TWO_EDITS_SCORE
        }
        return 0f
    }

    /** How many letters a word of [length] may be off: short words are too easily another word. */
    private fun allowedEdits(length: Int) = when {
        length < TYPO_MIN -> 0
        length < LONG_WORD -> 1
        else -> 2
    }

    /** How many letters to add, drop, change or swap to turn [a] into [b]. */
    private fun distance(a: String, b: String): Int {
        var beforePrevious = IntArray(b.length + 1)
        var previous = IntArray(b.length + 1) { it }
        var current = IntArray(b.length + 1)
        for (i in 1..a.length) {
            current[0] = i
            for (j in 1..b.length) {
                val cost = if (a[i - 1] == b[j - 1]) 0 else 1
                var d = min(min(previous[j] + 1, current[j - 1] + 1), previous[j - 1] + cost)
                if (i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1]) {
                    d = min(d, beforePrevious[j - 2] + 1)
                }
                current[j] = d
            }
            val reused = beforePrevious
            beforePrevious = previous
            previous = current
            current = reused
        }
        return previous[b.length]
    }

    /** The words of [text], folded; see [fold]. */
    internal fun words(text: String): List<String> = fold(text).split(' ').filter { it.isNotEmpty() }

    /**
     * [text] as plain lowercase words separated by single spaces: letters lose their accents,
     * letters with no accent form become their plain look-alikes, apostrophes disappear ("don't"
     * is "dont"), and any other mark between words becomes a space.
     *
     * Accents are only dropped from Latin letters; in other scripts they change the letter.
     */
    internal fun fold(text: String): String {
        val decomposed = Normalizer.normalize(text, Normalizer.Form.NFD)
        val out = StringBuilder(decomposed.length)
        var latin = false
        var i = 0
        while (i < decomposed.length) {
            val cp = decomposed.codePointAt(i)
            i += Character.charCount(cp)
            when {
                Character.getType(cp) == Character.NON_SPACING_MARK.toInt() -> if (!latin) out.appendCodePoint(cp)
                cp == APOSTROPHE || cp == CURLY_APOSTROPHE -> Unit
                Character.isLetterOrDigit(cp) -> {
                    latin = Character.UnicodeScript.of(cp) == Character.UnicodeScript.LATIN
                    val lower = Character.toLowerCase(cp)
                    out.append(plainForm(lower) ?: String(Character.toChars(lower)))
                }
                else -> {
                    latin = false
                    if (out.isNotEmpty() && out.last() != ' ') out.append(' ')
                }
            }
        }
        // The marks kept on letters of other scripts go back onto them.
        return Normalizer.normalize(out.trimEnd(), Normalizer.Form.NFC)
    }

    /** The plain letters for those that have no accent form to strip, or null if there are none. */
    private fun plainForm(lower: Int): String? = when (lower) {
        0x0131 -> "i" // dotless i
        0x00F8 -> "o" // o with a stroke
        0x0111, 0x00F0 -> "d"
        0x0142 -> "l"
        0x00DF -> "ss"
        0x00E6 -> "ae"
        0x0153 -> "oe"
        0x00FE -> "th"
        else -> null
    }

    private const val APOSTROPHE = '\''.code
    private const val CURLY_APOSTROPHE = 0x2019

    /** What a word is worth in a title, and in an artist's name. */
    private const val TITLE_WEIGHT = 1f
    private const val ARTIST_WEIGHT = 0.9f

    /** Below this, a word or a song doesn't count as a match. */
    private const val MIN_SCORE = 0.45f

    /** Words typed in part: at least this many letters, then it scores more the more is typed. */
    private const val PREFIX_MIN = 3
    private const val PREFIX_SCORE = 0.75f

    /** A piece inside a word, which is likelier a match the longer it is. */
    private const val INSIDE_MIN = 4
    private const val INSIDE_SCORE = 0.6f

    /** Words with a letter or two off: from this length one, from [LONG_WORD] two. */
    private const val TYPO_MIN = 4
    private const val LONG_WORD = 8
    private const val ONE_EDIT_SCORE = 0.6f
    private const val TWO_EDITS_SCORE = 0.5f

    /** The query's letters, run together, inside a title or an artist: "velo tarski" in "Velotarski". */
    private const val LETTERS_MIN = 3
    private const val LETTERS_SCORE = 0.8f

    /**
     * The whole query's letters a few off the title's: one more for every [LETTERS_PER_EDIT] letters,
     * up to [LETTERS_OFF_MAX_EDITS], for queries of at least [LETTERS_OFF_MIN] letters.
     */
    private const val LETTERS_OFF_MIN = 8
    private const val LETTERS_PER_EDIT = 6
    private const val LETTERS_OFF_MAX_EDITS = 3
    private const val LETTERS_OFF_SCORE = 0.7f

    /** A query word that is all the letters of a title or an artist: "tnt" for "T.N.T.". */
    private const val RUN_TOGETHER_SCORE = 0.9f
}
