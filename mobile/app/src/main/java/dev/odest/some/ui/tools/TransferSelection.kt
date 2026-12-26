package dev.odest.some.ui.tools

import android.content.ActivityNotFoundException
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.OpenDocumentTree
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.annotation.StringRes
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
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Subject
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import dev.odest.some.transfer.Picked
import dev.odest.some.transfer.PickedText
import dev.odest.some.transfer.Transfers
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.SheetTitle
import dev.odest.some.ui.components.SheetTitleHorizontalPadding
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.components.sheetChoices
import kotlinx.coroutines.launch

/** Where something to send comes from, in the order of the buttons. */
internal enum class Source(@param:StringRes val label: Int, val icon: ImageVector) {
    FILE(R.string.transfer_file, Icons.Outlined.Description),
    MEDIA(R.string.transfer_media, Icons.Outlined.Image),
    PASTE(R.string.transfer_paste, Icons.Outlined.ContentPaste),
    TEXT(R.string.transfer_message, Icons.AutoMirrored.Outlined.Subject),
    FOLDER(R.string.transfer_folder, Icons.Outlined.Folder),
}

/** How many of the buttons are in the first of their two rows. */
private const val FirstRow = 3

private val ChoiceHeight = 80.dp

/** Where the two rows fill a card. */
private val CardChoiceHeight = (PanelMinHeight - EdgePadding * 2 - ItemGap) / 2

/** Above the button that adds more. */
private val StripGap = 12.dp

private val FieldMinHeight = 96.dp
private val FieldMaxHeight = 240.dp

/**
 * What picks something from each [Source], in the system's screens but for a text.
 *
 * @param onWrite Called to let a text be written.
 */
@Composable
internal fun rememberPicker(viewModel: TransferViewModel, onWrite: () -> Unit): (Source) -> Unit {
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    val files = rememberLauncherForActivityResult(OpenMultipleDocuments()) {
        Transfers.picking(false)
        viewModel.addFiles(it)
    }
    val media = rememberLauncherForActivityResult(PickMultipleVisualMedia()) {
        Transfers.picking(false)
        viewModel.addFiles(it)
    }
    val folder = rememberLauncherForActivityResult(OpenDocumentTree()) {
        Transfers.picking(false)
        viewModel.addFolder(it)
    }
    return { source ->
        // Leaving for the system's screens isn't leaving the app.
        Transfers.picking(source == Source.FILE || source == Source.MEDIA || source == Source.FOLDER)
        when (source) {
            Source.FILE -> files.launch(arrayOf("*/*"))
            Source.MEDIA -> try {
                media.launch(PickVisualMediaRequest(PickVisualMedia.ImageAndVideo))
            } catch (_: ActivityNotFoundException) {
                // The screen for these can be turned off, whatever Android there is.
                files.launch(arrayOf("image/*", "video/*"))
            }
            Source.FOLDER -> folder.launch(null)
            Source.PASTE -> scope.launch { viewModel.paste(clipboard.getClipEntry()?.clipData) }
            Source.TEXT -> onWrite()
        }
    }
}

/** A button with its [icon] over the [label], one of a few that something begins with. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ChoiceButton(icon: ImageVector, label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    FilledTonalButton(
        onClick = onClick,
        shapes = ButtonDefaults.shapes(
            shape = RoundedCornerShape(ContainerCorner),
            pressedShape = RoundedCornerShape(CoverCorner),
        ),
        contentPadding = PaddingValues(ItemGap),
        modifier = modifier,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(SupportingGap), horizontalAlignment = Alignment.CenterHorizontally) {
            Icon(icon, contentDescription = null)
            Text(label, textAlign = TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A button for each [Source], in two rows that are each at least [rowHeight] high. */
@Composable
private fun Choices(onChoose: (Source) -> Unit, modifier: Modifier = Modifier, rowHeight: Dp = ChoiceHeight) {
    Column(verticalArrangement = Arrangement.spacedBy(ItemGap), modifier = modifier.fillMaxWidth()) {
        Source.entries.chunked(FirstRow).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
                row.forEach { source ->
                    ChoiceButton(
                        icon = source.icon,
                        label = stringResource(source.label),
                        onClick = { onChoose(source) },
                        modifier = Modifier.weight(1f).heightIn(min = rowHeight),
                    )
                }
            }
        }
    }
}

/** How many [picked] there are, and how large they are together. */
@Composable
private fun summaryOf(picked: List<Picked>): String {
    val size = Formatter.formatShortFileSize(LocalContext.current, picked.sumOf { it.size })
    return pluralStringResource(R.plurals.file_count, picked.size, picked.size) + " · " + size
}

