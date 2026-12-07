package dev.odest.some.settings

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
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
    P1080(1080),
    P720(720),
    P480(480),
    P360(360),
}

/** The choices made in Settings, kept on the device. The app's language is kept by the system. */
class AppSettings(context: Context) {

    private val store = context.applicationContext.settingsDataStore

    val themeMode: Flow<ThemeMode> = store.data.map { it[THEME_MODE].toEnum(ThemeMode.SYSTEM) }

    val videoQuality: Flow<DefaultVideoQuality> =
        store.data.map { it[VIDEO_QUALITY].toEnum(DefaultVideoQuality.AUTO) }

    suspend fun setThemeMode(mode: ThemeMode) {
        store.edit { it[THEME_MODE] = mode.name }
    }

    suspend fun setVideoQuality(quality: DefaultVideoQuality) {
        store.edit { it[VIDEO_QUALITY] = quality.name }
    }

    private companion object {
        val THEME_MODE = stringPreferencesKey("theme_mode")
        val VIDEO_QUALITY = stringPreferencesKey("video_quality")
    }
}

/** The constant named by this string, or [default] if there is none, as after a rename. */
private inline fun <reified T : Enum<T>> String?.toEnum(default: T): T =
    enumValues<T>().firstOrNull { it.name == this } ?: default
