package dev.odest.remedia.download

import android.Manifest
import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import dev.odest.remedia.R
import dev.odest.remedia.youtube.MusicTrack

/** The notification of one song's download: its progress, then how it ended. */
internal class DownloadNotifications(private val context: Context, private val track: MusicTrack) {

    private val manager = NotificationManagerCompat.from(context)

    // One notification per song, so downloads running together each show their own.
    private val id = track.videoId.hashCode()

    /** Whether the app may post notifications; without them, the caller tells the user otherwise. */
    fun canShow(): Boolean {
        val granted = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        return granted && manager.areNotificationsEnabled()
    }

    fun showProgress(percent: Int) = show(
        builder(android.R.drawable.stat_sys_download, R.string.download_notification_progress)
            .setProgress(100, percent, false)
            .setOngoing(true)
            .setOnlyAlertOnce(true),
    )

    fun showResult(succeeded: Boolean) = show(
        if (succeeded) {
            builder(android.R.drawable.stat_sys_download_done, R.string.download_notification_done)
        } else {
            builder(android.R.drawable.stat_notify_error, R.string.download_notification_failed)
        }.setAutoCancel(true),
    )

    private fun builder(icon: Int, text: Int) = NotificationCompat.Builder(context, CHANNEL_ID)
        .setSmallIcon(icon)
        .setContentTitle(track.title)
        .setContentText(context.getString(text))
        .setCategory(NotificationCompat.CATEGORY_PROGRESS)
        .setSilent(true)
        .setContentIntent(openApp())

    // canShow() checks the permission.
    @SuppressLint("MissingPermission")
    private fun show(builder: NotificationCompat.Builder) {
        if (!canShow()) return
        manager.createNotificationChannel(
            NotificationChannelCompat.Builder(CHANNEL_ID, NotificationManagerCompat.IMPORTANCE_LOW)
                .setName(context.getString(R.string.download_channel))
                .build(),
        )
        manager.notify(id, builder.build())
    }

    /** Tapping the notification brings the app back. */
    private fun openApp(): PendingIntent? =
        context.packageManager.getLaunchIntentForPackage(context.packageName)?.let { intent ->
            PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
        }

    private companion object {
        const val CHANNEL_ID = "downloads"
    }
}
