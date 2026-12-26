package dev.odest.some.music

import android.content.Context
import dev.odest.some.core.KeptList
import dev.odest.some.library.SharedLibrary
import dev.odest.some.library.songId
import dev.odest.some.library.toKept
import dev.odest.some.library.toLikedSong
import dev.odest.some.youtube.MusicArtistLink
import kotlinx.coroutines.flow.Flow

/**
 * A liked song, from YouTube Music or the device: enough to show it and queue it again.
 *
 * @param id The song's media ID, as it is queued: a YouTube Music song's "ytmusic:" address or a
 *   file's MediaStore address.
 * @param artworkUrl A YouTube Music song's cover; a file's comes from MediaStore.
 * @param albumId A file's album in MediaStore, for its cover.
 */
data class LikedSong(
    val id: String,
    val title: String,
    val artist: String?,
    val artworkUrl: String? = null,
    val durationMs: Long? = null,
    val albumId: Long = 0,
    val artistLinks: List<MusicArtistLink> = emptyList(),
)

/** The songs liked in Some, kept on the device in the order they were liked. */
class LikedSongs(private val context: Context) {

    val items: Flow<List<LikedSong>> =
        SharedLibrary.watch(context) { songs(KeptList.LikedSongs).map { it.toLikedSong() } }

    /**
     * Likes [song], after the others unless it is already liked, or takes the like back, without
     * waiting: the change is kept even if the menu or screen that made it closes at once.
     */
    fun set(song: LikedSong, liked: Boolean) = set(listOf(song), liked)

    /** Likes [songs], in their order after the others, or takes the like back from them, as [set]. */
    fun set(songs: List<LikedSong>, liked: Boolean) {
        SharedLibrary.change(context) {
            if (liked) keepSongs(KeptList.LikedSongs, songs.map { it.toKept() })
            else take(listOf(KeptList.LikedSongs), songs.map { songId(it.id) })
        }
    }

    /** Shows [song] as it is now, if it is liked. */
    fun replace(song: LikedSong) {
        SharedLibrary.change(context) { updateSongs(listOf(KeptList.LikedSongs), listOf(song.toKept())) }
    }
}
