package dev.odest.some.ui.tools

import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material.icons.outlined.WifiOff
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.core.NearbyDevice
import dev.odest.some.core.NearbyState
import dev.odest.some.core.TransferStage
import dev.odest.some.transfer.PickedText
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.deviceName
import dev.odest.some.transfer.hasEnded
import dev.odest.some.transfer.missedText
import dev.odest.some.transfer.statusText
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.segmentedShape

private val SearchingSize = 72.dp
private val RowWidth = Modifier.widthIn(max = ListMaxWidth)

/**
 * Files, folders and texts to the devices nearby. What is to be sent is picked first and the device
 * under it. A device that is tapped without anything picked asks what it should get. Each transfer,
 * from here or from another device, then has a page of its own, until the user is done with it.
 *
 * It opens over the Tools tab. The first time it asks for access to the network, where Android has
 * that, and from then on others see the phone while the app is open.
 *
 * @param onPlayFile Called to play a song or a video that was received.
 */
@Composable
internal fun TransferScreen(
    bottomPadding: Dp,
    onBack: () -> Unit,
    onPlayFile: (uri: Uri, isAudio: Boolean) -> Unit,
    viewModel: TransferViewModel = viewModel(),
) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(Transfers.mayUseNetwork(context)) }
    // Opening the tool is asking for it, so access is asked for right away.
    val permission = rememberLauncherForActivityResult(RequestPermission()) { allowed = it }
    LaunchedEffect(Unit) {
        Transfers.networkPermission?.takeIf { !allowed }?.let(permission::launch)
    }
    // Picks up access given or taken in the system's settings.
    LifecycleResumeEffect(Unit) {
        allowed = Transfers.mayUseNetwork(context)
        onPauseOrDispose { }
    }
    LifecycleStartEffect(allowed) {
        if (allowed) Transfers.join(context)
        onStopOrDispose { }
    }
    // What ended was seen, and isn't there the next time. Turning the phone isn't leaving the page.
    val activity = LocalActivity.current
    DisposableEffect(activity) {
        onDispose {
            if (activity?.isChangingConfigurations != true) {
                Transfers.opened.value = null
                Transfers.state.value.transfers.filter { it.hasEnded }.forEach { Transfers.close(it.id) }
            }
        }
    }
    LaunchedEffect(viewModel) {
        viewModel.troubles.collect { Toast.makeText(context, it, Toast.LENGTH_SHORT).show() }
    }
    LaunchedEffect(Unit) {
        Transfers.missed.collect { Toast.makeText(context, missedText(context, it), Toast.LENGTH_SHORT).show() }
    }
    // What was accepted here shows here.
    LaunchedEffect(Unit) {
        Transfers.news.collect { if (!it.hasEnded) Transfers.opened.value = it.id }
    }

    val state by Transfers.state.collectAsStateWithLifecycle()
    val picked by viewModel.picked.collectAsStateWithLifecycle()
    val opened by Transfers.opened.collectAsStateWithLifecycle()
    val transfer = state.transfers.firstOrNull { it.id == opened }
    var stopping by rememberSaveable { mutableStateOf(false) }
    // Whether what is picked is being looked through, on a page of its own.
    var editing by rememberSaveable { mutableStateOf(false) }
    var adding by rememberSaveable { mutableStateOf(false) }
    var writing by rememberSaveable { mutableStateOf(false) }
    // The id of the text that is written anew, or null for another one.
    var rewritten by rememberSaveable { mutableStateOf<Long?>(null) }
    // Without anything picked there is nothing to look through.
    LaunchedEffect(picked.isEmpty()) { if (picked.isEmpty()) editing = false }
    val choose = rememberPicker(viewModel, onWrite = {
        rewritten = null
        writing = true
    })
    val back = {
        when {
            transfer?.stage == TransferStage.MOVING -> stopping = true
            transfer != null -> viewModel.finish(transfer)
            editing -> editing = false
            else -> onBack()
        }
    }
    BackHandler(onBack = back)
    val places = rememberSaveableStateHolder()

    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        val title = when {
            transfer != null -> transfer.title
            editing -> R.string.transfer_picked
            else -> R.string.transfer_title
        }
        ToolHeader(stringResource(title), back) { if (transfer == null && !editing && allowed) AboutButton(state) }
        val needed = Transfers.networkPermission
        when {
            needed != null && !allowed -> PermissionRequest(
                permission = needed,
                icon = Icons.Outlined.Devices,
                title = stringResource(R.string.transfer_permission_title),
                message = stringResource(R.string.transfer_permission),
                onGranted = { allowed = true },
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = GroupGap),
            )
            transfer != null -> places.SaveableStateProvider(transfer.id) {
                TransferPage(
                    transfer = transfer,
                    bottomPadding = bottomPadding,
                    onPlayFile = onPlayFile,
                    onStop = { stopping = true },
                    onFinish = { viewModel.finish(transfer) },
                )
            }
            editing -> PickedList(
                picked = picked,
                bottomPadding = bottomPadding,
                onEdit = {
                    rewritten = it.id
                    writing = true
                },
                onRemove = viewModel::remove,
                onClear = viewModel::clear,
            )
            else -> places.SaveableStateProvider("home") {
                Home(
                    state = state,
                    bottomPadding = bottomPadding,
                    onSend = { device ->
                        if (picked.isEmpty()) {
                            viewModel.waiting = device
                            adding = true
                        } else {
                            viewModel.send(device)
                        }
                    },
                ) { Selection(viewModel, choose, onEdit = { editing = true }, onAdd = { adding = true }) }
            }
        }
    }

    if (adding) {
        AddSheet(
            onChoose = {
                adding = false
                choose(it)
            },
            onDismiss = {
                adding = false
                viewModel.waiting = null
            },
        )
    }
    if (writing) {
        val before = picked.firstOrNull { it.id == rewritten } as? PickedText
        WriteDialog(
            before = before,
            onDone = {
                writing = false
                viewModel.write(it, before)
            },
            onDismiss = {
                writing = false
                viewModel.waiting = null
            },
        )
    }
    // It can end while the user is asked.
    LaunchedEffect(transfer?.stage) { if (transfer?.stage != TransferStage.MOVING) stopping = false }
    if (stopping && transfer != null) {
        StopDialog(onStop = { viewModel.finish(transfer) }, onDismiss = { stopping = false })
    }
}

