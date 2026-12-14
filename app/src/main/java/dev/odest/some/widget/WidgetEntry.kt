package dev.odest.some.widget

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri

/** A place in the app a widget opens. */
enum class WidgetEntry {
    /** The full music player, over whatever tab is open. */
    PLAYER,

    /** The Search tab, with its bar expanded for typing. */
    SEARCH,

    /** The Search tab, listening for a song to identify. */
    RECOGNIZE,
}

private const val ACTION_OPEN = "dev.odest.some.action.OPEN"
private const val EXTRA_ENTRY = "dev.odest.some.extra.ENTRY"

/** The unexported alias of the main screen in the manifest, which only the app can start. */
private const val ENTRY_ALIAS = "dev.odest.some.widget.OpenFromWidget"

/**
 * Opens the app at this entry, bringing its task to the front and reusing the running screen, as a
 * share does.
 */
fun WidgetEntry.intent(context: Context): Intent =
    Intent(ACTION_OPEN)
        .setComponent(ComponentName(context.packageName, ENTRY_ALIAS))
        // Each entry gets its own pending intent instead of replacing another's extras.
        .setData(Uri.fromParts("some", name.lowercase(), null))
        .putExtra(EXTRA_ENTRY, name)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)

/**
 * Where a widget asked to open the app, or null for other intents. Only an intent sent to the
 * unexported alias counts, so another app starting the exported main screen can't pass one.
 */
fun Intent.widgetEntry(): WidgetEntry? {
    if (action != ACTION_OPEN || component?.className != ENTRY_ALIAS) return null
    return getStringExtra(EXTRA_ENTRY)?.let { name -> WidgetEntry.entries.firstOrNull { it.name == name } }
}
