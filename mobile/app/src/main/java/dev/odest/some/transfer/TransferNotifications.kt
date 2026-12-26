package dev.odest.some.transfer

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import dev.odest.some.R
import dev.odest.some.core.Transfer
import dev.odest.some.core.TransferStage
import dev.odest.some.transferIntent
import kotlin.math.roundToInt

/** The notifications of the transfers: how far they are while they last, and how each of them ended. */
internal class TransferNotifications(private val context: Context) {

    private val manager = NotificationManagerCompat.from(context)

    private fun canShow(): Boolean {
        val granted = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        return granted && manager.areNotificationsEnabled()
    }

    /** The one [TransferService] stays with, about the [transfers] that go on. */
    fun progress(transfers: List<Transfer>): Notification {
        val only = transfers.singleOrNull()
        val title = when {
            only == null -> context.getString(R.string.transfer_title)
            only.sending -> context.getString(R.string.transfer_sending, only.device.name)
            else -> context.getString(R.string.transfer_receiving, only.device.name)
        }
        val size = transfers.sumOf { it.size }
        val moves = transfers.any { it.stage == TransferStage.MOVING }
        val percent = if (moves && size > 0) (transfers.sumOf { it.moved } * 100f / size).roundToInt() else null
        val stop = PendingIntent.getService(
            context, 0, TransferService.stopIntent(context), PendingIntent.FLAG_IMMUTABLE,
        )
        val icon = if (transfers.all { it.sending }) android.R.drawable.stat_sys_upload else android.R.drawable.stat_sys_download
        return builder(icon, title, only?.id)
            .setContentText(only?.let { statusText(context, it) })
            .setProgress(100, percent ?: 0, percent == null)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, context.getString(R.string.stop), stop)
            .build()
    }

    // canShow() checks the permission.
    @SuppressLint("MissingPermission")
    fun showProgress(transfers: List<Transfer>) {
        if (canShow()) manager.notify(PROGRESS_ID, progress(transfers))
    }

    /** Says how [transfer] ended, while the app is away. */
    @SuppressLint("MissingPermission")
    fun showEnded(transfer: Transfer) {
        if (!canShow()) return
        val done = transfer.stage == TransferStage.DONE
        val icon = if (done) android.R.drawable.stat_sys_download_done else android.R.drawable.stat_notify_error
        val notification = builder(icon, transfer.device.name, transfer.id)
            .setContentText(statusText(context, transfer))
            .setAutoCancel(true)
            .build()
        manager.notify("transfer:${transfer.id}".hashCode(), notification)
    }

    /** @param id The transfer whose page it opens, if it is about a single one. */
    private fun builder(icon: Int, title: String, id: Long?): NotificationCompat.Builder {
        manager.createNotificationChannel(
            NotificationChannelCompat.Builder(CHANNEL_ID, NotificationManagerCompat.IMPORTANCE_LOW)
                .setName(context.getString(R.string.transfer_title))
                .build(),
        )
        val open = PendingIntent.getActivity(
            // One for each transfer, which would all have the first one's otherwise.
            context, id?.toInt() ?: -1, transferIntent(context, id), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(icon)
            .setContentTitle(title)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setSilent(true)
            .setContentIntent(open)
    }

    companion object {
        const val PROGRESS_ID = 5_331_700
        private const val CHANNEL_ID = "transfers"
    }
}
