package dev.odest.some.ui.tools

import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.core.NearbyOffer
import dev.odest.some.download.Downloads
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.freeSpace
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.isGranted
import dev.odest.some.ui.components.segmentedShape
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What other devices ask or say, over whatever is open. */
@Composable
fun Addressed() {
    val state by Transfers.state.collectAsStateWithLifecycle()
    val offer = state.offer
    val text = state.texts.firstOrNull()
    // Each one is shown anew.
    if (offer != null) {
        key(offer.id) { OfferDialog(offer) }
    } else if (text != null) {
        key(text.id) { MessageScreen(text) }
    }
}

@Composable
private fun OfferDialog(offer: NearbyOffer) {
    val context = LocalContext.current
    val room by produceState<Long?>(null) { value = withContext(Dispatchers.IO) { freeSpace() } }
    val isTooLarge = room?.let { it < offer.size } == true
    // Saving needs storage before Android 10, and notifications are asked for but not needed.
    val permissions = rememberLauncherForActivityResult(RequestMultiplePermissions()) {
        if (Downloads.storagePermission?.let(context::isGranted) != false) Transfers.accept(context, offer) else Transfers.refuse(offer)
    }
    val accept = {
        val missing = listOfNotNull(Downloads.storagePermission, Downloads.notificationPermission).filterNot(context::isGranted)
        if (missing.isEmpty()) Transfers.accept(context, offer) else permissions.launch(missing.toTypedArray())
    }

    AlertDialog(
        onDismissRequest = { Transfers.refuse(offer) },
        // A tap that was meant for what was there a moment ago mustn't decide.
        properties = DialogProperties(dismissOnClickOutside = false),
        icon = { Icon(offer.from.kind.icon, contentDescription = null) },
        title = { Text(pluralStringResource(R.plurals.transfer_offer_title, offer.files.size, offer.files.size, offer.from.name)) },
        text = {
            // All of it scrolls, as a phone on its side has room for little of it.
            LazyColumn(verticalArrangement = Arrangement.spacedBy(SegmentGap)) {
                item {
                    val size = Formatter.formatShortFileSize(context, offer.size)
                    Text(
                        text = if (isTooLarge) {
                            stringResource(R.string.transfer_offer_full, size, Formatter.formatShortFileSize(context, room ?: 0))
                        } else {
                            size + "\n" + stringResource(R.string.transfer_offer_message)
                        },
                        color = if (isTooLarge) MaterialTheme.colorScheme.error else Color.Unspecified,
                        modifier = Modifier.padding(bottom = RowLeadingGap),
                    )
                }
                itemsIndexed(offer.files) { index, file ->
                    FileRow(
                        name = file.name,
                        size = Formatter.formatShortFileSize(context, file.size),
                        shape = segmentedShape(index, offer.files.size),
                        // The dialog itself is one level up.
                        color = MaterialTheme.colorScheme.surfaceContainerHighest,
                    )
                }
            }
        },
        confirmButton = {
            Button(onClick = accept, enabled = !isTooLarge) { Text(stringResource(R.string.transfer_accept)) }
        },
        dismissButton = {
            TextButton(onClick = { Transfers.refuse(offer) }) { Text(stringResource(R.string.transfer_decline)) }
        },
    )
}
