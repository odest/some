package dev.odest.some.youtube

import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import okhttp3.Request
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.util.Locale

/** Talks to YouTube Music over the network, to check that the core works from this app. */
class YouTubeMusicTest {

    /** YouTube Music only shows songs on its home page to those whose region it knows. */
    @Before
    fun speakInARegion() = Locale.setDefault(Locale.US)

    /** A song that is surely on YouTube Music today, so no real name is written here. */
    private suspend fun trendingSong(): MusicTrack =
        YouTubeMusic.explore().filterIsInstance<MusicShelf.Songs>().first().tracks.first()

    @Test
    fun trendingSongsHavePlayableAudio() = runBlocking {
        val songs = YouTubeMusic.explore().filterIsInstance<MusicShelf.Songs>().first().tracks
        songs.forEach(::println)
        assertTrue("No trending songs", songs.isNotEmpty())

        val stream = YouTubeMusic.audioStream(songs.first().videoId)
        println("client=${stream.clientName} mime=${stream.mimeType} boundedRange=${stream.requireBoundedRange} expires=${stream.expiresAtMs}")

        val request = Request.Builder()
            .url(stream.url)
            .apply { stream.headers.forEach { (name, value) -> header(name, value) } }
            .header("Range", "bytes=0-65535")
            .build()
        OkHttpClient().newCall(request).execute().use { response ->
            assertTrue("Audio request answered HTTP ${response.code}", response.isSuccessful)
            assertTrue("Audio response was empty", response.body.bytes().isNotEmpty())
        }
    }

    @Test
    fun homeHasMoodsAndShelves() = runBlocking {
        val home = YouTubeMusic.home()
        home.moods.forEach { println("mood ${it.title}") }
        home.shelves.forEach { println("shelf ${it.title}: ${it::class.simpleName}") }
        assertTrue("No moods", home.moods.isNotEmpty())
        assertTrue("No song shelf", home.shelves.any { it is MusicShelf.Songs })

        val mood = YouTubeMusic.home(home.moods.first())
        println("${home.moods.first().title}: ${mood.shelves.map { it.title }}")
        assertTrue("Mood has no shelves", mood.shelves.isNotEmpty())
    }

    @Test
    fun playlistOnShelfPlays() = runBlocking {
        val collection = (YouTubeMusic.home().shelves + YouTubeMusic.explore())
            .filterIsInstance<MusicShelf.Collections>()
            .first().collections.first()
        val first = YouTubeMusic.playlist(collection.playlistId)
        println("${collection.title} (${collection.playlistId}): ${first.tracks.size} songs, more=${first.hasNext}")
        assertTrue("Playlist is empty", first.tracks.isNotEmpty())
        if (first.hasNext) {
            val second = YouTubeMusic.radioAfter(first)
            println("page 2: ${second.tracks.size} songs")
            assertTrue("Playlist's second page is empty", second.tracks.isNotEmpty())
        }
    }

    @Test
    fun searchFindsSongsAcrossPages() = runBlocking {
        val artist = checkNotNull(trendingSong().artists) { "The trending song has no artist" }
        val first = YouTubeMusic.search(artist)
        first.tracks.forEach(::println)
        assertTrue("No songs found", first.tracks.isNotEmpty())
        assertTrue("Songs have no duration", first.tracks.all { it.durationSeconds != null })
        assertTrue("No next page", first.hasNext)

        val second = YouTubeMusic.searchAfter(first)
        println("page 2: ${second.tracks.size} songs, more=${second.hasNext}")
        assertTrue("Second page is empty", second.tracks.isNotEmpty())
    }

    @Test
    fun allSearchComesInSectionsByKind() = runBlocking {
        val artist = checkNotNull(trendingSong().artists) { "The trending song has no artist" }
        val sections = YouTubeMusic.searchAll(artist)
        sections.forEach { section -> println("${section.kind}: ${section.items.map { it::class.simpleName }}") }
        assertTrue("No sections", sections.isNotEmpty())
        val kinds = sections.map { it.kind }
        assertEquals("A kind comes in two sections", kinds.size, kinds.toSet().size)
        assertTrue("No songs", MusicSearchSection.Kind.SONGS in kinds)
        val keys = sections.flatMap { section -> section.items.map { it.key } }
        assertEquals("A result shows twice", keys.size, keys.toSet().size)
    }

