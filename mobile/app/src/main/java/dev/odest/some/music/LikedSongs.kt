package dev.odest.some.music

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dev.odest.some.youtube.MusicArtistLink
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * A liked song, from YouTube Music or the device: enough to show it and queue it again.
 *
 * @param id The song's media ID, as it is queued: a YouTube Music song's "ytmusic:" address or a
 *   file's MediaStore address.
 * @param artworkUrl A YouTube Music song's cover; a file's comes from MediaStore.
 * @param albumId A file's album in MediaStore, for its cover.
 */
@Serializable
data class LikedSong(
    val id: String,
    val title: String,
    val artist: String?,
    val artworkUrl: String? = null,
    val durationMs: Long? = null,
    val albumId: Long = 0,
    val artistLinks: List<MusicArtistLink> = emptyList(),
)

private val Context.likedSongsDataStore: DataStore<Preferences> by preferencesDataStore(name = "liked_songs")

/** The songs liked in Some, kept on the device in the order they were liked. */
class LikedSongs(context: Context) {

    private val store = context.applicationContext.likedSongsDataStore

    val items: Flow<List<LikedSong>> = store.data.map(::decode)

    /** Likes [song], after the others, unless it is already liked. */
    suspend fun add(song: LikedSong) = update { current ->
        if (current.any { it.id == song.id }) current else current + song
    }

    /** Takes the like back from the song with [id]. */
    suspend fun remove(id: String) = update { current -> current.filterNot { it.id == id } }

    /**
     * Likes [song] or takes the like back, without waiting: the change is kept even if the menu
     * or screen that made it closes at once.
     */
    fun set(song: LikedSong, liked: Boolean) {
        scope.launch { if (liked) add(song) else remove(song.id) }
    }

    /** Likes [songs], in their order after the others, or takes the like back from them, as [set]. */
    fun set(songs: List<LikedSong>, liked: Boolean) {
        val ids = songs.mapTo(HashSet()) { it.id }
        scope.launch {
            update { current ->
                if (liked) current + songs.distinctBy { it.id }.filter { song -> current.none { it.id == song.id } }
                else current.filterNot { it.id in ids }
            }
        }
    }

    /** Shows [song] as it is now, if it is liked. */
    fun replace(song: LikedSong) {
        scope.launch { update { current -> current.map { if (it.id == song.id) song else it } } }
    }

    private suspend fun update(transform: (List<LikedSong>) -> List<LikedSong>) {
        store.edit { prefs -> prefs[KEY] = json.encodeToString(transform(decode(prefs))) }
    }

    private fun decode(prefs: Preferences): List<LikedSong> =
        prefs[KEY]?.let { json.decodeFromString<List<LikedSong>>(it) }.orEmpty()

    private companion object {
        val KEY = stringPreferencesKey("items")
        val json = Json { ignoreUnknownKeys = true }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    }
}
