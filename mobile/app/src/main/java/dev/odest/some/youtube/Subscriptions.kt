package dev.odest.some.youtube

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dev.odest.some.core.CoreException
import dev.odest.some.core.readSubscriptions
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.InputStream
import java.util.zip.ZipInputStream

/**
 * A subscribed YouTube channel, kept as YouTube's own Takeout keeps it, so the list can go back out
 * as `subscriptions.csv`.
 */
@Serializable
data class Subscription(val channelId: String, val name: String)

/**
 * Reads the channels out of a Google Takeout export: `subscriptions.csv`, whose name differs by
 * language, or the Takeout zip that holds it. The zip is read from its start only as far as the
 * list, since it can be large and not every app that shares a file lets it be read out of order.
 *
 * @throws CoreException.Unreadable if the file holds no subscriptions.
 */
fun parseSubscriptions(input: InputStream): List<Subscription> {
    val file = input.buffered()
    file.mark(ZIP_START.size)
    val start = ByteArray(ZIP_START.size) { file.read().toByte() }
    file.reset()
    if (!start.contentEquals(ZIP_START)) return channels(file.readBytes())

    val zip = ZipInputStream(file)
    generateSequence { zip.nextEntry }
        .filter { it.name.endsWith(".csv", ignoreCase = true) }
        .forEach { _ ->
            try {
                return channels(zip.readBytes())
            } catch (_: CoreException.Unreadable) {
                // Takeout has lists of other things too, such as comments.
            }
        }
    throw CoreException.Unreadable("No subscriptions in the zip")
}

/** What every zip starts with. */
private val ZIP_START = "PK".toByteArray()

/** The channels in the `subscriptions.csv` that [list] holds. */
private fun channels(list: ByteArray): List<Subscription> =
    readSubscriptions(list).map { Subscription(channelId = it.id, name = it.name) }

/** The address Takeout gives each channel in `subscriptions.csv`. */
private const val TAKEOUT_CHANNEL_URL = "http://www.youtube.com/channel/"

/**
 * [channels] as Google Takeout writes `subscriptions.csv`, which Some, NewPipe and LibreTube all
 * read back. Like Takeout, the names aren't quoted; the others split the line at its commas, so a
 * name with a comma comes back cut short there, but the channel itself is kept.
 */
fun subscriptionsCsv(channels: List<Subscription>): String = buildString {
    append("Channel Id,Channel Url,Channel Title\n")
    channels.forEach { channel ->
        append(channel.channelId).append(',')
        append(TAKEOUT_CHANNEL_URL).append(channel.channelId).append(',')
        append(channel.name.replace('\n', ' ')).append('\n')
    }
}

private val Context.subscriptionsDataStore: DataStore<Preferences> by preferencesDataStore(name = "subscriptions")

/**
 * The subscribed channels, kept on the device in the order they were added: imported from YouTube,
 * subscribed to in Some, or both.
 */
class Subscriptions(context: Context) {

    private val store = context.applicationContext.subscriptionsDataStore

    val channels: Flow<List<Subscription>> = store.data.map(::decode)

    /** Subscribes to [channel], after the others, unless it is already subscribed to. */
    suspend fun add(channel: Subscription) = update { current ->
        if (current.any { it.channelId == channel.channelId }) current else current + channel
    }

    /** Unsubscribes from the channel with [channelId]. */
    suspend fun remove(channelId: String) = remove(setOf(channelId))

    /** Unsubscribes from the channels with [channelIds] at once. */
    suspend fun remove(channelIds: Set<String>) = update { current ->
        current.filterNot { it.channelId in channelIds }
    }

    /**
     * Adds the channels of [imported] not yet subscribed to, after the others, so subscriptions
     * made in Some stay.
     */
    suspend fun merge(imported: List<Subscription>) = update { current ->
        val subscribed = current.mapTo(HashSet()) { it.channelId }
        current + imported.filter { it.channelId !in subscribed }
    }

    /** Drops every channel, after which Home shows live streams again. */
    suspend fun clear() {
        store.edit { it.remove(KEY) }
    }

    private suspend fun update(transform: (List<Subscription>) -> List<Subscription>) {
        store.edit { prefs -> prefs[KEY] = json.encodeToString(transform(decode(prefs))) }
    }

    private fun decode(prefs: Preferences): List<Subscription> =
        prefs[KEY]?.let { json.decodeFromString<List<Subscription>>(it) }.orEmpty()

    private companion object {
        val KEY = stringPreferencesKey("channels")
        val json = Json { ignoreUnknownKeys = true }
    }
}
