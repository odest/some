package dev.odest.some.ui.tools

import android.app.Activity
import android.content.ActivityNotFoundException
import android.util.Log
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.activity.result.contract.ActivityResultContracts.StartIntentSenderForResult
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.maxLength
import androidx.compose.foundation.text.input.then
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.AddPhotoAlternate
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.EditNote
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtMost
import androidx.compose.ui.unit.dp
import androidx.core.text.isDigitsOnly
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.media.MediaTool
import dev.odest.some.media.pictureType
import dev.odest.some.ui.components.CardCoverCorner
import dev.odest.some.ui.components.ConfirmDialog
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.isGranted
import dev.odest.some.ui.music.Cover

/** From this width on, the fields are beside the cover rather than under it. */
private val TwoPanesMinWidth = 520.dp
private val CoverSize = 112.dp

/** The cover over its buttons, beside the fields, takes the room it finds between these. The buttons are as wide. */
private val LargeCoverMin = 168.dp
private val LargeCoverMax = 280.dp

/** On a page too low for that, the cover is beside its buttons in a card this wide, given this much room. */
private val LowCoverSize = 72.dp
private val LowCoverCardWidth = 288.dp
private val LowTwoPanesMinWidth = 600.dp

/** What the buttons under it need of that room, with the gaps around them. */
private val CoverButtonsHeight = 192.dp

/** The digits a year or the number of a song can have. */
private const val NUMBER_DIGITS = 4

/**
 * The tool that corrects what a song says about itself, in the file itself, and its cover. First the
 * song is chosen, then its fields show. It opens over the Tools tab.
 *
 * @param onRewrite Runs what writes the song's file, so whatever plays the song copes with that.
 */
@Composable
internal fun SongDetailsScreen(
    bottomPadding: Dp,
    onBack: () -> Unit,
    onRewrite: SongRewrite,
    viewModel: SongDetailsViewModel = viewModel(),
) {
    val context = LocalContext.current
    val activity = LocalActivity.current
    val sheet by viewModel.sheet.collectAsStateWithLifecycle()
    val opening by viewModel.opening.collectAsStateWithLifecycle()
    var discarding by rememberSaveable { mutableStateOf(false) }
    DisposableEffect(viewModel) { onDispose { if (activity?.isChangingConfigurations != true) viewModel.hide() } }
    val question = rememberLauncherForActivityResult(StartIntentSenderForResult()) { viewModel.answer(it.resultCode == Activity.RESULT_OK) }
    LaunchedEffect(viewModel) {
        viewModel.news.collect { news ->
            val text = when (news) {
                is SongNews.Question -> return@collect question.launch(IntentSenderRequest.Builder(news.question).build())
                is SongNews.Trouble -> news.trouble.text
                SongNews.NoCover -> R.string.media_cover_failed
                SongNews.CoverSaved -> R.string.media_cover_saved
                is SongNews.CoverNotSaved -> news.failure.text
                SongNews.Saved -> R.string.media_details_saved
            }
            Toast.makeText(context, text, Toast.LENGTH_SHORT).show()
        }
    }
    val back = {
        when {
            sheet == null -> onBack()
            // Over in a moment
            sheet?.saving == true -> Unit
            viewModel.isChanged() -> discarding = true
            else -> viewModel.close()
        }
    }
    BackHandler(onBack = back)
    val places = rememberSaveableStateHolder()

    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        ToolHeader(stringResource(R.string.media_details), back)
        val shown = sheet
        if (shown == null) {
            places.SaveableStateProvider(MediaTool.DETAILS) {
                MediaChooser(MediaTool.DETAILS, opening, bottomPadding, viewModel::open)
            }
        } else {
            Editor(shown, viewModel, bottomPadding, onSave = { viewModel.save(onRewrite) })
        }
    }
    if (discarding) {
        ConfirmDialog(
            icon = Icons.Outlined.EditNote,
            title = stringResource(R.string.media_discard_title),
            message = stringResource(R.string.media_discard_message, sheet?.song?.name.orEmpty()),
            confirmLabel = stringResource(R.string.media_discard),
            onConfirm = viewModel::close,
            onDismiss = { discarding = false },
        )
    }
}

