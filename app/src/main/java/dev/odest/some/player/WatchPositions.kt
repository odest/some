package dev.odest.some.player

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.first
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

private val Context.watchPositionsDataStore: DataStore<Preferences> by preferencesDataStore(name = "watch_positions")

/**
 * Where each video was left, kept on the device so it plays on from there next time. A video
 * watched to its end, or left in its first seconds, starts from the beginning again.
 */
class WatchPositions(context: Context) {

    private val store = context.applicationContext.watchPositionsDataStore

    /** Where the video with [key] was left, or null to start it from the beginning. */
    suspend fun positionOf(key: String): Long? =
        decode(store.data.first()).firstOrNull { it.key == key }?.positionMs

    /** Keeps [positionMs] for the video with [key], or forgets it once the video has [ended]. */
    suspend fun save(key: String, positionMs: Long, ended: Boolean) {
        val keep = !ended && positionMs >= MIN_POSITION_MS
        store.edit { prefs ->
            // The most recent first, so the oldest drop off.
            val rest = decode(prefs).filterNot { it.key == key }
            val saved = if (keep) listOf(SavedPosition(key, positionMs)) + rest else rest
            prefs[KEY] = json.encodeToString(saved.take(MAX_ENTRIES))
        }
    }

    private fun decode(prefs: Preferences): List<SavedPosition> =
        prefs[KEY]?.let { json.decodeFromString<List<SavedPosition>>(it) }.orEmpty()

    @Serializable
    private data class SavedPosition(val key: String, val positionMs: Long)

    private companion object {
        val KEY = stringPreferencesKey("positions")
        val json = Json { ignoreUnknownKeys = true }

        /** A video left before this starts from the beginning anyway. */
        const val MIN_POSITION_MS = 5_000L

        /** The videos left longest ago drop off beyond this. */
        const val MAX_ENTRIES = 200
    }
}
