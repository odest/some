package dev.odest.some.ui.tools

import android.content.ClipData
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import dev.odest.some.R
import dev.odest.some.core.NearbyDevice
import dev.odest.some.core.NearbyText
import dev.odest.some.transfer.Transfers
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.SheetButtonHeight
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.avatarShape
import kotlinx.coroutines.launch

private val DevicePictureSize = 128.dp
private val DeviceIconSize = 48.dp

// In a low window, where what is said has to fit as well.
private val LowDevicePictureSize = 64.dp
private val LowDeviceIconSize = 28.dp

/**
 * Something another device asks or says, over whatever is open. It takes the whole screen, with who
 * it is and [content] in the middle, and [buttons] at the foot.
 */
@Composable
internal fun DeviceScreen(
    device: NearbyDevice,
    onDismiss: () -> Unit,
    buttons: @Composable RowScope.() -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    val isLow = isLowWindow()
    val gap = if (isLow) EdgePadding else GroupGap
    Dialog(onDismiss, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        val view = LocalView.current
        SideEffect {
            val window = (view.parent as? DialogWindowProvider)?.window ?: return@SideEffect
            // Its window has a colour of its own under the system's bars.
            val controller = WindowCompat.getInsetsController(window, view)
            controller.isAppearanceLightStatusBars = colors.surface.luminance() > 0.5f
            controller.isAppearanceLightNavigationBars = colors.surface.luminance() > 0.5f
        }
        Surface(color = colors.surface, modifier = Modifier.fillMaxSize()) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.safeDrawingPadding().padding(horizontal = EdgePadding, vertical = gap),
            ) {
                Column(
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                    modifier = Modifier.weight(1f).widthIn(max = ListMaxWidth).fillMaxWidth().verticalScroll(rememberScrollState()),
                ) {
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier
                            .size(if (isLow) LowDevicePictureSize else DevicePictureSize)
                            .clip(avatarShape(device.id))
                            .background(colors.primaryContainer),
                    ) {
                        Icon(
                            imageVector = device.kind.icon,
                            contentDescription = null,
                            modifier = Modifier.size(if (isLow) LowDeviceIconSize else DeviceIconSize),
                            tint = colors.onPrimaryContainer,
                        )
                    }
                    Text(
                        text = device.name,
                        style = MaterialTheme.typography.headlineMedium,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.padding(top = gap).semantics { heading() },
                    )
                    device.model?.takeIf { it.isNotBlank() }?.let {
                        Text(
                            text = it,
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.padding(top = SupportingGap),
                        )
                    }
                    content()
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(ItemGap),
                    modifier = Modifier.padding(top = gap).widthIn(max = ListMaxWidth).fillMaxWidth(),
                    content = buttons,
                )
            }
        }
    }
}

/** What [DeviceScreen] says about the device, under its name. */
@Composable
internal fun DeviceSays(text: String) = Text(
    text = text,
    style = MaterialTheme.typography.bodyLarge,
    textAlign = TextAlign.Center,
    modifier = Modifier.padding(top = if (isLowWindow()) EdgePadding else GroupGap),
)

/** Whether this is an address to be opened and nothing else. */
private val String.isLink: Boolean
    get() = (startsWith("https://") || startsWith("http://")) && none(Char::isWhitespace)

/** A text that another device has sent. */
@Composable
internal fun MessageScreen(message: NearbyText) {
    val clipboard = LocalClipboard.current
    val links = LocalUriHandler.current
    val scope = rememberCoroutineScope()
    val said = message.text.trim()
    val close = { Transfers.closeText(message.id) }
    val copy = {
        scope.launch {
            clipboard.setClipEntry(ClipEntry(ClipData.newPlainText(null, message.text)))
            close()
        }
        Unit
    }
    DeviceScreen(
        device = message.from,
        onDismiss = close,
        buttons = {
            val button = Modifier.weight(1f).height(SheetButtonHeight)
            TextButton(close, button) { Text(stringResource(R.string.close)) }
            if (said.isLink) {
                FilledTonalButton(copy, button) { Text(stringResource(R.string.transfer_copy)) }
                Button(
                    onClick = {
                        // Nothing may be there to open it.
                        runCatching { links.openUri(said) }
                        close()
                    },
                    modifier = button,
                ) { Text(stringResource(R.string.transfer_open)) }
            } else {
                Button(copy, button) { Text(stringResource(R.string.transfer_copy)) }
            }
        },
    ) {
        DeviceSays(stringResource(if (said.isLink) R.string.transfer_link else R.string.transfer_text))
        Surface(
            shape = RoundedCornerShape(CoverCorner),
            color = MaterialTheme.colorScheme.surfaceContainerHighest,
            modifier = Modifier.padding(top = EdgePadding).fillMaxWidth(),
        ) {
            SelectionContainer {
                Text(said, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(EdgePadding))
            }
        }
    }
}