    @Test
    fun albumSongsNameTheirAlbumAndShowItsCover() = runBlocking {
        val albums = YouTubeMusic.explore().filterIsInstance<MusicShelf.Collections>()
            .flatMap { it.collections }
            .filter { it.playlistId.startsWith("OLAK5uy_") }
            .take(5)
        assertTrue("No albums", albums.isNotEmpty())
        for (album in albums) {
            val tracks = YouTubeMusic.playlist(album.playlistId, album.title, album.thumbnailUrl).tracks
            assertTrue("${album.title} is empty", tracks.isNotEmpty())
            tracks.forEach {
                assertEquals("${it.title} names another album", album.title, it.album)
                // Not a frame of the song's music video.
                assertFalse("${it.title} shows a video frame", it.artworkUrl.orEmpty().contains("i.ytimg.com"))
            }
        }
    }

    @Test
    fun aSongLookedUpByIdNamesItsAlbum() = runBlocking {
        // Results of every kind leave the album out; a download looks it up by the song's id.
        val songs = YouTubeMusic.search(trendingSong().title).tracks.filter { it.album != null }.take(3)
        assertTrue("No songs with an album", songs.isNotEmpty())
        songs.forEach { assertEquals("${it.title} names another album", it.album, YouTubeMusic.track(it.videoId).album) }
    }

    @Test
    fun aResultReadsTheSameInItsSectionAndUnderItsChip() = runBlocking {
        val query = checkNotNull(trendingSong().artists) { "The trending song has no artist" }
        // The length, which a video's line has only under its chip, shows on the cover instead.
        fun line(item: MusicSearchItem): String? = when (item) {
            is MusicSearchItem.Video -> item.subtitle?.split(" • ")?.filterNot { Regex("\\d+(:\\d{2})+").matches(it) }
                ?.joinToString(" • ")
            is MusicSearchItem.Collection -> item.collection.subtitle
            is MusicSearchItem.Artist -> item.artist.subtitle
            is MusicSearchItem.Podcast -> item.subtitle
            is MusicSearchItem.Song -> item.track.artists
        }
        val sections = YouTubeMusic.searchAll(query).filter { it.kind != MusicSearchSection.Kind.TOP_RESULT }
        var compared = 0
        for (section in sections) {
            val underChip = YouTubeMusic.search(query, section.kind).items.associateBy { it.key }
            for (item in section.items) {
                val same = underChip[item.key] ?: continue
                assertEquals("${section.kind} ${item.key} reads differently", line(same), line(item))
                compared++
            }
        }
        assertTrue("Nothing shows in both", compared > 0)
    }

    @Test
    fun songsOfTheSongsChipNameTheirArtist() = runBlocking {
        val song = trendingSong()
        val artist = checkNotNull(song.artistLinks.firstOrNull()) { "The trending song has no artist" }
        val songs = YouTubeMusic.search(artist.name, MusicSearchSection.Kind.SONGS).items
            .filterIsInstance<MusicSearchItem.Song>()
        assertTrue("No songs", songs.isNotEmpty())
        // Not their album, which follows the artists in a list of one kind.
        songs.forEach { assertTrue("${it.track.title} names no artist", it.track.artistLinks.isNotEmpty()) }
        songs.forEach {
            val names = it.track.artistLinks.map { link -> link.name }
            assertEquals("${it.track.title} names others as its artists", names.joinToString(", "), it.track.artists)
        }
    }

    @Test
    fun songsBelowAnArtistsBestMatchNameTheArtist() = runBlocking {
        val artist = checkNotNull(trendingSong().artists) { "The trending song has no artist" }
        val top = YouTubeMusic.searchAll(artist).first().items
        val card = top.firstOrNull() as? MusicSearchItem.Artist ?: return@runBlocking println("Best match isn't an artist")
        val songs = top.filterIsInstance<MusicSearchItem.Song>()
        songs.forEach { println("${it.track.title}: artists=${it.track.artists} album=${it.track.album}") }
        assertTrue("No songs below the best match", songs.isNotEmpty())
        // Not the kind of result, which YouTube Music writes first in a mixed list.
        songs.forEach { song ->
            assertTrue(
                "${song.track.title} names ${song.track.artists} as its artist",
                song.track.artists.orEmpty().contains(card.artist.name, ignoreCase = true),
            )
        }
    }

