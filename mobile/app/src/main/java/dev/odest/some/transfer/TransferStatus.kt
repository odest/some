package dev.odest.some.transfer

import android.content.Context
import android.text.format.Formatter
import dev.odest.some.R
import dev.odest.some.core.NearbyDevice
import dev.odest.some.core.Transfer
import dev.odest.some.core.TransferStage
import dev.odest.some.player.formatTime

/** Whether this didn't go as it should have. */
internal val Transfer.hasFailed: Boolean
    get() = when (stage) {
        TransferStage.ASKING, TransferStage.MOVING, TransferStage.STOPPED_HERE -> false
        TransferStage.DONE -> failed > 0
        else -> true
    }

/** How long this still takes, if that can be told yet. */
internal val Transfer.timeLeft: String?
    get() = secondsLeft?.let { formatTime(it * 1000) }

/** How [transfer] goes, or how it ended. */
internal fun statusText(context: Context, transfer: Transfer): String = with(transfer) {
    fun counted(id: Int) = context.resources.getQuantityString(id, arrived, arrived)
    when (stage) {
        TransferStage.ASKING -> context.getString(R.string.transfer_waiting)
        // Short enough for a line of a phone, next to the bar that says it, too.
        TransferStage.MOVING -> listOfNotNull(
            if (count > 1) {
                context.getString(R.string.transfer_progress, arrived, count)
            } else {
                "${Formatter.formatShortFileSize(context, moved)} / ${Formatter.formatShortFileSize(context, size)}"
            },
            timeLeft?.let { context.getString(R.string.transfer_left, it) },
        ).joinToString(" · ")
        TransferStage.DONE -> when {
            failed > 0 && sending -> context.getString(R.string.transfer_partly_sent, arrived, count)
            failed > 0 -> context.getString(R.string.transfer_partly_received, arrived, count)
            sending -> counted(R.plurals.transfer_sent)
            else -> counted(R.plurals.transfer_received)
        }
        TransferStage.REFUSED -> context.getString(R.string.transfer_declined)
        TransferStage.BUSY -> context.getString(R.string.transfer_busy)
        TransferStage.LOCKED -> context.getString(R.string.transfer_locked)
        TransferStage.UNREACHABLE -> context.getString(R.string.transfer_unreachable)
        TransferStage.LOST -> context.getString(R.string.transfer_lost)
        TransferStage.STOPPED_HERE -> context.getString(R.string.transfer_stopped)
        TransferStage.STOPPED_THERE -> context.getString(R.string.transfer_stopped_there)
        TransferStage.FULL -> context.getString(R.string.storage_full)
    }
}

/** What there is to say of [transfer] where its device doesn't show: that it has begun to arrive, or how it ended. */
internal fun newsText(context: Context, transfer: Transfer): String =
    if (transfer.hasEnded) {
        "${transfer.device.name}: ${statusText(context, transfer)}"
    } else {
        context.getString(R.string.transfer_receiving, transfer.device.name)
    }

/** Says that [device] was gone when something was to be sent to it. */
internal fun missedText(context: Context, device: NearbyDevice): String =
    "${device.name}: ${context.getString(R.string.transfer_unreachable)}"
