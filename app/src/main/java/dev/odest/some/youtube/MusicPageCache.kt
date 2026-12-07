package dev.odest.some.youtube

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException
import java.util.concurrent.TimeUnit

/**
 * The Music page as last fetched.
 *
 * @property fetchedAt When it was fetched, in epoch milliseconds.
 * @property language The language tag of the app when it was fetched, as its titles are in that
 *   language; null for a page saved before this was kept.
 */
@Serializable
data class CachedMusicPage(val fetchedAt: Long, val home: MusicHome, val language: String? = null)

/**
 * How long a fetched Music page stays fresh. Its shelves change through the day, not by the
 * minute, so opening the app again soon after shows the saved page without fetching it.
 */
val MUSIC_PAGE_FRESH_MILLIS = TimeUnit.HOURS.toMillis(1)

/**
 * Whether [cached] was fetched less than [MUSIC_PAGE_FRESH_MILLIS] before [now], in [language]. A page
 * in another language, after the app's language changed, is fetched again.
 */
fun isFresh(cached: CachedMusicPage, now: Long, language: String): Boolean =
    now - cached.fetchedAt in 0 until MUSIC_PAGE_FRESH_MILLIS && cached.language == language

/**
 * The Music page as last fetched, kept in the app's cache directory so it shows at once on the
 * next launch. The system may clear the cache; then the page is fetched again.
 */
class MusicPageCache(context: Context) {

    private val file = AtomicFile(File(context.applicationContext.cacheDir, FILE_NAME))

    suspend fun read(): CachedMusicPage? = withContext(Dispatchers.IO) {
        if (!file.baseFile.exists()) return@withContext null
        try {
            json.decodeFromString<CachedMusicPage>(file.readFully().decodeToString())
        } catch (e: IOException) {
            Log.w(TAG, "Couldn't read the saved Music page", e)
            null
        } catch (e: SerializationException) {
            Log.w(TAG, "Couldn't read the saved Music page", e)
            null
        }
    }

    suspend fun write(page: CachedMusicPage) = withContext(Dispatchers.IO) {
        val stream = file.startWrite()
        try {
            stream.write(json.encodeToString(page).toByteArray())
            file.finishWrite(stream)
        } catch (e: IOException) {
            file.failWrite(stream)
            Log.w(TAG, "Couldn't save the Music page", e)
        }
    }

    private companion object {
        const val TAG = "MusicPageCache"
        const val FILE_NAME = "music-page.json"
        val json = Json { ignoreUnknownKeys = true }
    }
}
