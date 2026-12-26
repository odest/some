package dev.odest.some.ui.tools

import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.util.Log
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Smartphone
import androidx.compose.material.icons.outlined.Upload
import androidx.compose.material.icons.outlined.WifiOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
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
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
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
import dev.odest.some.core.Transfer
import dev.odest.some.core.TransferStage
import dev.odest.some.download.Downloads
import dev.odest.some.download.SharedFolder
import dev.odest.some.transfer.PickedText
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.deviceName
import dev.odest.some.transfer.hasEnded
import dev.odest.some.transfer.hasFailed
import dev.odest.some.transfer.missedText
import dev.odest.some.transfer.statusText
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.SectionPager
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.isGranted
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.youtube.SavedKind
import kotlinx.coroutines.flow.drop

/** The two sides of the page. */
private enum class TransferSide(override val label: Int, override val icon: ImageVector) : PagerSection {
    SEND(R.string.transfer_send, Icons.Outlined.Upload),
    RECEIVE(R.string.transfer_receive, Icons.Outlined.Download),
}

private val SearchingSize = 72.dp
private val ProgressTop = 8.dp

/**
 * Files to the devices nearby, and theirs, a side each. To send, the files are picked first and the
 * device under them; one tapped without any picks them for it.
 *
 * It opens over the Tools tab. The first time it asks for access to the network, where Android has
 * that, and from then on others see the phone while the app is open.
 *
 * @param onOpenLibrary Called to show the music or the videos that were received.
 */
