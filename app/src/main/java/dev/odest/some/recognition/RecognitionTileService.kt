package dev.odest.some.recognition

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import dev.odest.some.AppEntry
import dev.odest.some.intent

/**
 * The Identify music tile in Quick Settings. A tap closes the panel and opens the app listening for
 * a song, as the shortcut and the Search widget's button do; the listening itself stays in the app,
 * where its permission and result are.
 *
 * An active tile in the manifest: the system keeps the state it last showed and binds the service
 * only for a tap, instead of each time the panel opens. Otherwise a slow phone shows the tile as
 * unavailable for the seconds the app's process takes to start.
 */
class RecognitionTileService : TileService() {

    // An action, not a setting: the tile never shows as on.
    override fun onStartListening() {
        val tile = qsTile ?: return
        tile.state = Tile.STATE_INACTIVE
        tile.updateTile()
    }

    override fun onClick() {
        // The app can't show over the lock screen, so it opens once the phone is unlocked.
        if (isLocked) unlockAndRun(::openRecognition) else openRecognition()
    }

    // Before Android 14, which added the pending intent variant, the intent one is the only one.
    @SuppressLint("StartActivityAndCollapseDeprecated")
    private fun openRecognition() {
        val intent = AppEntry.RECOGNIZE.intent(this)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startActivityAndCollapse(
                PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT),
            )
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intent)
        }
    }

    companion object {
        /**
         * Offers the tile only on a device with a microphone, as the shortcut and the widget's
         * button do. The manifest can't tell, so the app turns the tile off at launch if it has none.
         */
        fun updateAvailability(context: Context) {
            val canRecognize = context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE)
            val state = if (canRecognize) {
                PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
            } else {
                PackageManager.COMPONENT_ENABLED_STATE_DISABLED
            }
            context.packageManager.setComponentEnabledSetting(
                ComponentName(context, RecognitionTileService::class.java),
                state,
                PackageManager.DONT_KILL_APP,
            )
        }
    }
}
