package dev.odest.some.search

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.searchDataStore: DataStore<Preferences> by preferencesDataStore(name = "search")

/** Past searches, newest first, kept on the device. */
class SearchHistory(context: Context) {

    private val store = context.applicationContext.searchDataStore

    val entries: Flow<List<String>> = store.data.map { it.entries() }

    /** Puts [query] first, removing an earlier copy of it. */
    suspend fun add(query: String) {
        store.edit { prefs ->
            val rest = prefs.entries().filterNot { it.equals(query, ignoreCase = true) }
            prefs[KEY] = (listOf(query) + rest).take(MAX_ENTRIES).joinToString(SEPARATOR)
        }
    }

    suspend fun remove(query: String) {
        store.edit { prefs ->
            prefs[KEY] = prefs.entries().filterNot { it == query }.joinToString(SEPARATOR)
        }
    }

    suspend fun clear() {
        store.edit { it.remove(KEY) }
    }

    private fun Preferences.entries(): List<String> =
        this[KEY]?.split(SEPARATOR)?.filter(String::isNotEmpty).orEmpty()

    private companion object {
        val KEY = stringPreferencesKey("history")

        /** Queries are single lines, so a line break can separate them. */
        const val SEPARATOR = "\n"

        /** The oldest searches drop off beyond this. */
        const val MAX_ENTRIES = 50
    }
}