@Composable
private fun Editor(sheet: SongSheet, viewModel: SongDetailsViewModel, bottomPadding: Dp, onSave: () -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val page = Modifier.padding(start = EdgePadding, top = ItemGap, end = EdgePadding)
        val end = EdgePadding + bottomPadding
        val room = maxHeight - ItemGap - end - CoverButtonsHeight - EdgePadding * 2
        val low = room < LargeCoverMin
        if (maxWidth < (if (low) LowTwoPanesMinWidth else TwoPanesMinWidth)) {
            Column(page) {
                ScrollingPane(Modifier.weight(1f), RectangleShape) {
                    CoverRow(sheet, viewModel, CoverSize)
                    Fields(viewModel, enabled = !sheet.saving)
                }
                Foot(sheet, viewModel, onSave, Modifier.padding(top = ItemGap, bottom = end))
            }
        } else {
            val size = room.coerceAtMost(LargeCoverMax)
            Row(page.padding(bottom = end), horizontalArrangement = Arrangement.spacedBy(EdgePadding)) {
                ScrollingPane(Modifier.width(if (low) LowCoverCardWidth else size + EdgePadding * 2)) {
                    if (low) {
                        CoverRow(sheet, viewModel, LowCoverSize)
                    } else {
                        CoverCard { Column(it, verticalArrangement = Arrangement.spacedBy(EdgePadding)) {
                            SongPicture(sheet, size)
                            CoverButtons(sheet, viewModel, Modifier.fillMaxWidth())
                        } }
                    }
                }
                Column(Modifier.weight(1f).fillMaxHeight()) {
                    ScrollingPane(Modifier.weight(1f), RectangleShape) { Fields(viewModel, enabled = !sheet.saving) }
                    Foot(sheet, viewModel, onSave, Modifier.padding(top = ItemGap))
                }
            }
        }
    }
}

/** The cover, [size] wide, with its buttons beside it. */
@Composable
private fun CoverRow(sheet: SongSheet, viewModel: SongDetailsViewModel, size: Dp) {
    CoverCard {
        Row(it, horizontalArrangement = Arrangement.spacedBy(EdgePadding), verticalAlignment = Alignment.CenterVertically) {
            SongPicture(sheet, size)
            CoverButtons(sheet, viewModel, Modifier.weight(1f))
        }
    }
}

@Composable
private fun CoverCard(content: @Composable (Modifier) -> Unit) {
    Surface(shape = RoundedCornerShape(ContainerCorner), color = MaterialTheme.colorScheme.surfaceContainer) {
        content(Modifier.fillMaxWidth().padding(EdgePadding))
    }
}

/** The cover as it will be. It shows whole, rather than in a shape, for it is what is chosen here. */
@Composable
private fun SongPicture(sheet: SongSheet, size: Dp) =
    Cover(sheet.cover, Modifier.size(size).clip(RoundedCornerShape(CardCoverCorner)))

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun CoverButtons(sheet: SongSheet, viewModel: SongDetailsViewModel, modifier: Modifier) {
    val files = rememberLauncherForActivityResult(OpenDocument()) { uri -> uri?.let(viewModel::pickCover) }
    val type = remember(sheet.cover) { sheet.cover?.pictureType() ?: "image/jpeg" }
    val saved = rememberLauncherForActivityResult(CreateDocument(type)) { uri -> uri?.let(viewModel::saveCover) }
    val pictures = rememberLauncherForActivityResult(PickVisualMedia()) { uri -> uri?.let(viewModel::pickCover) }
    val pick = {
        try {
            pictures.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
        } catch (e: ActivityNotFoundException) {
            // A system that should have a picker for pictures, going by its version, can lack it.
            Log.i("SongDetails", "There is no picker for pictures", e)
            files.launch(arrayOf("image/*"))
        }
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(ItemGap)) {
        FilledTonalButton(
            onClick = pick,
            enabled = !sheet.saving,
            shapes = ButtonDefaults.shapes(),
            contentPadding = ButtonDefaults.SmallContentPadding,
            modifier = Modifier.fillMaxWidth().heightIn(min = HeaderHeight),
        ) {
            ButtonLabel(Icons.Outlined.AddPhotoAlternate, stringResource(R.string.media_cover_choose))
        }
        if (sheet.cover == null) return@Column
        TextButton(
            // The system adds the ending that goes with the type.
            onClick = { saved.launch(sheet.song.name.substringBeforeLast('.')) },
            enabled = !sheet.saving,
            shapes = ButtonDefaults.shapes(),
            contentPadding = ButtonDefaults.SmallContentPadding,
            modifier = Modifier.fillMaxWidth().heightIn(min = HeaderHeight),
        ) {
            ButtonLabel(Icons.Outlined.Download, stringResource(R.string.media_cover_save))
        }
        TextButton(
            onClick = viewModel::removeCover,
            enabled = !sheet.saving,
            shapes = ButtonDefaults.shapes(),
            contentPadding = ButtonDefaults.SmallContentPadding,
            modifier = Modifier.fillMaxWidth().heightIn(min = HeaderHeight),
        ) {
            ButtonLabel(Icons.Outlined.Delete, stringResource(R.string.media_cover_remove))
        }
    }
}

