package dev.odest.some.settings

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.settingsDataStore: DataStore<Preferences> by preferencesDataStore(name = "settings")

/** Whether the app is light or dark, or follows the system. */
enum class ThemeMode { SYSTEM, LIGHT, DARK }

/**
 * The quality a video starts in.
 *
 * @property resolution The highest resolution to start in, as the shorter side in pixels, or null
 *   to let the player pick, adapting to the connection.
 */
enum class DefaultVideoQuality(val resolution: Int?) {
    AUTO(null),
    P2160(2160),
    P1440(1440),
    P1080(1080),
    P720(720),
    P480(480),
    P360(360),
    P240(240),
    P144(144),
}

/** The qualities a video can be downloaded in at most, as the lines of its picture, the best first. */
val DownloadQualities: List<Int> = DefaultVideoQuality.entries.mapNotNull { it.resolution }

/** What videos are downloaded in unless told otherwise. YouTube has no more in H.264, which plays everywhere. */
const val DEFAULT_DOWNLOAD_QUALITY = 1080

/** The choices made in Settings, kept on the device. The app's language is kept by the system. */
class AppSettings(context: Context) {

    private val store = context.applicationContext.settingsDataStore

    val themeMode: Flow<ThemeMode> = store.data.map { it[THEME_MODE].toEnum(ThemeMode.SYSTEM) }

    val videoQuality: Flow<DefaultVideoQuality> =
        store.data.map { it[VIDEO_QUALITY].toEnum(DefaultVideoQuality.AUTO) }

    /** Whether the quality of a video is asked for before it is downloaded. Off unless turned on. */
    val asksDownloadQuality: Flow<Boolean> = store.data.map { it[ASKS_DOWNLOAD_QUALITY] ?: false }

    /** How many lines the picture of a downloaded video has at most, unless that is asked for. */
    val downloadQuality: Flow<Int> = store.data.map { it[DOWNLOAD_QUALITY] ?: DEFAULT_DOWNLOAD_QUALITY }

    /** Whether videos skip what SponsorBlock marks: sponsors, self-promotion and reminders. On unless turned off. */
    val skipSponsors: Flow<Boolean> = store.data.map { it[SKIP_SPONSORS] ?: true }

    /** Whether the app looks for its new versions by itself, and tells of them. On unless turned off. */
    val announcesUpdates: Flow<Boolean> = store.data.map { it[ANNOUNCES_UPDATES] ?: true }

    /**
     * The Gemini API key the assistant uses, or null while the assistant is off. It is kept only
     * once it has been checked, so the assistant is on exactly while there is one.
     */
    val assistantKey: Flow<String?> = store.data.map { it[ASSISTANT_KEY] }

    suspend fun setThemeMode(mode: ThemeMode) {
        store.edit { it[THEME_MODE] = mode.name }
    }

    suspend fun setVideoQuality(quality: DefaultVideoQuality) {
        store.edit { it[VIDEO_QUALITY] = quality.name }
    }

    suspend fun setAsksDownloadQuality(ask: Boolean) {
        store.edit { it[ASKS_DOWNLOAD_QUALITY] = ask }
    }

    suspend fun setDownloadQuality(lines: Int) {
        store.edit { it[DOWNLOAD_QUALITY] = lines }
    }

    suspend fun setSkipSponsors(skip: Boolean) {
        store.edit { it[SKIP_SPONSORS] = skip }
    }

    suspend fun setAnnouncesUpdates(announce: Boolean) {
        store.edit { it[ANNOUNCES_UPDATES] = announce }
    }

    /** Keeps [key], turning the assistant on, or removes it with null, turning it off. */
    suspend fun setAssistantKey(key: String?) {
        store.edit { if (key == null) it.remove(ASSISTANT_KEY) else it[ASSISTANT_KEY] = key }
    }

    private companion object {
        val THEME_MODE = stringPreferencesKey("theme_mode")
        val VIDEO_QUALITY = stringPreferencesKey("video_quality")
        val ASKS_DOWNLOAD_QUALITY = booleanPreferencesKey("asks_download_quality")
        val DOWNLOAD_QUALITY = intPreferencesKey("download_quality")
        val SKIP_SPONSORS = booleanPreferencesKey("skip_sponsors")
        val ANNOUNCES_UPDATES = booleanPreferencesKey("announces_updates")
        val ASSISTANT_KEY = stringPreferencesKey("assistant_key")
    }
}

/** The constant named by this string, or [default] if there is none, as after a rename. */
private inline fun <reified T : Enum<T>> String?.toEnum(default: T): T =
    enumValues<T>().firstOrNull { it.name == this } ?: default
