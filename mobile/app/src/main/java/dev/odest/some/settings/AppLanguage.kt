package dev.odest.some.settings

import android.app.LocaleConfig
import android.app.LocaleManager
import android.content.Context
import android.os.Build
import android.os.LocaleList
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import java.util.Locale

/**
 * The app's own language, which Android keeps apart from the device's from Android 13 on. It sets
 * the language of the app's text and of the YouTube and YouTube Music content it fetches.
 */
object AppLanguage {

    /** Whether the app can have its own language. Older versions follow the device's. */
    @get:ChecksSdkIntAtLeast(api = Build.VERSION_CODES.TIRAMISU)
    val isSupported: Boolean
        get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    /**
     * The languages the app is translated into, from the locale config the build generates out of
     * the `values-*` folders and `localeFilters`.
     */
    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    fun available(context: Context): List<Locale> {
        val locales = LocaleConfig(context).supportedLocales ?: return emptyList()
        return (0 until locales.size()).map(locales::get)
    }

    /** The picked language, or null when the app follows the device's. */
    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    fun current(context: Context): Locale? {
        val locales = context.getSystemService(LocaleManager::class.java).applicationLocales
        return if (locales.isEmpty) null else locales[0]
    }

    /** Switches to [locale], or back to the device's language if null. Activities restart in it. */
    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    fun set(context: Context, locale: Locale?) {
        context.getSystemService(LocaleManager::class.java).applicationLocales =
            locale?.let(::LocaleList) ?: LocaleList.getEmptyLocaleList()
    }
}

/** The language's name in itself, as language pickers show it: "Deutsch", not "German". */
fun Locale.nativeName(): String = getDisplayName(this).replaceFirstChar { it.titlecase(this) }