/** What is [picked], or the buttons that pick something. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun SelectionCard(picked: List<Picked>, onChoose: (Source) -> Unit, onEdit: () -> Unit, onAdd: () -> Unit) {
    Surface(
        shape = RoundedCornerShape(ContainerCorner),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        if (picked.isEmpty()) {
            Choices(onChoose, Modifier.padding(EdgePadding), CardChoiceHeight)
            return@Surface
        }
        Column(
            verticalArrangement = Arrangement.SpaceBetween,
            modifier = Modifier.heightIn(min = PanelMinHeight).padding(vertical = EdgePadding),
        ) {
            Text(summaryOf(picked), style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(horizontal = EdgePadding))
            LazyRow(
                contentPadding = PaddingValues(horizontal = EdgePadding),
                horizontalArrangement = Arrangement.spacedBy(ItemGap),
                modifier = Modifier.padding(top = StripGap, bottom = EdgePadding).fillMaxWidth(),
            ) {
                items(picked, key = { it.id }) { PickedPicture(it) }
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(ItemGap, Alignment.End),
                modifier = Modifier.padding(horizontal = EdgePadding).fillMaxWidth(),
            ) {
                TextButton(onClick = onEdit, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.transfer_edit)) }
                FilledTonalButton(onClick = onAdd, shapes = ButtonDefaults.shapes()) {
                    Icon(Icons.Outlined.Add, contentDescription = null, Modifier.size(ButtonDefaults.IconSize))
                    Spacer(Modifier.size(ButtonDefaults.IconSpacing))
                    Text(stringResource(R.string.transfer_add))
                }
            }
        }
    }
}

/** All that is [picked], to leave some of it out, or to change a text. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PickedList(
    picked: List<Picked>,
    bottomPadding: Dp,
    onEdit: (PickedText) -> Unit,
    onRemove: (Picked) -> Unit,
    onClear: () -> Unit,
) {
    val context = LocalContext.current
    val width = Modifier.widthIn(max = ListMaxWidth)
    LazyColumn(
        contentPadding = PaddingValues(start = EdgePadding, top = EdgePadding, end = EdgePadding, bottom = EdgePadding + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(SegmentGap),
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "all") {
            GroupHeader(summaryOf(picked), width) {
                TextButton(onClick = onClear, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.transfer_remove_all)) }
            }
        }
        itemsIndexed(picked, key = { _, one -> one.id }) { index, one ->
            PictureRow(
                title = one.title,
                details = Formatter.formatShortFileSize(context, one.size),
                shape = segmentedShape(index, picked.size),
                picture = { PickedPicture(one) },
                modifier = width.animateItem(),
            ) {
                if (one is PickedText) {
                    FilledTonalIconButton(onClick = { onEdit(one) }, shapes = IconButtonDefaults.shapes()) {
                        Icon(Icons.Outlined.Edit, contentDescription = stringResource(R.string.transfer_edit))
                    }
                }
                FilledTonalIconButton(onClick = { onRemove(one) }, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.remove))
                }
            }
        }
    }
}

/** Asks what else is to be sent, or what at all. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun AddSheet(onChoose: (Source) -> Unit, onDismiss: () -> Unit) {
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        SheetTitle(stringResource(R.string.transfer_add_title))
        Text(
            text = stringResource(R.string.transfer_add_message),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(horizontal = SheetTitleHorizontalPadding),
        )
        Choices(
            onChoose = { source -> scope.launch { sheetState.hide() }.invokeOnCompletion { onChoose(source) } },
            modifier = Modifier.sheetChoices().padding(top = ItemGap),
        )
    }
}

/** Lets a text be written that is to be sent, or [before] be changed. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun WriteDialog(before: PickedText?, onDone: (String) -> Unit, onDismiss: () -> Unit) {
    var text by rememberSaveable { mutableStateOf(before?.text.orEmpty()) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.transfer_write_title)) },
        text = {
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                label = { Text(stringResource(R.string.transfer_write_label)) },
                shape = RoundedCornerShape(CoverCorner),
                modifier = Modifier.fillMaxWidth().heightIn(min = FieldMinHeight, max = FieldMaxHeight).focusRequester(focus),
            )
        },
        confirmButton = {
            Button(onClick = { onDone(text) }, enabled = text.isNotBlank(), shapes = ButtonDefaults.shapes()) {
                Text(stringResource(R.string.transfer_write_done))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss, shapes = ButtonDefaults.shapes()) { Text(stringResource(R.string.cancel)) }
        },
    )
}
