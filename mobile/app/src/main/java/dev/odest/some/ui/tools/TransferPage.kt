package dev.odest.some.ui.tools

import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.text.format.Formatter
import android.util.Log
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.annotation.StringRes
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.outlined.ArrowDownward
import androidx.compose.material.icons.outlined.ExpandLess
import androidx.compose.material.icons.outlined.ExpandMore
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ProgressIndicatorDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.WavyProgressIndicatorDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.window.core.layout.WindowSizeClass
import dev.odest.some.R
import dev.odest.some.core.DeviceKind
import dev.odest.some.core.FileFate
import dev.odest.some.core.Transfer
import dev.odest.some.core.TransferFile
import dev.odest.some.core.TransferStage
import dev.odest.some.download.Downloads
import dev.odest.some.download.SharedFolder
import dev.odest.some.transfer.Picked
import dev.odest.some.transfer.SavedFile
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.deviceName
import dev.odest.some.transfer.hasEnded
import dev.odest.some.transfer.maker
import dev.odest.some.transfer.mimeType
import dev.odest.some.transfer.sharedFolder
import dev.odest.some.transfer.statusText
import dev.odest.some.transfer.timeLeft
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.SheetButtonHeight
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.isGranted
import dev.odest.some.ui.components.segmentedShape

/** Between the title of a card and what is under it. */
private val TitleGap = 12.dp

/** As high as the line that is there once a file has arrived, so that its row stays as it is. */
private val ProgressLineHeight = 20.dp
private val ReasonIconSize = 18.dp

private val RowWidth = Modifier.widthIn(max = ListMaxWidth)

/** Whether files have begun to move, or never will. Before, the other side is still asked. */
private val Transfer.wasTaken: Boolean get() = hasBegun || stage == TransferStage.DONE

@get:StringRes
internal val Transfer.title: Int
    get() = when {
        !wasTaken -> R.string.transfer_asking_title
        sending -> R.string.transfer_sending_title
        else -> R.string.transfer_receiving_title
    }

/**
 * A [transfer], from when it is offered until the user is done with it.
 *
 * @param onStop Called to have the user asked whether it should stop.
 * @param onFinish Called once the user is done with it.
 */
@Composable
internal fun TransferPage(
    transfer: Transfer,
    bottomPadding: Dp,
    onPlayFile: (uri: Uri, isAudio: Boolean) -> Unit,
    onStop: () -> Unit,
    onFinish: () -> Unit,
) {
    val context = LocalContext.current
    // Notifications show how far it is while the app is away. They aren't needed, so any answer goes.
    val launcher = rememberLauncherForActivityResult(RequestPermission()) {}
    LaunchedEffect(transfer.id) {
        val permission = Downloads.notificationPermission
        if (permission != null && !context.isGranted(permission)) launcher.launch(permission)
    }
    if (transfer.wasTaken) Files(transfer, bottomPadding, onPlayFile, onStop, onFinish) else Asking(transfer, bottomPadding, onFinish)
}

