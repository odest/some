package dev.odest.some.widget

import android.content.Context
import android.content.Intent
import dev.odest.some.MainActivity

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

/**
 * Opens the app at this entry, bringing its task to the front and reusing the running screen, as a
 * share does.
 */
fun WidgetEntry.intent(context: Context): Intent =
    Intent(context, MainActivity::class.java)
        .setAction(ACTION_OPEN)
        // Each entry gets its own pending intent instead of replacing another's extras.
        .setData(android.net.Uri.fromParts("some", name.lowercase(), null))
        .putExtra(EXTRA_ENTRY, name)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)

/** Where a widget asked to open the app, or null for other intents. */
fun Intent.widgetEntry(): WidgetEntry? {
    if (action != ACTION_OPEN) return null
    return getStringExtra(EXTRA_ENTRY)?.let { name -> WidgetEntry.entries.firstOrNull { it.name == name } }
}
