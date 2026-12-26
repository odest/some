package dev.odest.some.library

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.KeptList
import dev.odest.some.core.NamedPlaylist
import dev.odest.some.core.UserLibrary
import dev.odest.some.music.LikedSong
import dev.odest.some.player.KeptVideo
import dev.odest.some.youtube.MusicArtistLink
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.youtube.SavedKind
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.UUID

/** Keeps things through the bridge, which the JVM's tests can't load, and reads them as the app has them. */
@RunWith(AndroidJUnit4::class)
class UserLibraryTest {

    private val folder = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "library-test")
    private val file = File(folder, "library.db").path

    @After
    fun remove() {
        folder.deleteRecursively()
    }

    private fun <T> library(use: (UserLibrary) -> T): T = UserLibrary(file).use(use)

    @Test
    fun songsStayAsTheyWere() {
        val songs = listOf(
            LikedSong(
                id = "ytmusic:aaaaaaaaaaa",
                title = "Example",
                // Only one of them has a page, and its name has a comma.
                artist = "Someone, One, Two & Three, Another",
                artworkUrl = "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj",
                durationMs = 200_000,
                artistLinks = listOf(MusicArtistLink("UC1", "One, Two & Three")),
            ),
            LikedSong("ytmusic:bbbbbbbbbbb", "No artist", artist = null),
            LikedSong("content://media/external/audio/media/12", "A file", "Someone", durationMs = 3_000, albumId = 7),
        )
        library { it.keepSongs(KeptList.LikedSongs, songs.map(LikedSong::toKept)) }
        assertEquals(songs, library { it.songs(KeptList.LikedSongs) }.map { it.toLikedSong() })
        library { library ->
            library.take(listOf(KeptList.LikedSongs), songs.drop(1).map { songId(it.id) })
            assertEquals(songs.take(1), library.songs(KeptList.LikedSongs).map { it.toLikedSong() })
        }
    }

    @Test
    fun videosStayAsTheyWere() {
        val videos = listOf(
            KeptVideo(
                id = "https://www.youtube.com/watch?v=aaaaaaaaaaa",
                title = "Example",
                channelName = "Someone",
                channelUrl = "https://www.youtube.com/channel/UC1",
                thumbnailUrl = "https://i.ytimg.com/vi/aaaaaaaaaaa/hqdefault.jpg",
                durationSeconds = 90,
            ),
            KeptVideo("content://media/external/video/media/12", "A file", durationSeconds = 3, mediaId = 12),
        )
        val playlist = NamedPlaylist(UUID.randomUUID().toString(), "Mine")
        library {
            it.makePlaylist(true, playlist)
            it.keepVideos(KeptList.Playlist(playlist.id), videos.map(KeptVideo::toKept))
        }
        library { library ->
            assertEquals(listOf(playlist), library.playlists(true))
            assertEquals(emptyList<NamedPlaylist>(), library.playlists(false))
            assertEquals(videos, library.videos(KeptList.Playlist(playlist.id)).map { it.toKeptVideo() })
        }
    }

    @Test
    fun collectionsStayAsTheyWere() {
        val album = SavedCollection(
            SavedKind.MUSIC, "OLAK5uy_a", "Album", "Album • Someone", null,
            artistLinks = listOf(MusicArtistLink("UC1", "Someone")),
        )
        val playlist = SavedCollection(
            SavedKind.VIDEO, "https://www.youtube.com/playlist?list=PL1", "Playlist", "Someone", null,
            videoCount = 9, squareThumbnail = true, channelUrl = "https://www.youtube.com/channel/UC1",
        )
        val mix = SavedCollection(
            SavedKind.VIDEO, "https://www.youtube.com/watch?v=aaaaaaaaaaa&list=RDaaaaaaaaaaa", "Mix", null, null,
        )
        library { library ->
            library.saveMusic(listOf(album.toCollection()))
            library.saveVideos(listOf(playlist.toPlaylist(), mix.toPlaylist()))
            assertEquals(listOf(album), library.savedMusic().map { it.toSaved() })
            assertEquals(listOf(playlist, mix), library.savedVideos().map { it.toSaved() })
            library.take(listOf(KeptList.SavedVideos), listOf(collectionId(SavedKind.VIDEO, playlist.id)))
            assertEquals(listOf(mix), library.savedVideos().map { it.toSaved() })
        }
    }

    @Test
    fun changesOfTheListsAreToldOf() = library { library ->
        library.leave("youtube:a", 12.5)
        assertEquals(12.5, library.left("youtube:a"))
        library.leave("youtube:a", null)
        assertNull(library.left("youtube:a"))
        library.keepSongs(KeptList.LikedSongs, listOf(LikedSong("ytmusic:aaaaaaaaaaa", "Example", null).toKept()))
        assertEquals(1L, library.changedAfter(0))
        library.finish()
        assertNull(library.changedAfter(1))
    }
}
