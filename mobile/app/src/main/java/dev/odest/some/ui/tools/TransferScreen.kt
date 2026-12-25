package dev.odest.some.ui.tools

import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.text.format.Formatter
import android.util.Log
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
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
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.Send
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.ExpandMore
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
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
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
import dev.odest.some.transfer.PickedFile
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.deviceName
import dev.odest.some.transfer.hasEnded
import dev.odest.some.transfer.hasFailed
import dev.odest.some.transfer.missedText
import dev.odest.some.transfer.statusText
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.IconButtonEdgeInset
import dev.odest.some.ui.components.IconRowHorizontalPadding
import dev.odest.some.ui.components.IconRowVerticalPadding
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.RowLeadingGap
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

/** How many of the picked files are shown before the rest is asked for, so the devices stay in view. */
private const val FEW_FILES = 3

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
    BackHandler(onBack = onBack)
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
        viewModel.unreadable.collect { Toast.makeText(context, R.string.transfer_unreadable, Toast.LENGTH_SHORT).show() }
    }
    LaunchedEffect(Unit) {
        Transfers.missed.collect { Toast.makeText(context, missedText(context, it), Toast.LENGTH_SHORT).show() }
    }

    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(start = IconButtonEdgeInset, top = EdgePadding, end = EdgePadding).height(HeaderHeight),
        ) {
            IconButton(onClick = onBack, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.back))
            }
            Text(
                text = stringResource(R.string.transfer_title),
                style = MaterialTheme.typography.titleLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = ItemGap).semantics { heading() },
            )
        }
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
        } else {
            Sides(bottomPadding, onOpenLibrary, viewModel)
        }
    }
}

@Composable
private fun Sides(bottomPadding: Dp, onOpenLibrary: (SavedKind) -> Unit, viewModel: TransferViewModel) {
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
                TransferSide.SEND -> send(state, trouble, viewModel)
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

private fun LazyListScope.send(state: NearbyState, trouble: (@Composable () -> Unit)?, viewModel: TransferViewModel) {
    item(key = "files") { FilesToSend(viewModel) }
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

@Composable
private fun GroupHeader(title: String, buttons: (@Composable () -> Unit)? = null) {
    Row(verticalAlignment = Alignment.CenterVertically, modifier = RowWidth.fillMaxWidth().heightIn(min = HeaderHeight)) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        buttons?.invoke()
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

/** The files that will be sent, or the button that picks them. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun FilesToSend(viewModel: TransferViewModel) {
    val context = LocalContext.current
    val files by viewModel.files.collectAsStateWithLifecycle()
    val reading by viewModel.reading.collectAsStateWithLifecycle()
    var showAll by rememberSaveable { mutableStateOf(false) }
    val pick = rememberPicker(viewModel)
    Column(RowWidth, verticalArrangement = Arrangement.spacedBy(SegmentGap)) {
        if (files.isEmpty()) {
            GroupHeader(stringResource(R.string.transfer_files))
            TransferPanel(
                title = null,
                message = null,
                action = {
                    Button(onClick = { pick(null) }, enabled = !reading) {
                        if (reading) {
                            LoadingIndicator(Modifier.size(ButtonDefaults.IconSize))
                        } else {
                            Icon(Icons.Outlined.Add, contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
                        }
                        Spacer(Modifier.size(ButtonDefaults.IconSpacing))
                        Text(stringResource(R.string.transfer_choose))
                    }
                },
            ) { PanelSign(Icons.Outlined.Upload, Shapes.pick, small = true) }
            return@Column
        }
        val size = Formatter.formatShortFileSize(context, files.sumOf { it.size })
        GroupHeader(pluralStringResource(R.plurals.file_count, files.size, files.size) + " · " + size) {
            IconButton(onClick = { pick(null) }, enabled = !reading, shapes = IconButtonDefaults.shapes()) {
                if (reading) {
                    LoadingIndicator(Modifier.size(IconButtonDefaults.mediumIconSize))
                } else {
                    Icon(Icons.Outlined.Add, contentDescription = stringResource(R.string.transfer_add))
                }
            }
            IconButton(onClick = viewModel::clear, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.clear))
            }
        }
        val isShort = files.size > FEW_FILES + 1 && !showAll
        val shown = if (isShort) files.take(FEW_FILES) else files
        val count = if (isShort) FEW_FILES + 1 else files.size
        shown.forEachIndexed { index, file -> PickedRow(file, segmentedShape(index, count)) { viewModel.remove(file) } }
        if (isShort) ShowAllRow(segmentedShape(count - 1, count)) { showAll = true }
    }
}

@Composable
private fun PickedRow(file: PickedFile, shape: Shape, onRemove: () -> Unit) {
    FileRow(file.name, Formatter.formatShortFileSize(LocalContext.current, file.size), shape) {
        FilledTonalIconButton(onClick = onRemove, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.remove))
        }
    }
}

@Composable
private fun ShowAllRow(shape: Shape, onClick: () -> Unit) {
    Surface(onClick = onClick, shape = shape, color = MaterialTheme.colorScheme.surfaceContainer, modifier = Modifier.fillMaxWidth()) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(RowLeadingGap),
            modifier = Modifier.padding(horizontal = IconRowHorizontalPadding, vertical = IconRowVerticalPadding).heightIn(min = 24.dp),
        ) {
            Icon(Icons.Outlined.ExpandMore, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(stringResource(R.string.show_all), style = MaterialTheme.typography.titleMedium)
        }
    }
}

/** Opens the system's screen for picking files, for a device if one was tapped. */
@Composable
private fun rememberPicker(viewModel: TransferViewModel): (NearbyDevice?) -> Unit {
    val launcher = rememberLauncherForActivityResult(OpenMultipleDocuments()) { uris ->
        Transfers.picking(false)
        viewModel.add(uris)
    }
    return { device ->
        viewModel.device = device
        // Leaving for it isn't leaving the app.
        Transfers.picking(true)
        launcher.launch(arrayOf("*/*"))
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
private fun SendRow(device: NearbyDevice, last: Transfer?, shape: Shape, viewModel: TransferViewModel, modifier: Modifier) {
    val context = LocalContext.current
    val pick = rememberPicker(viewModel)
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
            { if (viewModel.files.value.isEmpty()) pick(device) else notified { viewModel.send(device) } }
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
        Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.transfer_stop))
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
