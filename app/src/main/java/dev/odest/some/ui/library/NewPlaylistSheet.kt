package dev.odest.some.ui.library

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import dev.odest.some.ui.components.rememberPanelSheetState
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.time.Duration.Companion.milliseconds

// As the settings' sheet with a field: the title 24 dp from the sides, the content 16 dp.
private val TitleHorizontalPadding = 24.dp
private val TitleVerticalPadding = 8.dp
private val ContentPadding = 16.dp
private val FieldToButtonGap = 16.dp
private val BottomPadding = 24.dp

/** Material 3's medium button height, as tall as the field above it. */
private val ButtonHeight = 56.dp

/** The longest the sheet waits for the keyboard to go down before it slides away anyway. */
private val KeyboardDownTimeout = 500.milliseconds

/** Asks for a new playlist's name; [onCreate] gets it. */
@Composable
internal fun NewPlaylistSheet(onCreate: (String) -> Unit, onDismiss: () -> Unit) {
    PlaylistNameSheet(
        title = stringResource(R.string.library_new_playlist),
        confirmLabel = stringResource(R.string.library_new_playlist_create),
        initialName = "",
        onConfirm = onCreate,
        onDismiss = onDismiss,
    )
}

/** Asks for a playlist's new name, starting from [name]; [onRename] gets it. */
@Composable
internal fun RenamePlaylistSheet(name: String, onRename: (String) -> Unit, onDismiss: () -> Unit) {
    PlaylistNameSheet(
        title = stringResource(R.string.playlist_rename_title),
        confirmLabel = stringResource(R.string.playlist_rename_save),
        initialName = name,
        onConfirm = onRename,
        onDismiss = onDismiss,
    )
}

/**
 * Asks for a playlist's name in a sheet of its own. Once confirmed, the name goes to [onConfirm]
 * and the sheet closes once the keyboard is down, so the two don't move at once.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlaylistNameSheet(
    title: String,
    confirmLabel: String,
    initialName: String,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        // Read in the sheet, whose window the keyboard is on.
        val imeVisible by rememberUpdatedState(WindowInsets.isImeVisible)
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = TitleHorizontalPadding, vertical = TitleVerticalPadding),
        )
        PlaylistNameForm(
            confirmLabel = confirmLabel,
            initialName = initialName,
            onConfirm = { name ->
                onConfirm(name)
                scope.launch {
                    withTimeoutOrNull(KeyboardDownTimeout) { snapshotFlow { imeVisible }.first { !it } }
                    sheetState.hide()
                    onDismiss()
                }
            },
            modifier = Modifier.padding(start = ContentPadding, end = ContentPadding, top = TitleVerticalPadding, bottom = BottomPadding),
        )
    }
}

/**
 * A playlist's name, with the keyboard up from the start, and [confirmLabel]'s button below it,
 * which is on once the name isn't blank. Confirming puts the keyboard down and hands the trimmed
 * name to [onConfirm].
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PlaylistNameForm(
    confirmLabel: String,
    initialName: String,
    onConfirm: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val name = rememberTextFieldState(initialName)
    val canConfirm by remember { derivedStateOf { name.text.isNotBlank() } }
    val focusRequester = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val confirm = {
        if (canConfirm) {
            keyboard?.hide()
            focusManager.clearFocus(force = true)
            onConfirm(name.text.toString().trim())
        }
    }
    LaunchedEffect(Unit) { focusRequester.requestFocus() }
    Column(modifier) {
        OutlinedTextField(
            state = name,
            label = { Text(stringResource(R.string.library_new_playlist_name)) },
            lineLimits = TextFieldLineLimits.SingleLine,
            keyboardOptions = KeyboardOptions(
                capitalization = KeyboardCapitalization.Sentences,
                imeAction = ImeAction.Done,
            ),
            onKeyboardAction = { confirm() },
            modifier = Modifier
                .fillMaxWidth()
                .focusRequester(focusRequester),
        )
        Spacer(Modifier.height(FieldToButtonGap))
        Button(
            onClick = { confirm() },
            enabled = canConfirm,
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier
                .fillMaxWidth()
                .height(ButtonHeight),
        ) {
            Text(confirmLabel)
        }
    }
}