/** This phone and the device that is asked, and what it said if it doesn't want anything. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Asking(transfer: Transfer, bottomPadding: Dp, onFinish: () -> Unit) {
    val context = LocalContext.current
    val name = remember { deviceName(context) }
    val only = segmentedShape(0, 1)
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier.fillMaxSize().padding(horizontal = EdgePadding).padding(top = EdgePadding, bottom = EdgePadding + bottomPadding),
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(EdgePadding),
            modifier = RowWidth.weight(1f).verticalScroll(rememberScrollState()),
        ) {
            PictureRow(name, maker, only, picture = { DevicePicture(name, DeviceKind.PHONE) }, titleLines = 2)
            Icon(Icons.Outlined.ArrowDownward, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            val device = transfer.device
            PictureRow(device.name, device.model?.takeIf { it.isNotBlank() }, only, picture = { DevicePicture(device.id, device.kind) }, titleLines = 2)
        }
        Text(
            text = when (transfer.stage) {
                TransferStage.REFUSED -> stringResource(R.string.transfer_asking_declined)
                TransferStage.BUSY -> stringResource(R.string.transfer_asking_busy)
                else -> statusText(context, transfer)
            },
            style = MaterialTheme.typography.bodyLarge,
            color = if (transfer.hasEnded) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(vertical = EdgePadding),
        )
        FilledTonalButton(
            onClick = onFinish,
            shapes = ButtonDefaults.shapes(),
            contentPadding = ButtonDefaults.contentPaddingFor(SheetButtonHeight),
            modifier = Modifier.heightIn(min = SheetButtonHeight),
        ) {
            if (!transfer.hasEnded) {
                Icon(Icons.Filled.Close, contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
                Spacer(Modifier.size(ButtonDefaults.IconSpacing))
            }
            Text(stringResource(if (transfer.hasEnded) R.string.close else R.string.cancel))
        }
    }
}

/** How far all of it is, over what becomes of each file. */
@Composable
private fun Files(
    transfer: Transfer,
    bottomPadding: Dp,
    onPlayFile: (uri: Uri, isAudio: Boolean) -> Unit,
    onStop: () -> Unit,
    onFinish: () -> Unit,
) {
    val context = LocalContext.current
    val saved = Transfers.saved.collectAsStateWithLifecycle().value[transfer.id].orEmpty()
    val sent = remember(transfer.id) { Transfers.sentWith(transfer.id) }
    var asked by remember { mutableStateOf<SavedFile?>(null) }
    var failure by rememberSaveable { mutableStateOf<Int?>(null) }
    // It stays while the files are scrolled under it, unless it leaves them no room.
    val isLow = LocalWindowInfo.current.containerDpSize.height < WindowSizeClass.HEIGHT_DP_MEDIUM_LOWER_BOUND.dp
    val total = @Composable { Total(transfer, onStop, onFinish) }
    // One of its own for each, as what comes above the files wouldn't be scrolled to.
    val list = key(isLow) { rememberLazyListState() }
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxSize().padding(top = EdgePadding)) {
        if (!isLow) Column(RowWidth.padding(start = EdgePadding, end = EdgePadding, bottom = ItemGap)) { total() }
        LazyColumn(
            state = list,
            contentPadding = PaddingValues(
                start = EdgePadding,
                top = if (isLow) 0.dp else GroupGap - ItemGap,
                end = EdgePadding,
                bottom = EdgePadding + bottomPadding,
            ),
            verticalArrangement = Arrangement.spacedBy(SegmentGap),
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier.fillMaxSize(),
        ) {
            if (isLow) item(key = "total") { Column(RowWidth.padding(bottom = GroupGap - SegmentGap)) { total() } }
            item(key = "files") { GroupHeader(stringResource(R.string.transfer_files), RowWidth) }
            itemsIndexed(transfer.files, key = { index, _ -> index }) { index, file ->
                val here = saved[index]
                FileRow(
                    file = file,
                    picked = sent?.getOrNull(index),
                    saved = here,
                    shape = segmentedShape(index, transfer.files.size),
                    onAgain = if (transfer.sending && transfer.hasEnded) {
                        { Transfers.sendAgain(context, transfer.id, index) }
                    } else {
                        null
                    },
                    onClick = when {
                        here != null -> ({ asked = here })
                        file.reason != null -> ({ failure = file.reason })
                        else -> null
                    },
                    modifier = RowWidth,
                )
            }
        }
    }
    asked?.let { file ->
        OpenDialog(
            onOpen = { open(context, file, onPlayFile) },
            onShow = { showInFolder(context, file) },
            onDismiss = { asked = null },
        )
    }
    failure?.let { ReasonDialog(it) { failure = null } }
}

