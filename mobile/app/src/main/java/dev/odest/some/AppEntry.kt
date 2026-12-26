package dev.odest.some

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri

/** A place in the app a home screen widget or an app shortcut opens. */
enum class AppEntry {
    /** The full music player, over whatever tab is open. */
    PLAYER,

    /** The Search tab, with its bar expanded for typing. */
    SEARCH,

    /** The Tools tab, listening for a song to identify. */
    RECOGNIZE,

    /** The Library tab. */
    LIBRARY,

    /** The page of the files that go to other devices and come from them, over the Tools tab. */
    TRANSFERS,
}

private const val ACTION_OPEN = "dev.odest.some.action.OPEN"
private const val EXTRA_ENTRY = "dev.odest.some.extra.ENTRY"
private const val EXTRA_TRANSFER = "dev.odest.some.extra.TRANSFER"

/**
 * The unexported alias of the main screen in the manifest, which only the app can start. Its name
 * stays as it was first published: widgets already on a home screen still point to it.
 */
private const val ENTRY_ALIAS = "dev.odest.some.widget.OpenFromWidget"

/**
 * Opens the app at this entry, bringing its task to the front and reusing the running screen, as a
 * share does.
 */
fun AppEntry.intent(context: Context): Intent =
    Intent(ACTION_OPEN)
        .setComponent(ComponentName(context.packageName, ENTRY_ALIAS))
        // Each entry gets its own pending intent instead of replacing another's extras.
        .setData(Uri.fromParts("some", name.lowercase(), null))
        .putExtra(EXTRA_ENTRY, name)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)

/** Opens the page of the transfer [id] in [AppEntry.TRANSFERS], or what is before those if it is null. */
fun transferIntent(context: Context, id: Long?): Intent =
    AppEntry.TRANSFERS.intent(context).apply { id?.let { putExtra(EXTRA_TRANSFER, it) } }

/** The transfer whose page [transferIntent] opens the app at. */
fun Intent.transfer(): Long? =
    if (appEntry() == AppEntry.TRANSFERS && hasExtra(EXTRA_TRANSFER)) getLongExtra(EXTRA_TRANSFER, 0) else null

/**
 * Where a widget or a shortcut asked to open the app, or null for other intents. Only an intent
 * sent to the unexported alias counts, so another app starting the exported main screen can't pass
 * one.
 */
fun Intent.appEntry(): AppEntry? {
    if (action != ACTION_OPEN || component?.className != ENTRY_ALIAS) return null
    return getStringExtra(EXTRA_ENTRY)?.let { name -> AppEntry.entries.firstOrNull { it.name == name } }
}
