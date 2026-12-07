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

/** A YouTube channel subscribed to on YouTube, as imported from Google Takeout. */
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

/** The imported subscriptions, kept on the device. */
class Subscriptions(context: Context) {

    private val store = context.applicationContext.subscriptionsDataStore

    val channels: Flow<List<Subscription>> = store.data.map { prefs ->
        prefs[KEY]?.let { json.decodeFromString<List<Subscription>>(it) }.orEmpty()
    }

    /** Puts [channels] in place of the ones imported before. */
    suspend fun replace(channels: List<Subscription>) {
        store.edit { it[KEY] = json.encodeToString(channels) }
    }

    /** Drops the imported channels, after which Home shows live streams again. */
    suspend fun clear() {
        store.edit { it.remove(KEY) }
    }

    private companion object {
        val KEY = stringPreferencesKey("channels")
        val json = Json { ignoreUnknownKeys = true }
    }
}
