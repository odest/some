package dev.odest.some.youtube

import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import okhttp3.Request
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Talks to YouTube Music over the network, to check that InnerTubeX works from this app. */
class YouTubeMusicTest {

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