@Composable
internal fun TransferScreen(
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpenLibrary: (SavedKind) -> Unit,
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
        Transfers.look(true)
        onStopOrDispose { Transfers.look(false) }
    }
    // What ended was seen, and isn't there the next time. Turning the phone isn't leaving the page.
    val activity = LocalActivity.current
    DisposableEffect(activity) {
        onDispose {
            if (activity?.isChangingConfigurations != true) {
                Transfers.state.value.transfers.filter { it.hasEnded }.forEach { Transfers.forget(it.id) }
            }
        }
    }
    LaunchedEffect(viewModel) {
        viewModel.troubles.collect { Toast.makeText(context, it, Toast.LENGTH_SHORT).show() }
    }
    LaunchedEffect(Unit) {
        Transfers.missed.collect { Toast.makeText(context, missedText(context, it), Toast.LENGTH_SHORT).show() }
    }

    val picked by viewModel.picked.collectAsStateWithLifecycle()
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
    val back = { if (editing) editing = false else onBack() }
    BackHandler(onBack = back)
    val places = rememberSaveableStateHolder()

    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        ToolHeader(stringResource(if (editing) R.string.transfer_picked else R.string.transfer_title), back)
        val needed = Transfers.networkPermission
        if (needed != null && !allowed) {
            PermissionRequest(
                permission = needed,
                icon = Icons.Outlined.Devices,
                title = stringResource(R.string.transfer_permission_title),
                message = stringResource(R.string.transfer_permission),
                onGranted = { allowed = true },
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = GroupGap),
            )
        } else if (editing) {
            PickedList(
                picked = picked,
                bottomPadding = bottomPadding,
                onEdit = {
                    rewritten = it.id
                    writing = true
                },
                onRemove = viewModel::remove,
                onClear = viewModel::clear,
            )
        } else {
            places.SaveableStateProvider("sides") {
                Sides(
                    bottomPadding = bottomPadding,
                    onOpenLibrary = onOpenLibrary,
                    viewModel = viewModel,
                    onPick = { device ->
                        viewModel.waiting = device
                        adding = true
                    },
                    selection = { Selection(viewModel, choose, onEdit = { editing = true }, onAdd = { adding = true }) },
                )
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

@Composable
private fun Sides(
    bottomPadding: Dp,
    onOpenLibrary: (SavedKind) -> Unit,
    viewModel: TransferViewModel,
    onPick: (NearbyDevice) -> Unit,
    selection: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val state by Transfers.state.collectAsStateWithLifecycle()
    val failed by Transfers.failed.collectAsStateWithLifecycle()
    val receives by Transfers.receives.collectAsStateWithLifecycle()
    val pager = rememberPagerState(initialPage = if (receives) 1 else 0) { TransferSide.entries.size }
    // Sending and accepting turn to their side, and swiping there is as good.
    LaunchedEffect(receives) { pager.animateScrollToPage(if (receives) 1 else 0) }
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.drop(1).collect { Transfers.receives.value = it == 1 }
    }
    val trouble: (@Composable () -> Unit)? = when {
        failed -> {
            {
                TransferPanel(
                    title = stringResource(R.string.transfer_failed),
                    message = null,
                    action = { Button(onClick = { Transfers.join(context) }) { Text(stringResource(R.string.retry)) } },
                ) { PanelSign(Icons.Outlined.ErrorOutline, Shapes.failed) }
            }
        }
        state.offline -> {
            {
                TransferPanel(
                    title = stringResource(R.string.transfer_offline),
                    message = stringResource(R.string.transfer_offline_message),
                ) { PanelSign(Icons.Outlined.WifiOff, Shapes.offline) }
            }
        }
        else -> null
    }
    // What has just begun to arrive is put above what the list shows, which would stay where it is.
    val received = rememberLazyListState()
    val newest = state.transfers.firstOrNull { !it.sending }?.id
    LaunchedEffect(newest) { received.animateScrollToItem(0) }
    SectionPager(sections = TransferSide.entries, state = pager, modifier = Modifier.fillMaxSize()) { index ->
        val side = TransferSide.entries[index]
        LazyColumn(
            state = if (side == TransferSide.RECEIVE) received else rememberLazyListState(),
            contentPadding = PaddingValues(
                start = EdgePadding,
                top = SectionSwitcherAreaHeight,
                end = EdgePadding,
                bottom = EdgePadding + bottomPadding,
            ),
            verticalArrangement = Arrangement.spacedBy(SegmentGap),
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier.fillMaxSize(),
        ) {
            when (side) {
                TransferSide.SEND -> send(state, trouble, viewModel, selection, onPick)
                TransferSide.RECEIVE -> receive(state, trouble, onOpenLibrary)
            }
        }
    }
}

/** The shapes behind the panels' icons, one for each state. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private object Shapes {
    val pick = MaterialShapes.Cookie4Sided
    val ready = MaterialShapes.Sunny
    val failed = MaterialShapes.SoftBurst
    val offline = MaterialShapes.Ghostish
}

private val RowWidth = Modifier.widthIn(max = ListMaxWidth)

private fun LazyListScope.send(
    state: NearbyState,
    trouble: (@Composable () -> Unit)?,
    viewModel: TransferViewModel,
    selection: @Composable () -> Unit,
    onPick: (NearbyDevice) -> Unit,
) {
    item(key = "selection") { Column(RowWidth) { selection() } }
    item(key = "devices") {
        Spacer(Modifier.height(GroupGap - SegmentGap * 2))
        GroupHeader(stringResource(R.string.transfer_devices)) { RefreshButton(state) }
    }
    // Those that are gone, too, if what was sent to them last still says how it ended
    val sent = state.transfers.filter { it.sending }
    val devices = (state.devices + sent.map { it.device }).distinctBy { it.id }
    if (devices.isEmpty()) {
        item(key = "no devices") { Box(RowWidth) { if (trouble != null) trouble() else Searching() } }
    } else {
        itemsIndexed(devices, key = { _, device -> device.id }) { index, device ->
            SendRow(
                device = device,
                last = sent.firstOrNull { it.device.id == device.id },
                shape = segmentedShape(index, devices.size),
                viewModel = viewModel,
                onPick = onPick,
                modifier = RowWidth.animateItem(),
            )
        }
    }
}

private fun LazyListScope.receive(state: NearbyState, trouble: (@Composable () -> Unit)?, onOpenLibrary: (SavedKind) -> Unit) {
    val incoming = state.transfers.filterNot { it.sending }
    itemsIndexed(incoming, key = { _, transfer -> transfer.id }) { index, transfer ->
        ReceiveRow(transfer, segmentedShape(index, incoming.size), onOpenLibrary, RowWidth.animateItem())
    }
    item(key = "ready") {
        Column(RowWidth) {
            if (incoming.isNotEmpty()) Spacer(Modifier.height(GroupGap - SegmentGap))
            if (trouble != null) trouble() else Ready()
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
            Icon(Icons.Outlined.Refresh, contentDescription = stringResource(R.string.refresh))
        }
    }
}

/** Runs what is given to it once notifications were asked for, which show how far the files are. */
@Composable
private fun rememberNotified(): (() -> Unit) -> Unit {
    val context = LocalContext.current
    var pending by remember { mutableStateOf<(() -> Unit)?>(null) }
    // They aren't needed, so either answer goes on.
    val launcher = rememberLauncherForActivityResult(RequestPermission()) {
        pending?.invoke()
        pending = null
    }
    return { action ->
        val permission = Downloads.notificationPermission
        if (permission == null || context.isGranted(permission)) {
            action()
        } else {
            pending = action
            launcher.launch(permission)
        }
    }
}

/** A device to send to, which also says how that goes. */
@Composable
private fun SendRow(
    device: NearbyDevice,
    last: Transfer?,
    shape: Shape,
    viewModel: TransferViewModel,
    onPick: (NearbyDevice) -> Unit,
    modifier: Modifier,
) {
    val context = LocalContext.current
    val notified = rememberNotified()
    val moving = last?.takeIf { !it.hasEnded }
    DeviceRow(
        device = device,
        details = last?.let { statusText(context, it) } ?: device.model?.takeIf { it.isNotBlank() },
        failed = last?.hasFailed == true,
        shape = shape,
        onClick = if (moving != null) {
            null
        } else {
            { if (viewModel.picked.value.isEmpty()) onPick(device) else notified { viewModel.send(device) } }
        },
        modifier = modifier,
        below = moving?.let { { Progress(it) } },
    ) {
        when {
            moving != null -> StopButton(moving)
            last?.stage == TransferStage.DONE && !last.hasFailed -> Icon(
                imageVector = Icons.Filled.CheckCircle,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(end = ItemGap),
            )
            else -> Icon(
                imageVector = Icons.AutoMirrored.Outlined.Send,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(end = ItemGap),
            )
        }
    }
}

/** What another device sends, or where it is once it is there. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ReceiveRow(transfer: Transfer, shape: Shape, onOpenLibrary: (SavedKind) -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    val saved by Transfers.saved.collectAsStateWithLifecycle()
    val folders = saved[transfer.id].orEmpty()
    DeviceRow(
        device = transfer.device,
        details = statusText(context, transfer),
        failed = transfer.hasFailed,
        shape = shape,
        onClick = null,
        modifier = modifier,
        below = if (!transfer.hasEnded) {
            { Progress(transfer) }
        } else if (folders.isNotEmpty()) {
            {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(ItemGap),
                    modifier = Modifier.padding(top = ItemGap),
                ) {
                    if (folders.any { it != SharedFolder.DOWNLOADS }) {
                        PlaceButton(Icons.Outlined.Folder, stringResource(R.string.transfer_in_library)) {
                            onOpenLibrary(if (SharedFolder.MUSIC in folders) SavedKind.MUSIC else SavedKind.VIDEO)
                        }
                    }
                    if (SharedFolder.DOWNLOADS in folders) {
                        PlaceButton(Icons.Outlined.Download, stringResource(R.string.transfer_in_downloads)) { showDownloads(context) }
                    }
                }
            }
        } else {
            null
        },
    ) {
        if (transfer.hasEnded) {
            FilledTonalIconButton(onClick = { Transfers.forget(transfer.id) }, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.close))
            }
        } else {
            StopButton(transfer)
        }
    }
}

@Composable
private fun PlaceButton(icon: ImageVector, label: String, onClick: () -> Unit) {
    FilledTonalButton(onClick = onClick) {
        Icon(icon, contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
        Spacer(Modifier.size(ButtonDefaults.IconSpacing))
        Text(label)
    }
}

/** Opens the system's list of what is in Downloads. */
private fun showDownloads(context: Context) = try {
    context.startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
} catch (e: ActivityNotFoundException) {
    Log.w("Some", "Nothing shows the downloads", e)
    Unit
}

@Composable
private fun StopButton(transfer: Transfer) {
    FilledTonalIconButton(onClick = { Transfers.stop(transfer.id) }, shapes = IconButtonDefaults.shapes()) {
        Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.stop))
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Progress(transfer: Transfer) {
    val modifier = Modifier.fillMaxWidth().padding(top = ProgressTop)
    if (transfer.stage == TransferStage.ASKING) {
        LinearWavyProgressIndicator(modifier)
    } else {
        LinearWavyProgressIndicator(progress = { transfer.progress }, modifier = modifier)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Searching() {
    TransferPanel(
        title = stringResource(R.string.transfer_searching),
        message = stringResource(R.string.transfer_searching_message),
    ) { ContainedLoadingIndicator(Modifier.size(SearchingSize)) }
}

@Composable
private fun Ready() {
    val context = LocalContext.current
    TransferPanel(
        title = stringResource(R.string.transfer_ready),
        message = stringResource(R.string.transfer_ready_message, remember { deviceName(context) }),
    ) { PanelSign(Icons.Outlined.Smartphone, Shapes.ready) }
}