/** How far all the files of a [transfer] are together. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Total(transfer: Transfer, onStop: () -> Unit, onFinish: () -> Unit) {
    val context = LocalContext.current
    var detailed by rememberSaveable { mutableStateOf(false) }
    Surface(
        shape = RoundedCornerShape(ContainerCorner),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(EdgePadding)) {
            val left = transfer.timeLeft
            Text(
                text = when (transfer.stage) {
                    TransferStage.MOVING -> if (left != null) stringResource(R.string.transfer_total_left, left) else stringResource(R.string.transfer_total)
                    TransferStage.DONE -> stringResource(if (transfer.failed > 0) R.string.transfer_finished_errors else R.string.transfer_finished)
                    else -> statusText(context, transfer)
                },
                style = MaterialTheme.typography.titleMedium,
            )
            Progress(transfer.progress, still = transfer.hasEnded, Modifier.padding(top = TitleGap).fillMaxWidth())
            if (detailed) {
                fun size(bytes: Long) = Formatter.formatShortFileSize(context, bytes)
                val facts = buildList {
                    add(R.string.transfer_device to transfer.device.name)
                    add(R.string.transfer_files to "${transfer.arrived} / ${transfer.count}")
                    add(R.string.transfer_size to "${size(transfer.moved)} / ${size(transfer.size)}")
                    if (transfer.stage == TransferStage.MOVING) {
                        add(R.string.transfer_speed to context.getString(R.string.transfer_speed_value, size(transfer.speed)))
                    }
                }
                Facts(facts, Modifier.padding(top = TitleGap))
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(ItemGap, Alignment.End),
                modifier = Modifier.padding(top = EdgePadding).fillMaxWidth(),
            ) {
                TextButton(onClick = { detailed = !detailed }, shapes = ButtonDefaults.shapes()) {
                    Icon(
                        imageVector = if (detailed) Icons.Outlined.ExpandLess else Icons.Outlined.ExpandMore,
                        contentDescription = null,
                        modifier = Modifier.size(ButtonDefaults.IconSize),
                    )
                    Spacer(Modifier.size(ButtonDefaults.IconSpacing))
                    Text(stringResource(if (detailed) R.string.transfer_details_hide else R.string.transfer_details))
                }
                if (transfer.hasEnded) {
                    Button(onClick = onFinish, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.transfer_done)) }
                } else {
                    FilledTonalButton(onClick = onStop, shapes = ButtonDefaults.shapes()) {
                        Icon(Icons.Filled.Close, contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
                        Spacer(Modifier.size(ButtonDefaults.IconSpacing))
                        Text(stringResource(R.string.cancel))
                    }
                }
            }
        }
    }
}

/** How far something is. It has waves until it stands [still]. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Progress(progress: Float, still: Boolean, modifier: Modifier) {
    val shown by animateFloatAsState(progress, ProgressIndicatorDefaults.ProgressAnimationSpec, label = "progress")
    LinearWavyProgressIndicator(
        progress = { shown },
        amplitude = { if (still) 0f else WavyProgressIndicatorDefaults.indicatorAmplitude(it) },
        modifier = modifier,
    )
}

/** What some [facts] are called and what they are, in two columns. */
@Composable
internal fun Facts(facts: List<Pair<Int, String>>, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(EdgePadding)) {
        Column(verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
            facts.forEach { (name, _) ->
                Text(
                    text = stringResource(name),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
            facts.forEach { (_, value) ->
                Text(value, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** Why a file didn't arrive, or null if nothing went wrong with it. */
@get:StringRes
private val TransferFile.reason: Int?
    get() = when (fate) {
        FileFate.UNREAD -> R.string.transfer_error_unread
        FileFate.UNTAKEN -> R.string.transfer_error_untaken
        FileFate.UNSAVED -> R.string.transfer_error_unsaved
        FileFate.DAMAGED -> R.string.transfer_error_damaged
        FileFate.LEFT -> R.string.transfer_error_left
        FileFate.WAITING, FileFate.MOVING, FileFate.ARRIVED, FileFate.UNWANTED -> null
    }

/**
 * What becomes of a [file] of a transfer, which was [picked] here, or is [saved] here once it has come.
 *
 * @param onAgain Offers it once more, or null if that can't be done.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun FileRow(
    file: TransferFile,
    picked: Picked?,
    saved: SavedFile?,
    shape: Shape,
    onAgain: (() -> Unit)?,
    onClick: (() -> Unit)?,
    modifier: Modifier,
) {
    val size = Formatter.formatShortFileSize(LocalContext.current, file.size)
    val moves = file.fate == FileFate.MOVING
    val failed = file.reason != null
    PictureRow(
        title = picked?.title ?: file.name.substringAfterLast('/'),
        details = when {
            moves || failed -> null
            file.fate == FileFate.WAITING -> "$size · ${stringResource(R.string.transfer_queued)}"
            file.fate == FileFate.UNWANTED -> stringResource(R.string.transfer_skipped)
            else -> size
        },
        shape = shape,
        picture = { if (picked != null) PickedPicture(picked) else FilePicture(file.name, saved?.uri) },
        onClick = onClick,
        below = if (moves || failed) ({ FileCourse(file, size) }) else null,
        modifier = modifier,
    ) {
        if (file.fate == FileFate.ARRIVED) RowSign(Icons.Filled.CheckCircle, MaterialTheme.colorScheme.primary)
        if (failed && onAgain != null) {
            FilledTonalIconButton(onClick = onAgain, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Outlined.Refresh, contentDescription = stringResource(R.string.retry))
            }
        }
    }
}

/** How far a [file] of this [size] is, or that something went wrong with it. */
@Composable
private fun FileCourse(file: TransferFile, size: String) {
    val moves = file.reason == null
    Row(
        horizontalArrangement = Arrangement.spacedBy(if (moves) EdgePadding else SupportingGap),
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.padding(top = SupportingGap).heightIn(min = ProgressLineHeight),
    ) {
        if (moves) {
            Progress(file.progress, still = false, Modifier.weight(1f))
            Text(size, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            val color = MaterialTheme.colorScheme.error
            Text(stringResource(R.string.transfer_error), style = MaterialTheme.typography.bodyMedium, color = color)
            Icon(
                imageVector = Icons.Filled.Info,
                contentDescription = stringResource(R.string.transfer_error_details),
                tint = color,
                modifier = Modifier.size(ReasonIconSize),
            )
        }
    }
}

/** Asks before files that are on their way are left. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun StopDialog(onStop: () -> Unit, onDismiss: () -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text(stringResource(R.string.transfer_stop_title)) },
    text = { Text(stringResource(R.string.transfer_stop_message)) },
    confirmButton = {
        Button(onClick = onStop, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.transfer_stop)) }
    },
    dismissButton = {
        TextButton(onClick = onDismiss, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.transfer_stop_continue)) }
    },
)

/** Says why a file didn't arrive. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ReasonDialog(@StringRes reason: Int, onDismiss: () -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text(stringResource(R.string.transfer_error)) },
    text = { Text(stringResource(reason)) },
    confirmButton = {
        TextButton(onClick = onDismiss, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.close)) }
    },
)

/** Asks what to do with a file that came. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun OpenDialog(onOpen: () -> Unit, onShow: () -> Unit, onDismiss: () -> Unit) {
    @Composable
    fun Choice(label: Int, action: () -> Unit) = TextButton(
        onClick = {
            onDismiss()
            action()
        },
        shapes = ButtonDefaults.shapes(),
    ) { Text(stringResource(label)) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.transfer_open_title)) },
        text = { Text(stringResource(R.string.transfer_open_message)) },
        confirmButton = { Choice(R.string.transfer_open, onOpen) },
        dismissButton = {
            Choice(R.string.media_show_in_folder, onShow)
            Choice(R.string.close) {}
        },
    )
}

/** Opens a [file] that came: a song or a video here, and any other as Android does. */
private fun open(context: Context, file: SavedFile, onPlayFile: (uri: Uri, isAudio: Boolean) -> Unit) {
    val type = mimeType(file.name)
    val folder = sharedFolder(type)
    if (folder != SharedFolder.DOWNLOADS) return onPlayFile(file.uri, folder == SharedFolder.MUSIC)
    val intent = Intent(Intent.ACTION_VIEW).setDataAndType(file.uri, type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    if (!context.start(intent)) Toast.makeText(context, R.string.transfer_open_failed, Toast.LENGTH_SHORT).show()
}

/** Opens the folder that [file] is in, or the list of all downloads where nothing shows folders. */
private fun showInFolder(context: Context, file: SavedFile) {
    val folder = DocumentsContract.buildDocumentUri(STORAGE_AUTHORITY, "primary:${file.path}")
    val intent = Intent(Intent.ACTION_VIEW).setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR)
    if (!context.start(intent)) context.start(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS))
}

/** What Android calls the files of the shared storage. */
private const val STORAGE_AUTHORITY = "com.android.externalstorage.documents"

/** Starts what [intent] asks for, and says whether there is anything for it. */
private fun Context.start(intent: Intent): Boolean = try {
    startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    true
} catch (e: ActivityNotFoundException) {
    Log.i("Some", "Nothing opens this", e)
    false
}
