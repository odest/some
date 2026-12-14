package dev.odest.some

import android.content.Context
import android.content.pm.PackageManager
import android.util.Log
import androidx.annotation.AnyRes
import androidx.annotation.StringRes
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A shortcut on the app's icon, in the order the launcher lists them. */
private enum class AppShortcut(
    val entry: AppEntry,
    @StringRes val label: Int,
    /** An adaptive icon, which the launcher masks to its own shape like the app's icon. */
    @AnyRes val icon: Int,
) {
    SEARCH(AppEntry.SEARCH, R.string.tab_search, R.mipmap.ic_shortcut_search),
    RECOGNIZE(AppEntry.RECOGNIZE, R.string.recognition_button, R.mipmap.ic_shortcut_recognize),
    LIBRARY(AppEntry.LIBRARY, R.string.tab_library, R.mipmap.ic_shortcut_library),
}

/**
 * Puts the shortcuts on the app's icon: Search, Identify music and Library. They are set from the
 * app rather than declared in the manifest, so a device without a microphone doesn't offer song
 * identification, and so their labels follow the language the app runs in.
 */
suspend fun publishAppShortcuts(context: Context) = withContext(Dispatchers.Default) {
    val canRecognize = context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE)
    val shortcuts = AppShortcut.entries
        .filter { it != AppShortcut.RECOGNIZE || canRecognize }
        .mapIndexed { rank, shortcut ->
            val label = context.getString(shortcut.label)
            ShortcutInfoCompat.Builder(context, shortcut.name.lowercase())
                .setShortLabel(label)
                .setLongLabel(label)
                .setIcon(IconCompat.createWithResource(context, shortcut.icon))
                .setIntent(shortcut.entry.intent(context))
                .setRank(rank)
                .build()
        }
    // The system limits how often an app in the background may set them; the next launch tries again.
    if (!ShortcutManagerCompat.setDynamicShortcuts(context, shortcuts)) {
        Log.w("Some", "The app shortcuts were rate-limited")
    }
}