@Composable
private fun ButtonLabel(icon: ImageVector, text: String) {
    Icon(icon, contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
    Spacer(Modifier.width(ButtonDefaults.IconSpacing))
    Text(text)
}

@Composable
private fun Fields(viewModel: SongDetailsViewModel, enabled: Boolean) {
    Column(verticalArrangement = Arrangement.spacedBy(ItemGap)) {
        Field(viewModel.title, stringResource(R.string.media_details_title), enabled)
        Field(viewModel.artist, stringResource(R.string.artist), enabled)
        Field(viewModel.album, stringResource(R.string.media_details_album), enabled)
        Field(viewModel.albumArtist, stringResource(R.string.media_details_album_artist), enabled)
        Row(horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
            Field(viewModel.year, stringResource(R.string.media_details_year), enabled, Modifier.weight(1f), isNumber = true)
            Field(viewModel.track, stringResource(R.string.media_details_track), enabled, Modifier.weight(1f), isNumber = true, isLast = true)
        }
    }
}

@Composable
private fun Field(
    state: TextFieldState,
    label: String,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    isNumber: Boolean = false,
    isLast: Boolean = false,
) {
    val interactions = remember { MutableInteractionSource() }
    val focused by interactions.collectIsFocusedAsState()
    val focus = LocalFocusManager.current
    OutlinedTextField(
        state = state,
        enabled = enabled,
        label = { Text(label) },
        lineLimits = TextFieldLineLimits.SingleLine,
        inputTransformation = if (isNumber) Digits else null,
        keyboardOptions = KeyboardOptions(
            capitalization = if (isNumber) KeyboardCapitalization.None else KeyboardCapitalization.Words,
            // Names are often no words.
            autoCorrectEnabled = false,
            keyboardType = if (isNumber) KeyboardType.Number else KeyboardType.Text,
            imeAction = if (isLast) ImeAction.Done else ImeAction.Next,
        ),
        // Done puts the keyboard away, over what saves it.
        onKeyboardAction = { goOn -> if (isLast) focus.clearFocus() else goOn() },
        interactionSource = interactions,
        modifier = modifier.fillMaxWidth().keptAboveKeyboard(focused),
    )
}

private val Digits = InputTransformation.maxLength(NUMBER_DIGITS).then { if (!asCharSequence().isDigitsOnly()) revertAllChanges() }

/** What saves the song, and why it couldn't be. */
@Composable
private fun Foot(sheet: SongSheet, viewModel: SongDetailsViewModel, onSave: () -> Unit, modifier: Modifier) {
    val context = LocalContext.current
    val focus = LocalFocusManager.current
    val isChanged by remember(sheet) { derivedStateOf(viewModel::isChanged) }
    // Before Android 10, writing the files of other apps needs it.
    val permission = rememberLauncherForActivityResult(RequestPermission()) { if (it) onSave() }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ItemGap)) {
        sheet.failure?.let { TroubleLine(stringResource(it.text)) }
        SaveButton(
            text = stringResource(if (sheet.saving) R.string.media_saving else R.string.media_details_save),
            icon = Icons.Filled.Check,
            enabled = isChanged && !sheet.saving,
            onClick = {
                focus.clearFocus()
                val needed = Downloads.storagePermission
                if (needed != null && !context.isGranted(needed)) permission.launch(needed) else onSave()
            },
        )
    }
}