    @Test
    fun searchOfOneKindFindsOnlyThatKindAcrossPages() = runBlocking {
        val artist = checkNotNull(trendingSong().artists) { "The trending song has no artist" }
        val expected = mapOf(
            MusicSearchSection.Kind.SONGS to MusicSearchItem.Song::class,
            MusicSearchSection.Kind.VIDEOS to MusicSearchItem.Video::class,
            MusicSearchSection.Kind.ALBUMS to MusicSearchItem.Collection::class,
            MusicSearchSection.Kind.PLAYLISTS to MusicSearchItem.Collection::class,
            MusicSearchSection.Kind.ARTISTS to MusicSearchItem.Artist::class,
            MusicSearchSection.Kind.PODCASTS to MusicSearchItem.Podcast::class,
        )
        expected.forEach { (kind, type) ->
            // An artist seldom has podcasts.
            val query = if (kind == MusicSearchSection.Kind.PODCASTS) "podcast" else artist
            val first = YouTubeMusic.search(query, kind)
            println("$kind: ${first.items.size} results, more=${first.hasNext}, first=${first.items.firstOrNull()}")
            assertTrue("No $kind found", first.items.isNotEmpty())
            assertTrue("$kind has other kinds", first.items.all { type.isInstance(it) })
        }
        val first = YouTubeMusic.search(artist, MusicSearchSection.Kind.ALBUMS)
        assertTrue("Albums found playlists", first.items.all { (it as MusicSearchItem.Collection).isAlbum })
        val songs = YouTubeMusic.search(artist, MusicSearchSection.Kind.SONGS)
        assertTrue("No next page of songs", songs.hasNext)
        val second = YouTubeMusic.searchAfter(songs)
        println("songs page 2: ${second.items.size}, more=${second.hasNext}")
        assertTrue("Second page of songs is empty", second.items.isNotEmpty())
    }

    @Test
    fun findsSongByVideoId() = runBlocking {
        val song = trendingSong()
        val found = YouTubeMusic.search(listOfNotNull(song.title, song.artists).joinToString(" ")).tracks.first()
        val track = YouTubeMusic.track(found.videoId)
        println(track)
        assertEquals(found.videoId, track.videoId)
        assertEquals(found.title, track.title)
        assertTrue("No artists", track.artists != null)
    }

    @Test
    fun artistOfTrendingSongHasPage() = runBlocking<Unit> {
        val link = YouTubeMusic.explore().filterIsInstance<MusicShelf.Songs>().first().tracks
            .firstNotNullOf { it.artistLinks.firstOrNull() }
        val artist = YouTubeMusic.artist(link.browseId)
        println("${artist.name}: picture=${artist.pictureUrl} audience=${artist.audience}")
        artist.sections.forEach { println("section ${it.title}: ${it::class.simpleName}") }
        assertEquals(link.name, artist.name)
        assertTrue("No top songs", artist.sections.any { it is ArtistSection.TopSongs })

        val shuffle = checkNotNull(artist.shuffle) { "No shuffle" }
        val shuffled = YouTubeMusic.watch(shuffle)
        println("shuffle: ${shuffled.tracks.size} songs")
        assertTrue("Shuffle is empty", shuffled.tracks.isNotEmpty())
        artist.mix?.let { assertTrue("Mix is empty", YouTubeMusic.watch(it).tracks.isNotEmpty()) }

        val topSongs = artist.sections.filterIsInstance<ArtistSection.TopSongs>().first()
        topSongs.playlistId?.let { assertTrue("All songs is empty", YouTubeMusic.playlist(it).tracks.isNotEmpty()) }
    }

    /** The assistant finds an artist by name through the song search, as play_artist does. */
    @Test
    fun songSearchLinksToArtistByName() = runBlocking<Unit> {
        val link = YouTubeMusic.explore().filterIsInstance<MusicShelf.Songs>().first().tracks
            .firstNotNullOf { it.artistLinks.firstOrNull() }
        val found = YouTubeMusic.search(link.name).tracks.flatMap { it.artistLinks }
        println("${link.name}: ${found.distinct()}")
        assertTrue("The search doesn't link to ${link.name}", found.any { it.browseId == link.browseId })
    }

    @Test
    fun radioContinues() = runBlocking {
        val seed = trendingSong()
        val first = YouTubeMusic.radio(seed.videoId)
        println("radio for ${seed.title}:")
        first.tracks.forEach(::println)
        assertTrue("Radio is empty", first.tracks.isNotEmpty())
        assertTrue("Radio plays its own song again", first.tracks.none { it.videoId == seed.videoId })
        assertTrue("Radio has no next page", first.hasNext)

        val second = YouTubeMusic.radioAfter(first)
        println("radio page 2: ${second.tracks.size} songs, more=${second.hasNext}")
        assertTrue("Radio's second page is empty", second.tracks.isNotEmpty())
    }
}