/** Shows who this phone is to the others, and where they reach it. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun AboutButton(state: NearbyState) {
    val context = LocalContext.current
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Outlined.Info, contentDescription = stringResource(R.string.transfer_about))
        }
        DropdownMenu(
            expanded = open,
            onDismissRequest = { open = false },
            shape = RoundedCornerShape(CoverCorner),
            // It stands out from the card it opens over.
            containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
        ) {
            val facts = buildList {
                add(R.string.transfer_name to deviceName(context))
                // The others are those that most devices don't reach.
                state.addresses.firstOrNull()?.takeIf { state.visible }?.let {
                    add(R.string.transfer_address to it)
                    add(R.string.transfer_port to state.port.toString())
                }
            }
            // With the menu's own room over and under what it holds, as far from every side.
            Facts(facts, Modifier.padding(horizontal = EdgePadding, vertical = ItemGap))
        }
    }
}

/** What is picked, under its title. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Selection(viewModel: TransferViewModel, onChoose: (Source) -> Unit, onEdit: () -> Unit, onAdd: () -> Unit) {
    val picked by viewModel.picked.collectAsStateWithLifecycle()
    val reading by viewModel.reading.collectAsStateWithLifecycle()
    GroupHeader(stringResource(R.string.transfer_picked)) {
        if (reading > 0) LoadingIndicator(Modifier.padding(horizontal = ItemGap).size(IconButtonDefaults.mediumIconSize))
        if (picked.isNotEmpty()) {
            IconButton(onClick = viewModel::clear, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.clear))
            }
        }
    }
    SelectionCard(picked, onChoose, onEdit, onAdd)
}

/** The [selection] over the devices it can go to, which are only looked for while they are in sight. */
@Composable
private fun Home(state: NearbyState, bottomPadding: Dp, onSend: (NearbyDevice) -> Unit, selection: @Composable () -> Unit) {
    val context = LocalContext.current
    val failed by Transfers.failed.collectAsStateWithLifecycle()
    LifecycleStartEffect(Unit) {
        Transfers.look(true)
        onStopOrDispose { Transfers.look(false) }
    }
    val running = state.transfers.filterNot { it.hasEnded }
    // Those that are gone, too, if something still goes on with them.
    val devices = (state.devices + running.map { it.device }).distinctBy { it.id }
    LazyColumn(
        contentPadding = PaddingValues(start = EdgePadding, top = EdgePadding, end = EdgePadding, bottom = EdgePadding + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(SegmentGap),
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "selection") { Column(RowWidth) { selection() } }
        item(key = "devices") {
            Spacer(Modifier.height(GroupGap - SegmentGap * 2))
            GroupHeader(stringResource(R.string.transfer_devices), RowWidth) { if (!failed) RefreshButton(state) }
        }
        if (failed || devices.isEmpty()) {
            item(key = "no devices") { NoDevices(failed, state.offline, RowWidth) }
        } else {
            itemsIndexed(devices, key = { _, device -> device.id }) { index, device ->
                val moving = running.firstOrNull { it.device.id == device.id }
                PictureRow(
                    title = device.name,
                    details = moving?.let { statusText(context, it) } ?: device.model?.takeIf { it.isNotBlank() },
                    titleLines = 2,
                    shape = segmentedShape(index, devices.size),
                    picture = { DevicePicture(device.id, device.kind) },
                    onClick = { if (moving != null) Transfers.opened.value = moving.id else onSend(device) },
                    modifier = RowWidth.animateItem(),
                ) {
                    RowSign(if (moving != null) Icons.AutoMirrored.Outlined.KeyboardArrowRight else Icons.AutoMirrored.Outlined.Send)
                }
            }
        }
    }
}

