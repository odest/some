package dev.odest.some.youtube

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Which side of the app a saved collection belongs to; music and video collections stay apart. */
@Serializable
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
@Serializable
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

private val Context.savedCollectionsDataStore: DataStore<Preferences> by preferencesDataStore(name = "saved_collections")

/** The collections saved from YouTube and YouTube Music, kept on the device in the order they were saved. */
class SavedCollections(context: Context) {

    private val store = context.applicationContext.savedCollectionsDataStore

    val items: Flow<List<SavedCollection>> = store.data.map(::decode)

    /** Saves [collection], after the others, unless it is already saved. */
    suspend fun add(collection: SavedCollection) = update { current ->
        if (current.any { it.kind == collection.kind && it.id == collection.id }) current else current + collection
    }

    /** Removes the collection of [kind] with [id]. */
    suspend fun remove(kind: SavedKind, id: String) = remove(kind, setOf(id))

    /** Removes the collections of [kind] with [ids] at once. */
    suspend fun remove(kind: SavedKind, ids: Set<String>) = update { current ->
        current.filterNot { it.kind == kind && it.id in ids }
    }

    private suspend fun update(transform: (List<SavedCollection>) -> List<SavedCollection>) {
        store.edit { prefs -> prefs[KEY] = json.encodeToString(transform(decode(prefs))) }
    }

    private fun decode(prefs: Preferences): List<SavedCollection> =
        prefs[KEY]?.let { json.decodeFromString<List<SavedCollection>>(it) }.orEmpty()

    private companion object {
        val KEY = stringPreferencesKey("items")
        val json = Json { ignoreUnknownKeys = true }
    }
}
