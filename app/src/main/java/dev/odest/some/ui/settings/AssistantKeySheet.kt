package dev.odest.some.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.LocalContentColor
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
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import dev.odest.some.ui.components.rememberPanelSheetState
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.time.Duration.Companion.milliseconds

// As the settings' other sheets: the title 24 dp from the sides, the content 16 dp.
private val TitleHorizontalPadding = 24.dp
private val TitleVerticalPadding = 8.dp
private val ContentPadding = 16.dp
private val FieldToButtonGap = 16.dp
private val BottomPadding = 24.dp

/** Material 3's medium button height, as tall as the field above it. */
private val ButtonHeight = 56.dp

/** The loading indicator inside the button, the size of its label's line. */
private val ButtonIndicatorSize = 24.dp

/** The longest the sheet waits for the keyboard to go down before it slides away anyway. */
private val KeyboardDownTimeout = 500.milliseconds

/**
 * Asks for the Gemini API key before the assistant is turned on. [onTurnOn] checks the key;
 * [keyCheck] tells how that went. The sheet shows why a key didn't work, and closes by itself once
 * one did and was kept.
 *
 * @param onKeyEdited Called as the key is changed, so an error about the last key goes away.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun AssistantKeySheet(
    keyCheck: KeyCheckState,
    onTurnOn: (String) -> Unit,
    onKeyEdited: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboard.current
    val key = rememberTextFieldState()
    // Stays busy once the key is kept, until the sheet is gone, so the button doesn't go back to
    // "Turn on" for the moment the sheet takes to slide away.
    val checking = keyCheck == KeyCheckState.CHECKING || keyCheck == KeyCheckState.SAVED
    val canTurnOn by remember { derivedStateOf { key.text.isNotBlank() } }

    val currentOnKeyEdited by rememberUpdatedState(onKeyEdited)
    LaunchedEffect(key) {
        snapshotFlow { key.text.toString() }.drop(1).collect { currentOnKeyEdited() }
    }
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    // The field lets go of the keyboard for good, so it doesn't come back for a moment as the
    // sheet's window goes.
    val dropKeyboard = {
        keyboard?.hide()
        focusManager.clearFocus(force = true)
    }
    val turnOn = {
        if (canTurnOn && !checking) {
            // The keyboard goes down now, while the key is checked, rather than as the sheet slides
            // away.
            dropKeyboard()
            onTurnOn(key.text.toString().trim())
        }
    }
    val error = when (keyCheck) {
        KeyCheckState.INVALID -> R.string.settings_assistant_key_invalid
        KeyCheckState.OFFLINE -> R.string.settings_assistant_key_offline
        KeyCheckState.FAILED -> R.string.settings_assistant_key_failed
        else -> null
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        // Read in the sheet, whose window the keyboard is on.
        val imeVisible by rememberUpdatedState(WindowInsets.isImeVisible)
        // Slides away once the key is kept, the switch behind it on by then, and only once the
        // keyboard is all the way down, so the two don't move at once.
        LaunchedEffect(keyCheck) {
            if (keyCheck == KeyCheckState.SAVED) {
                dropKeyboard()
                withTimeoutOrNull(KeyboardDownTimeout) { snapshotFlow { imeVisible }.first { !it } }
                sheetState.hide()
                onDismiss()
            }
        }
        Text(
            text = stringResource(R.string.settings_assistant_key_title),
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = TitleHorizontalPadding, vertical = TitleVerticalPadding),
        )
        Column(
            Modifier.padding(start = ContentPadding, end = ContentPadding, top = TitleVerticalPadding, bottom = BottomPadding),
        ) {
            OutlinedTextField(
                state = key,
                label = { Text(stringResource(R.string.settings_assistant_key_label)) },
                isError = error != null,
                supportingText = error?.let { { Text(stringResource(it)) } },
                // Left as it is while it is checked, so what is checked is what shows.
                readOnly = checking,
                lineLimits = TextFieldLineLimits.SingleLine,
                keyboardOptions = KeyboardOptions(
                    autoCorrectEnabled = false,
                    keyboardType = KeyboardType.Password,
                    imeAction = ImeAction.Done,
                ),
                onKeyboardAction = { turnOn() },
                trailingIcon = {
                    IconButton(
                        onClick = {
                            scope.launch {
                                val text = clipboard.getClipEntry()?.clipData?.takeIf { it.itemCount > 0 }
                                    ?.getItemAt(0)?.text?.toString()?.trim()
                                if (!text.isNullOrEmpty()) key.setTextAndPlaceCursorAtEnd(text)
                            }
                        },
                        enabled = !checking,
                        shapes = IconButtonDefaults.shapes(),
                    ) {
                        Icon(Icons.Outlined.ContentPaste, contentDescription = stringResource(R.string.settings_assistant_key_paste))
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(FieldToButtonGap))
            Button(
                onClick = { turnOn() },
                enabled = canTurnOn && !checking,
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(ButtonHeight),
            ) {
                if (checking) {
                    LoadingIndicator(
                        color = LocalContentColor.current,
                        modifier = Modifier.size(ButtonIndicatorSize),
                    )
                    Spacer(Modifier.size(ButtonDefaults.IconSpacing))
                    Text(stringResource(R.string.settings_assistant_key_checking))
                } else {
                    Text(stringResource(R.string.settings_assistant_turn_on))
                }
            }
        }
    }
}
