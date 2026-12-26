package dev.odest.some.library

import android.content.Context
import dev.odest.some.core.KeptList
import dev.odest.some.core.NamedPlaylist
import dev.odest.some.core.UserLibrary
import dev.odest.some.music.LikedSong
import dev.odest.some.player.KeptVideo
import kotlinx.coroutines.flow.Flow
import java.util.UUID

/**
 * A playlist made in Some: its [name] and what was saved to it, in the order it was saved.
 *
 * @param id Made up when the playlist is made; it stays the same when the playlist is renamed.
 */
data class Playlist<T>(val id: String, val name: String, val items: List<T> = emptyList())

/**
 * The playlists of one kind made in Some, kept on the device in the order they were made. The
 * changes don't wait: they are kept even if the menu or screen that made them closes at once.
 */
sealed class Playlists<T>(
    protected val context: Context,
    /** Whether they are of videos rather than of songs. */
    private val videos: Boolean,
) {
    val playlists: Flow<List<Playlist<T>>> = SharedLibrary.watch(context) {
        playlists(videos).map { Playlist(it.id, it.name, items(KeptList.Playlist(it.id))) }
    }

    /** What is in [list] of the library. */
    internal abstract fun UserLibrary.items(list: KeptList): List<T>

    /** Adds [items] to [list] of the library. */
    internal abstract fun UserLibrary.keep(list: KeptList, items: List<T>)

    /** The ID in the library of the item with [id]. */
    internal abstract fun keptId(id: String): String

    internal abstract fun idOf(item: T): String

    /** Makes a playlist named [name], with [first] in it if given, and gives its ID. */
    fun create(name: String, first: T? = null): String = create(name, listOfNotNull(first))

    /** Makes a playlist named [name] with [items] in it, in their order, and gives its ID. */
    fun create(name: String, items: List<T>): String {
        val id = UUID.randomUUID().toString()
        SharedLibrary.change(context) {
            makePlaylist(videos, NamedPlaylist(id, name))
            keep(KeptList.Playlist(id), items)
        }
        return id
    }

    fun rename(id: String, name: String) {
        SharedLibrary.change(context) { renamePlaylist(videos, NamedPlaylist(id, name)) }
    }

    fun delete(id: String) {
        SharedLibrary.change(context) { deletePlaylist(videos, id) }
    }

    /**
     * Adds [item] to the playlist with [id], after what is in it, or takes it out. An item already
     * in it keeps its place.
     */
    fun set(id: String, item: T, inList: Boolean) = set(id, listOf(item), inList)

    /**
     * Adds [items] to the playlist with [id], in their order after what is in it, or takes them
     * out. Items already in it keep their places.
     */
    fun set(id: String, items: List<T>, inList: Boolean) {
        val list = KeptList.Playlist(id)
        SharedLibrary.change(context) {
            if (inList) keep(list, items) else take(listOf(list), items.map { keptId(idOf(it)) })
        }
    }

    /** Takes the item with [itemId] out of every playlist, as when its file is deleted. */
    fun removeEverywhere(itemId: String) = removeEverywhere(listOf(itemId))

    /** Takes the items with [itemIds] out of every playlist, as when their files are deleted. */
    fun removeEverywhere(itemIds: Collection<String>) {
        SharedLibrary.change(context) { take(all(), itemIds.map(::keptId)) }
    }

    /** What is in each of the playlists. */
    internal fun UserLibrary.all(): List<KeptList> = playlists(videos).map { KeptList.Playlist(it.id) }
}

/** Playlists of songs, from YouTube Music or the device, as the liked songs keep them. */
class MusicPlaylists(context: Context) : Playlists<LikedSong>(context, videos = false) {

    /** Has every playlist that [song] is in show it as it is now. */
    fun replaceEverywhere(song: LikedSong) {
        SharedLibrary.change(context) { updateSongs(all(), listOf(song.toKept())) }
    }

    override fun UserLibrary.items(list: KeptList) = songs(list).map { it.toLikedSong() }
    override fun UserLibrary.keep(list: KeptList, items: List<LikedSong>) = keepSongs(list, items.map { it.toKept() })
    override fun keptId(id: String) = songId(id)
    override fun idOf(item: LikedSong) = item.id
}

/** Playlists of videos, from YouTube or the device, as the app's other video lists keep them. */
class VideoPlaylists(context: Context) : Playlists<KeptVideo>(context, videos = true) {
    override fun UserLibrary.items(list: KeptList) = videos(list).map { it.toKeptVideo() }
    override fun UserLibrary.keep(list: KeptList, items: List<KeptVideo>) = keepVideos(list, items.map { it.toKept() })
    override fun keptId(id: String) = videoId(id)
    override fun idOf(item: KeptVideo) = item.id
}
