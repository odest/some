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
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.exceptions.ExtractionException
import org.schabi.newpipe.extractor.services.youtube.extractors.YoutubeSubscriptionExtractor
import java.io.InputStream

/**
 * A subscribed YouTube channel, kept as YouTube's own Takeout keeps it, so the list can go back out
 * as `subscriptions.csv`.
 */
@Serializable
data class Subscription(val channelId: String, val name: String)

/**
 * Reads the channels out of a Google Takeout export with NewPipe Extractor: `subscriptions.csv`,
 * or the Takeout zip that holds it.
 *
 * @param type The file's MIME type, if known.
 * @param fileName The file's name, used when its MIME type doesn't say whether it is a CSV or a zip.
 * @throws ExtractionException if the file holds no subscriptions.
 */
fun parseSubscriptions(input: InputStream, type: String?, fileName: String?): List<Subscription> {
    val extractor = YoutubeSubscriptionExtractor(ServiceList.YouTube)
    return extractor.fromInputStream(input, sourceType(type, fileName))
        .mapNotNull { item ->
            val channelId = item.url().substringAfter(CHANNEL_PATH, missingDelimiterValue = "")
                .substringBefore('/')
                .substringBefore('?')
            if (channelId.isEmpty()) null else Subscription(channelId, item.name())
        }
        .distinctBy(Subscription::channelId)
}

private const val CHANNEL_PATH = "/channel/"

/** The address Takeout gives each channel in `subscriptions.csv`. */
private const val TAKEOUT_CHANNEL_URL = "http://www.youtube.com/channel/"

/**
 * [channels] as Google Takeout writes `subscriptions.csv`, which Some, NewPipe and LibreTube all
 * read back. Like Takeout, the names aren't quoted; the readers split the line at its commas, so a
 * name with a comma comes back cut short, but the channel itself is kept.
 */
fun subscriptionsCsv(channels: List<Subscription>): String = buildString {
    append("Channel Id,Channel Url,Channel Title\n")
    channels.forEach { channel ->
        append(channel.channelId).append(',')
        append(TAKEOUT_CHANNEL_URL).append(channel.channelId).append(',')
        append(channel.name.replace('\n', ' ')).append('\n')
    }
}

/**
 * The extractor knows a file by a few exact MIME types, but devices report others for the same
 * files, such as `application/x-zip-compressed`, so the type is narrowed to `zip` or `csv`.
 */
private fun sourceType(type: String?, fileName: String?): String {
    val mime = type.orEmpty().lowercase()
    val extension = fileName.orEmpty().substringAfterLast('.', "").lowercase()
    return when {
        "zip" in mime || extension == "zip" -> "zip"
        "csv" in mime || "comma-separated" in mime || extension == "csv" -> "csv"
        else -> mime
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
