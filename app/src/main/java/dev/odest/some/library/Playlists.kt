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
    fun create(name: String, first: T? = null): String {
        val id = UUID.randomUUID().toString()
        launchUpdate { it + Playlist(id, name, listOfNotNull(first)) }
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
    fun set(id: String, item: T, inList: Boolean) = launchUpdate { current ->
        current.map { playlist ->
            val has = playlist.items.any { idOf(it) == idOf(item) }
            when {
                playlist.id != id || has == inList -> playlist
                inList -> playlist.copy(items = playlist.items + item)
                else -> playlist.copy(items = playlist.items.filterNot { idOf(it) == idOf(item) })
            }
        }
    }

    /** Takes the item with [itemId] out of every playlist, as when its file is deleted. */
    fun removeEverywhere(itemId: String) = launchUpdate { current ->
        current.map { playlist -> playlist.copy(items = playlist.items.filterNot { idOf(it) == itemId }) }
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