/** Why there are no devices, or that they are looked for. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun NoDevices(failed: Boolean, offline: Boolean, modifier: Modifier) {
    val context = LocalContext.current
    Box(modifier) {
        when {
            failed -> TransferPanel(
                title = stringResource(R.string.transfer_failed),
                message = null,
                action = {
                    FilledTonalButton(onClick = { Transfers.join(context) }, shapes = ButtonDefaults.shapes()) {
                        Text(stringResource(R.string.retry))
                    }
                },
            ) { PanelSign(Icons.Outlined.ErrorOutline, MaterialShapes.SoftBurst) }
            offline -> TransferPanel(
                title = stringResource(R.string.transfer_offline),
                message = stringResource(R.string.transfer_offline_message),
            ) { PanelSign(Icons.Outlined.WifiOff, MaterialShapes.Ghostish) }
            else -> TransferPanel(
                title = stringResource(R.string.transfer_searching),
                message = stringResource(R.string.transfer_searching_message),
            ) { ContainedLoadingIndicator(Modifier.size(SearchingSize)) }
        }
    }
}

/** Looks for devices anew, and shows how long that takes. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun RefreshButton(state: NearbyState) {
    IconButton(
        onClick = Transfers::refresh,
        enabled = state.visible && !state.refreshing,
        shapes = IconButtonDefaults.shapes(),
    ) {
        if (state.refreshing) {
            LoadingIndicator(Modifier.size(IconButtonDefaults.mediumIconSize))
        } else {
            Icon(Icons.Outlined.Sync, contentDescription = stringResource(R.string.transfer_search))
        }
    }
}
