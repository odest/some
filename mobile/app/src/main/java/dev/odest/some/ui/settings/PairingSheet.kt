package dev.odest.some.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.LinkOff
import androidx.compose.material.icons.outlined.Update
import androidx.compose.material.icons.outlined.WifiOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.core.DevicePairing
import dev.odest.some.core.PairingStep
import dev.odest.some.core.SyncState
import dev.odest.some.library.Syncing
import dev.odest.some.library.isPairing
import dev.odest.some.transfer.Transfers
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.SheetBottomPadding
import dev.odest.some.ui.components.SheetButtonHeight
import dev.odest.some.ui.components.SheetContentHorizontalPadding
import dev.odest.some.ui.components.SheetContentTopPadding
import dev.odest.some.ui.components.SheetTitle
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.tools.DevicePicture
import dev.odest.some.ui.tools.PanelSign
import dev.odest.some.ui.tools.PictureRow

/** As large as the signs that take the place of the indicator. */
private val WaitingSize = 72.dp

/**
 * Adding a device to sync with, or the wish of another one to be added, over whatever is open. The
 * sheet stays from one step to the next, and closing it ends all of it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PairingSheet() {
    val state by Syncing.state.collectAsStateWithLifecycle()
    // What the sheet shows, still while it slides away.
    var shown by remember { mutableStateOf<SyncState?>(null) }
    val sheetState = rememberPanelSheetState()
    LaunchedEffect(state) {
        val wasShown = shown != null
        if (state.isPairing) {
            shown = state
            if (wasShown && sheetState.targetValue == SheetValue.Hidden) sheetState.show()
        } else if (wasShown) {
            sheetState.hide()
            shown = null
        }
    }
    val current = shown ?: return
    val close = {
        Syncing.leave()
        shown = null
    }
    ModalBottomSheet(onDismissRequest = close, sheetState = sheetState) {
        val pairing = current.pairing
        SheetTitle(
            when {
                pairing == null -> stringResource(R.string.sync_add)
                pairing.askedThere && pairing.step is PairingStep.Compare -> stringResource(R.string.sync_asked, pairing.device.name)
                else -> stringResource(R.string.sync_pair_with, pairing.device.name)
            },
        )
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier
                .verticalScroll(rememberScrollState())
                .fillMaxWidth()
                .padding(
                    start = SheetContentHorizontalPadding,
                    top = SheetContentTopPadding,
                    end = SheetContentHorizontalPadding,
                    bottom = SheetBottomPadding,
                ),
        ) {
            if (pairing == null) Search(current) else Pair(pairing, onLeave = Syncing::leave)
        }
    }
}

/** The devices that can be added, or why there are none. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ColumnScope.Search(state: SyncState) {
    val context = LocalContext.current
    val failed by Transfers.failed.collectAsStateWithLifecycle()
    val network by Transfers.state.collectAsStateWithLifecycle()
    when {
        failed -> {
            Says(stringResource(R.string.transfer_failed), message = null) {
                PanelSign(Icons.Outlined.ErrorOutline, MaterialShapes.SoftBurst, small = true)
            }
            FilledTonalButton(
                onClick = { Transfers.join(context) },
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.padding(top = GroupGap).fillMaxWidth().heightIn(min = SheetButtonHeight),
            ) { Text(stringResource(R.string.retry)) }
        }
        network.offline -> Says(stringResource(R.string.transfer_offline), stringResource(R.string.transfer_offline_message)) {
            PanelSign(Icons.Outlined.WifiOff, MaterialShapes.Ghostish, small = true)
        }
        state.around.isEmpty() -> Says(stringResource(R.string.transfer_searching), stringResource(R.string.sync_searching_message)) {
            ContainedLoadingIndicator(Modifier.size(WaitingSize))
        }
        else -> Column(verticalArrangement = Arrangement.spacedBy(SegmentGap)) {
            state.around.forEachIndexed { index, device ->
                PictureRow(
                    title = device.name,
                    details = device.model?.takeIf { it.isNotBlank() },
                    titleLines = 2,
                    shape = segmentedShape(index, state.around.size),
                    picture = { DevicePicture(device.id, device.kind) },
                    onClick = { Syncing.pair(device.id) },
                )
            }
        }
    }
}

/** How the pairing with a device goes. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ColumnScope.Pair(pairing: DevicePairing, onLeave: () -> Unit) {
    val name = pairing.device.name
    when (val step = pairing.step) {
        PairingStep.Asking -> Says(stringResource(R.string.sync_waiting), message = null) {
            ContainedLoadingIndicator(Modifier.size(WaitingSize))
        }
        PairingStep.Waiting -> Says(stringResource(R.string.sync_waiting), stringResource(R.string.sync_waiting_message, name)) {
            ContainedLoadingIndicator(Modifier.size(WaitingSize))
        }
        is PairingStep.Compare -> {
            Code(step.code)
            Text(
                text = stringResource(R.string.sync_compare, name),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = RowLeadingGap),
            )
            Row(horizontalArrangement = Arrangement.spacedBy(ItemGap), modifier = Modifier.padding(top = GroupGap)) {
                val button = Modifier.weight(1f).heightIn(min = SheetButtonHeight)
                if (pairing.askedThere) {
                    FilledTonalButton(onLeave, ButtonDefaults.shapes(), button) { Text(stringResource(R.string.transfer_decline)) }
                }
                Button(Syncing::agree, ButtonDefaults.shapes(), button) { Text(stringResource(R.string.sync_pair)) }
            }
        }
        PairingStep.Failed -> Over(pairing, stringResource(R.string.sync_failed), stringResource(R.string.sync_failed_message, name)) {
            PanelSign(Icons.Outlined.LinkOff, MaterialShapes.Cookie9Sided, small = true)
        }
        PairingStep.OldHere -> Over(pairing, stringResource(R.string.sync_old_here), stringResource(R.string.sync_old_here_message)) {
            PanelSign(Icons.Outlined.Update, MaterialShapes.Cookie9Sided, small = true)
        }
        PairingStep.OldThere -> Over(pairing, stringResource(R.string.sync_old_there), stringResource(R.string.sync_old_there_message, name)) {
            PanelSign(Icons.Outlined.Update, MaterialShapes.Cookie9Sided, small = true)
        }
    }
}

/** Why the devices weren't paired, which this phone can try again if it has asked. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ColumnScope.Over(pairing: DevicePairing, title: String, message: String, sign: @Composable () -> Unit) {
    Says(title, message, sign)
    if (!pairing.askedThere) {
        FilledTonalButton(
            onClick = { Syncing.pair(pairing.device.id) },
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier.padding(top = GroupGap).fillMaxWidth().heightIn(min = SheetButtonHeight),
        ) { Text(stringResource(R.string.retry)) }
    }
}

/** The digits both devices show, in the two halves that [code] has. */
@Composable
private fun Code(code: String) {
    Surface(
        shape = RoundedCornerShape(ContainerCorner),
        color = MaterialTheme.colorScheme.primaryContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(
            text = code,
            style = MaterialTheme.typography.displayMedium,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(vertical = RowLeadingGap),
        )
    }
}

/** A [sign] over what it stands for. */
@Composable
private fun Says(title: String, message: String?, sign: @Composable () -> Unit) {
    sign()
    Text(
        text = title,
        style = MaterialTheme.typography.titleMedium,
        textAlign = TextAlign.Center,
        modifier = Modifier.padding(top = RowLeadingGap),
    )
    message?.let {
        Text(
            text = it,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = SupportingGap),
        )
    }
}
