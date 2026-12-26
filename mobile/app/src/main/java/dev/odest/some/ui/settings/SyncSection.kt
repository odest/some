package dev.odest.some.ui.settings

import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.LinkOff
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.core.DeviceLink
import dev.odest.some.core.PairedDevice
import dev.odest.some.library.Syncing
import dev.odest.some.transfer.Transfers
import dev.odest.some.ui.components.ConfirmDialog
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.relativeUploadTime
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.ui.components.uploadTimeFormatter
import dev.odest.some.ui.tools.icon
import kotlinx.coroutines.delay

/** What a sign in the place of an icon button is large, and the button. */
private val SignSize = 32.dp
private val ButtonSize = 40.dp

private const val MINUTE = 60_000L

/** Whether the user's devices are synced, which these are, and where each of them stands. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SyncSection() {
    val context = LocalContext.current
    val state by Syncing.state.collectAsStateWithLifecycle()
    var leaving by rememberSaveable { mutableStateOf<String?>(null) }
    // What waits for the phone to be let on its network: adding a device, or else turning it on.
    var adds by rememberSaveable { mutableStateOf(false) }
    var refused by rememberSaveable { mutableStateOf(false) }
    val begin = { if (adds) Syncing.add(context) else Syncing.turn(context, true) }
    val permission = rememberLauncherForActivityResult(RequestPermission()) { if (it) begin() else refused = true }
    val beginOnNetwork = { adding: Boolean ->
        adds = adding
        if (Transfers.mayUseNetwork(context)) begin() else Transfers.networkPermission?.let(permission::launch)
    }

    LifecycleStartEffect(state.on) {
        Syncing.look(true)
        onStopOrDispose { Syncing.look(false) }
    }
    // The times are said anew as they pass.
    val now by produceState(System.currentTimeMillis(), state) {
        while (true) {
            value = System.currentTimeMillis()
            delay(MINUTE)
        }
    }

    SettingsSection(R.string.settings_section_sync) {
        val devices = if (state.on) state.devices else emptyList()
        val count = if (state.on) devices.size + 2 else 1
        SettingsItem(
            icon = Icons.Outlined.Sync,
            title = stringResource(R.string.settings_sync),
            summary = stringResource(R.string.settings_sync_summary),
            index = 0,
            count = count,
            onClick = { if (state.on) Syncing.turn(context, false) else beginOnNetwork(false) },
            trailing = { SettingsSwitch(state.on) },
        )
        devices.forEachIndexed { index, device ->
            SettingsItem(
                icon = device.kind.icon,
                title = device.name,
                summary = statusText(context, device, now),
                summaryColor = when (device.link) {
                    DeviceLink.OLD_HERE, DeviceLink.OLD_THERE -> MaterialTheme.colorScheme.error
                    else -> MaterialTheme.colorScheme.onSurfaceVariant
                },
                index = index + 1,
                count = count,
                onClick = null,
                trailing = { DeviceButtons(device, onUnpair = { leaving = device.id }) },
            )
        }
        if (state.on) {
            SettingsItem(
                icon = Icons.Outlined.Add,
                title = stringResource(R.string.sync_add),
                summary = null,
                index = count - 1,
                count = count,
                onClick = { beginOnNetwork(true) },
            )
        }
    }

    // It can be unpaired from the other side while the user is asked.
    state.devices.firstOrNull { it.id == leaving }?.let { device ->
        ConfirmDialog(
            icon = Icons.Outlined.LinkOff,
            title = stringResource(R.string.sync_unpair_title),
            message = stringResource(R.string.sync_unpair_message, device.name),
            confirmLabel = stringResource(R.string.remove),
            onConfirm = { Syncing.unpair(device.id) },
            onDismiss = { leaving = null },
        )
    }
    val needed = Transfers.networkPermission
    if (refused && needed != null) {
        ModalBottomSheet(onDismissRequest = { refused = false }, sheetState = rememberPanelSheetState()) {
            PermissionRequest(
                permission = needed,
                icon = Icons.Outlined.Devices,
                title = stringResource(R.string.transfer_permission_title),
                message = stringResource(R.string.transfer_permission),
                onGranted = {
                    refused = false
                    begin()
                },
                modifier = Modifier.verticalScroll(rememberScrollState()).padding(bottom = GroupGap),
            )
        }
    }
}

/** What can be done with a paired device, at the end of its row. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun DeviceButtons(device: PairedDevice, onUnpair: () -> Unit) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(ItemGap),
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.padding(start = RowLeadingGap),
    ) {
        when (device.link) {
            DeviceLink.AWAY -> Unit
            DeviceLink.SYNCING -> Box(Modifier.size(ButtonSize), contentAlignment = Alignment.Center) {
                LoadingIndicator(Modifier.size(SignSize))
            }
            else -> FilledTonalIconButton(onClick = { Syncing.now(device.id) }, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Outlined.Sync, contentDescription = stringResource(R.string.sync_now))
            }
        }
        FilledTonalIconButton(onClick = onUnpair, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Outlined.LinkOff, contentDescription = stringResource(R.string.sync_unpair))
        }
    }
}

/** Where [device] stands at the time [now]. */
@Composable
private fun statusText(context: Context, device: PairedDevice, now: Long): String {
    val locale = LocalConfiguration.current.locales[0]
    val timeFormat = remember(locale) { uploadTimeFormatter(locale) }
    val ago = device.synced?.let { relativeUploadTime(it, now, timeFormat) }
    return when (device.link) {
        DeviceLink.SYNCING -> context.getString(R.string.sync_syncing)
        DeviceLink.OLD_HERE -> context.getString(R.string.sync_old_here)
        DeviceLink.OLD_THERE -> context.getString(R.string.sync_old_there)
        DeviceLink.AWAY -> ago?.let { context.getString(R.string.sync_away_since, it) } ?: context.getString(R.string.sync_away)
        DeviceLink.HERE -> when {
            ago == null -> context.getString(R.string.sync_away)
            now - (device.synced ?: now) < MINUTE -> context.getString(R.string.sync_just_now)
            else -> context.getString(R.string.sync_synced, ago)
        }
    }
}
