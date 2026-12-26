package dev.odest.some.youtube

import android.content.Context
import dev.odest.some.core.KeptList
import dev.odest.some.library.SharedLibrary
import dev.odest.some.library.collectionId
import dev.odest.some.library.toCollection
import dev.odest.some.library.toPlaylist
import dev.odest.some.library.toSaved
import kotlinx.coroutines.flow.Flow

/** Which side of the app a saved collection belongs to; music and video collections stay apart. */
enum class SavedKind { MUSIC, VIDEO }

/**
 * An album, playlist or podcast kept in the library: enough to show it and open its page again.
 *
 * @param id A music collection's playlist ID, or a video playlist's address.
 * @param videoCount How many videos a video playlist had when saved, if known.
 * @param squareThumbnail Whether a video playlist's cover is square, such as a podcast's.
 * @param channelUrl The channel that made a video playlist, if known.
 * @param artistLinks The artists a music collection's subtitle names.
 */
data class SavedCollection(
    val kind: SavedKind,
    val id: String,
    val title: String,
    val subtitle: String?,
    val thumbnailUrl: String?,
    val videoCount: Long? = null,
    val squareThumbnail: Boolean = false,
    val channelUrl: String? = null,
    val artistLinks: List<MusicArtistLink> = emptyList(),
)

/** [collection] as a saved music collection. */
fun savedMusic(collection: MusicCollection) = SavedCollection(
    kind = SavedKind.MUSIC,
    id = collection.playlistId,
    title = collection.title,
    subtitle = collection.subtitle,
    thumbnailUrl = collection.thumbnailUrl,
    artistLinks = collection.artistLinks,
)

/** A saved music collection as the app shows and opens it. */
fun SavedCollection.toMusicCollection() = MusicCollection(id, title, subtitle, thumbnailUrl, artistLinks)

/**
 * The collections saved from YouTube and YouTube Music, kept on the device. Those of each kind are
 * in the order they were saved.
 */
class SavedCollections(private val context: Context) {

    val items: Flow<List<SavedCollection>> =
        SharedLibrary.watch(context) { savedMusic().map { it.toSaved() } + savedVideos().map { it.toSaved() } }

    /** Saves [collection], after the others, unless it is already saved. */
    suspend fun add(collection: SavedCollection) = SharedLibrary.ask(context) {
        when (collection.kind) {
            SavedKind.MUSIC -> saveMusic(listOf(collection.toCollection()))
            SavedKind.VIDEO -> saveVideos(listOf(collection.toPlaylist()))
        }
    }

    /** Removes the collection of [kind] with [id]. */
    suspend fun remove(kind: SavedKind, id: String) = remove(kind, setOf(id))

    /** Removes the collections of [kind] with [ids] at once. */
    suspend fun remove(kind: SavedKind, ids: Set<String>) = SharedLibrary.ask(context) {
        val list = when (kind) {
            SavedKind.MUSIC -> KeptList.SavedMusic
            SavedKind.VIDEO -> KeptList.SavedVideos
        }
        take(listOf(list), ids.map { collectionId(kind, it) })
    }
}
