package dev.odest.some.download

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.annotation.StringRes
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import dev.odest.some.R

/**
 * The notifications of one download, named [title]: its progress while it runs, which the
 * download's foreground service shows, then how it ended.
 */
internal class DownloadNotifications(private val context: Context, key: String, val title: String) {

    private val manager = NotificationManagerCompat.from(context)

    /** The progress notification's ID, one per download, so downloads running together each show theirs. */
    val progressId = key.hashCode()

    // Apart from the progress one, which leaves with the foreground service.
    private val resultId = "result:$key".hashCode()

    /** Whether the app may post notifications; without them, the caller tells the user otherwise. */
    fun canShow(): Boolean {
        val granted = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        return granted && manager.areNotificationsEnabled()
    }

    /**
     * The ongoing notification, with [percent] done, or a moving bar while there is no percentage,
     * as when the files are being saved.
     */
    fun progress(percent: Int?, @StringRes text: Int, cancel: PendingIntent): Notification {
        createChannel()
        return builder(android.R.drawable.stat_sys_download, context.getString(text))
            .setProgress(100, percent ?: 0, percent == null)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, context.getString(R.string.download_cancel), cancel)
            .build()
    }

    /**
     * Shows [notification], made by [progress], on its own, for a download Android didn't let
     * become a foreground service. [hideProgress] takes it away once the download ends.
     */
    @SuppressLint("MissingPermission")
    fun showProgress(notification: Notification) {
        if (canShow()) manager.notify(progressId, notification)
    }

    fun hideProgress() = manager.cancel(progressId)

    // canShow() checks the permission.
    @SuppressLint("MissingPermission")
    fun showDone() {
        if (!canShow()) return
        createChannel()
        manager.notify(
            resultId,
            builder(android.R.drawable.stat_sys_download_done, context.getString(R.string.download_notification_done))
                .setAutoCancel(true)
                .build(),
        )
    }

    /** Tells the download failed, with [reason] when it is known. */
    @SuppressLint("MissingPermission")
    fun showFailed(@StringRes reason: Int = R.string.download_notification_failed) {
        if (!canShow()) return
        createChannel()
        manager.notify(
            resultId,
            builder(android.R.drawable.stat_notify_error, context.getString(reason))
                .setAutoCancel(true)
                .build(),
        )
    }

    private fun builder(icon: Int, text: String) = NotificationCompat.Builder(context, CHANNEL_ID)
        .setSmallIcon(icon)
        .setContentTitle(title)
        .setContentText(text)
        .setCategory(NotificationCompat.CATEGORY_PROGRESS)
        .setSilent(true)
        .setContentIntent(openApp())

    private fun createChannel() {
        manager.createNotificationChannel(
            NotificationChannelCompat.Builder(CHANNEL_ID, NotificationManagerCompat.IMPORTANCE_LOW)
                .setName(context.getString(R.string.download_channel))
                .build(),
        )
    }

    /** Tapping a notification brings the app back. */
    private fun openApp(): PendingIntent? =
        context.packageManager.getLaunchIntentForPackage(context.packageName)?.let { intent ->
            PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
        }

    private companion object {
        const val CHANNEL_ID = "downloads"
    }
}
