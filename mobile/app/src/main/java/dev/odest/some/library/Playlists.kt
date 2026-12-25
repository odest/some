package dev.odest.some.library

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dev.odest.some.music.LikedSong
import dev.odest.some.player.KeptVideo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import java.util.UUID

/**
 * A playlist made in Some: its [name] and what was saved to it, in the order it was saved.
 *
 * @param id Made up when the playlist is made; it stays the same when the playlist is renamed.
 */
@Serializable
data class Playlist<T>(val id: String, val name: String, val items: List<T> = emptyList())

private val Context.musicPlaylistsDataStore: DataStore<Preferences> by preferencesDataStore(name = "music_playlists")
private val Context.videoPlaylistsDataStore: DataStore<Preferences> by preferencesDataStore(name = "video_playlists")

/**
 * The playlists of one kind made in Some, kept on the device in the order they were made. The
 * changes don't wait: they are kept even if the menu or screen that made them closes at once.
 */
sealed class Playlists<T>(
    private val store: DataStore<Preferences>,
    itemSerializer: KSerializer<T>,
    private val idOf: (T) -> String,
) {
    private val serializer = ListSerializer(Playlist.serializer(itemSerializer))

    val playlists: Flow<List<Playlist<T>>> = store.data.map(::decode)

    /** Makes a playlist named [name], with [first] in it if given, and gives its ID. */
    fun create(name: String, first: T? = null): String = create(name, listOfNotNull(first))

    /** Makes a playlist named [name] with [items] in it, in their order, and gives its ID. */
    fun create(name: String, items: List<T>): String {
        val id = UUID.randomUUID().toString()
        launchUpdate { it + Playlist(id, name, items.distinctBy(idOf)) }
        return id
    }

    fun rename(id: String, name: String) = launchUpdate { current ->
        current.map { if (it.id == id) it.copy(name = name) else it }
    }

    fun delete(id: String) = launchUpdate { current -> current.filterNot { it.id == id } }

    /**
     * Adds [item] to the playlist with [id], after what is in it, or takes it out. An item already
     * in it keeps its place.
     */
    fun set(id: String, item: T, inList: Boolean) = set(id, listOf(item), inList)

    /**
     * Adds [items] to the playlist with [id], in their order after what is in it, or takes them
     * out. Items already in it keep their places.
     */
    fun set(id: String, items: List<T>, inList: Boolean) = launchUpdate { current ->
        val ids = items.mapTo(HashSet(), idOf)
        current.map { playlist ->
            when {
                playlist.id != id -> playlist
                inList -> {
                    val has = playlist.items.mapTo(HashSet(), idOf)
                    playlist.copy(items = playlist.items + items.distinctBy(idOf).filterNot { idOf(it) in has })
                }
                else -> playlist.copy(items = playlist.items.filterNot { idOf(it) in ids })
            }
        }
    }

    /** Takes the item with [itemId] out of every playlist, as when its file is deleted. */
    fun removeEverywhere(itemId: String) = removeEverywhere(listOf(itemId))

    /** Takes the items with [itemIds] out of every playlist, as when their files are deleted. */
    fun removeEverywhere(itemIds: Collection<String>) = launchUpdate { current ->
        val ids = itemIds.toHashSet()
        current.map { playlist -> playlist.copy(items = playlist.items.filterNot { idOf(it) in ids }) }
    }

    /** Has every playlist that [item] is in show it as it is now. */
    fun replaceEverywhere(item: T) = launchUpdate { current ->
        val id = idOf(item)
        current.map { playlist -> playlist.copy(items = playlist.items.map { if (idOf(it) == id) item else it }) }
    }

    private fun launchUpdate(transform: (List<Playlist<T>>) -> List<Playlist<T>>) {
        scope.launch {
            store.edit { prefs -> prefs[KEY] = json.encodeToString(serializer, transform(decode(prefs))) }
        }
    }

    private fun decode(prefs: Preferences): List<Playlist<T>> =
        prefs[KEY]?.let { json.decodeFromString(serializer, it) }.orEmpty()

    private companion object {
        val KEY = stringPreferencesKey("items")
        val json = Json { ignoreUnknownKeys = true }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    }
}

/** Playlists of songs, from YouTube Music or the device, as the liked songs keep them. */
class MusicPlaylists(context: Context) :
    Playlists<LikedSong>(context.applicationContext.musicPlaylistsDataStore, LikedSong.serializer(), LikedSong::id)

/** Playlists of videos, from YouTube or the device, as the app's other video lists keep them. */
class VideoPlaylists(context: Context) :
    Playlists<KeptVideo>(context.applicationContext.videoPlaylistsDataStore, KeptVideo.serializer(), KeptVideo::id)
