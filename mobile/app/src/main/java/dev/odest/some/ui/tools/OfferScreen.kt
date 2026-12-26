package dev.odest.some.ui.tools

import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.core.NearbyOffer
import dev.odest.some.download.Downloads
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.freeSpace
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.SheetButtonHeight
import dev.odest.some.ui.components.isGranted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What other devices ask or say, over whatever is open. */
@Composable
fun Addressed() {
    val state by Transfers.state.collectAsStateWithLifecycle()
    val takenBack by Transfers.takenBack.collectAsStateWithLifecycle()
    val offer = state.offer ?: takenBack
    val text = state.texts.firstOrNull()
    // Each one is shown anew.
    if (offer != null) {
        key(offer.id) { OfferScreen(offer, isTakenBack = state.offer == null) }
    } else if (text != null) {
        key(text.id) { MessageScreen(text) }
    }
}

/** Asks whether the user wants what another device offers, or says that it doesn't offer that anymore. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun OfferScreen(offer: NearbyOffer, isTakenBack: Boolean) {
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

    DeviceScreen(
        device = offer.from,
        onDismiss = { if (isTakenBack) Transfers.closeOffer() else Transfers.refuse(offer) },
        buttons = {
            val button = Modifier.weight(1f).heightIn(min = SheetButtonHeight)
            if (isTakenBack) {
                FilledTonalButton(Transfers::closeOffer, ButtonDefaults.shapes(), button) { Text(stringResource(R.string.close)) }
            } else {
                FilledTonalButton({ Transfers.refuse(offer) }, ButtonDefaults.shapes(), button) { Text(stringResource(R.string.transfer_decline)) }
                Button(accept, ButtonDefaults.shapes(), button, enabled = !isTooLarge) { Text(stringResource(R.string.transfer_accept)) }
            }
        },
    ) {
        DeviceSays(pluralStringResource(R.plurals.transfer_offer, offer.files.size, offer.files.size))
        val trouble = when {
            isTakenBack -> stringResource(R.string.transfer_offer_gone)
            isTooLarge -> {
                val size = Formatter.formatShortFileSize(context, offer.size)
                stringResource(R.string.transfer_offer_full, size, Formatter.formatShortFileSize(context, room ?: 0))
            }
            else -> return@DeviceScreen
        }
        Text(
            text = trouble,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.error,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = ItemGap),
        )
    }
}
