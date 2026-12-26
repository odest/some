package dev.odest.some.settings

import android.content.Context
import android.util.Log
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dev.odest.some.core.CoreException
import dev.odest.some.youtube.SharedCore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.util.concurrent.TimeUnit

private val Context.updatesDataStore: DataStore<Preferences> by preferencesDataStore(name = "updates")

/** How long an answer holds. */
private val FreshMs = TimeUnit.DAYS.toMillis(1)

/** A version of the app newer than this one, such as "1.2.3", and the address of its [page]. */
@Serializable
data class NewVersion(val name: String, val page: String)

/**
 * What is known of newer versions.
 *
 * @property askedBy The version of the app that asked. What it found says nothing to another one.
 * @property askedAt When it did, in milliseconds since 1970.
 * @property told The last version the user was told of.
 * @property closed The last version the user closed the card of.
 */
@Serializable
data class KnownUpdates(
    val askedBy: String = "",
    val askedAt: Long = 0,
    val found: NewVersion? = null,
    val told: String? = null,
    val closed: String? = null,
) {
    /** Whether the last answer is new enough to go by. A clock set back makes it look like it is to come. */
    fun isFresh(now: Long = System.currentTimeMillis()): Boolean = now - askedAt in 0..<FreshMs

    /** What of this [version] of the app can go by. */
    fun readBy(version: String): KnownUpdates =
        if (askedBy == version) this else copy(askedBy = version, askedAt = 0, found = null)

    /** The version Settings shows on top, and a dot leads to: one whose card isn't closed. */
    val news: NewVersion? get() = found?.takeIf { it.name != closed }
}

/**
 * Whether there is a newer version of the app. It isn't installed from here: the user is only told of
 * it, and led to its page.
 */
class AppUpdates(context: Context) {

    private val context = context.applicationContext
    private val store = this.context.updatesDataStore
    private val announced = AppSettings(context).announcesUpdates

    /** The version of this app, such as "1.2.3". */
    val version: String =
        this.context.packageManager.getPackageInfo(this.context.packageName, 0).versionName.orEmpty()

    val known: Flow<KnownUpdates> = store.data.map { it.known() }

    /** The new version to tell of, or null if there is none or the user doesn't want to hear of one. */
    val news: Flow<NewVersion?> = combine(known, announced) { known, on -> known.news.takeIf { on } }

    /** The same until the user is told of it once. */
    val untold: Flow<NewVersion?> =
        combine(known, announced) { known, on -> known.news.takeIf { on && it?.name != known.told } }

    /** Looks for a new version if the user wants to hear of one and hasn't since yesterday. */
    suspend fun lookIfDue() {
        if (announced.first() && !known.first().isFresh()) look()
    }

    /**
     * Looks for a new version, and says whether there was an answer.
     *
     * @param pressed Whether the user asked for it. They see what comes of it where they did, and
     *   don't have to be told.
     */
    suspend fun look(pressed: Boolean = false): Boolean {
        val found = try {
            SharedCore.ask { newer(version) }
        } catch (e: CoreException) {
            Log.w(TAG, "Couldn't look for a new version", e)
            return false
        }
        change { known ->
            known.copy(
                askedAt = System.currentTimeMillis(),
                found = found?.let { NewVersion(it.version, it.page) },
                told = if (pressed && found != null) found.version else known.told,
            )
        }
        return true
    }

    /** Remembers that the user was told of [version]. */
    suspend fun tell(version: NewVersion) = change { it.copy(told = version.name) }

    /** Closes the card of [version], until there is another one. */
    suspend fun close(version: NewVersion) = change { it.copy(closed = version.name) }

    private suspend fun change(change: (KnownUpdates) -> KnownUpdates) {
        store.edit { it[KNOWN] = Json.encodeToString(change(it.known())) }
    }

    private fun Preferences.known(): KnownUpdates {
        val known = this[KNOWN]?.let { runCatching { json.decodeFromString<KnownUpdates>(it) }.getOrNull() }
        return (known ?: KnownUpdates()).readBy(version)
    }

    private companion object {
        const val TAG = "AppUpdates"
        val KNOWN = stringPreferencesKey("known")
        val json = Json { ignoreUnknownKeys = true }
    }
}
