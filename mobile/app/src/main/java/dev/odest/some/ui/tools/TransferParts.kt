package dev.odest.some.ui.tools

import android.content.ContentResolver
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Subject
import androidx.compose.material.icons.outlined.Computer
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Smartphone
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.graphics.shapes.RoundedPolygon
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.core.DeviceKind
import dev.odest.some.core.NearbyDevice
import dev.odest.some.library.MediaThumbnail
import dev.odest.some.transfer.Picked
import dev.odest.some.transfer.PickedFile
import dev.odest.some.transfer.PickedText
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.mimeType
import dev.odest.some.transfer.newsText
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.CoverRowHorizontalPadding
import dev.odest.some.ui.components.CoverRowVerticalPadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.IconRowHorizontalPadding
import dev.odest.some.ui.components.IconRowVerticalPadding
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.RowCoverSize
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.avatarShape
import kotlinx.coroutines.flow.collectLatest

/** A panel that says how it is where there is nothing else to show, as high whatever it says. */
private val PanelMinHeight = 240.dp
private val PanelShapeSize = 96.dp
private val PanelIconSize = 40.dp

/** What is on top of other things leaves them room, on a small phone too. */
private val SmallPanelShapeSize = 72.dp
private val SmallPanelIconSize = 32.dp

internal val DeviceKind.icon: ImageVector
    get() = when (this) {
        DeviceKind.PHONE -> Icons.Outlined.Smartphone
        DeviceKind.COMPUTER -> Icons.Outlined.Computer
        DeviceKind.OTHER -> Icons.Outlined.Devices
    }

private fun fileIcon(name: String): ImageVector {
    val type = mimeType(name)
    return when {
        type.startsWith("audio/") -> Icons.Outlined.MusicNote
        type.startsWith("video/") -> Icons.Outlined.Movie
        type.startsWith("image/") -> Icons.Outlined.Image
        else -> Icons.Outlined.Description
    }
}

/**
 * A [sign] over a [title], a [message], and an [action], in a card where rows would be. Without a
 * title it is only as high as it has to be.
 */
@Composable
internal fun TransferPanel(
    title: String?,
    message: String?,
    modifier: Modifier = Modifier,
    action: (@Composable () -> Unit)? = null,
    sign: @Composable () -> Unit,
) {
    Surface(
        shape = RoundedCornerShape(ContainerCorner),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier.heightIn(min = if (title != null) PanelMinHeight else 0.dp).padding(GroupGap),
        ) {
            sign()
            title?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(top = RowLeadingGap),
                )
            }
            message?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(top = SupportingGap),
                )
            }
            action?.let { Box(Modifier.padding(top = RowLeadingGap)) { it() } }
        }
    }
}

/** The [icon] on a Material shape that a [TransferPanel] has. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PanelSign(icon: ImageVector, shape: RoundedPolygon, small: Boolean = false) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(if (small) SmallPanelShapeSize else PanelShapeSize)
            .clip(shape.toShape())
            .background(MaterialTheme.colorScheme.primaryContainer),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onPrimaryContainer,
            modifier = Modifier.size(if (small) SmallPanelIconSize else PanelIconSize),
        )
    }
}

/** A group's title, with what can be done with all of it at the end. */
@Composable
internal fun GroupHeader(title: String, modifier: Modifier = Modifier, buttons: (@Composable () -> Unit)? = null) {
    Row(verticalAlignment = Alignment.CenterVertically, modifier = modifier.fillMaxWidth().heightIn(min = HeaderHeight)) {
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

/** What there is in the place of a picture, with [content] over it. */
@Composable
private fun Picture(shape: Shape, icon: ImageVector, content: @Composable BoxScope.() -> Unit = {}) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier.size(RowCoverSize).clip(shape).background(MaterialTheme.colorScheme.secondaryContainer),
    ) {
        Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSecondaryContainer)
        content()
    }
}

@Composable
internal fun DevicePicture(device: NearbyDevice) = Picture(avatarShape(device.id), device.kind.icon)

/** The picture of the file [name], which is at [uri] if it is here, or what kind of file it is. */
@Composable
internal fun FilePicture(name: String, uri: Uri?) = Picture(RoundedCornerShape(CoverCorner), fileIcon(name)) {
    val picture = remember(name, uri) { uri?.let { pictureOf(name, it) } }
    if (picture != null) {
        AsyncImage(picture, contentDescription = null, contentScale = ContentScale.Crop, modifier = Modifier.matchParentSize())
    }
}

@Composable
internal fun PickedPicture(picked: Picked) = when (picked) {
    is PickedFile -> FilePicture(picked.name, picked.uri)
    is PickedText -> Picture(RoundedCornerShape(CoverCorner), Icons.AutoMirrored.Outlined.Subject)
}

/** What the picture of a file is loaded from, if it can have one. */
private fun pictureOf(name: String, uri: Uri): Any? {
    val type = mimeType(name)
    // Before Android 10 only those in the library have one.
    val hasThumbnails = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && uri.scheme == ContentResolver.SCHEME_CONTENT
    return when {
        type.startsWith("image/") -> uri
        !hasThumbnails -> null
        type.startsWith("video/") -> MediaThumbnail(uri, MediaThumbnail.Kind.VIDEO, id = 0)
        type.startsWith("audio/") -> MediaThumbnail(uri, MediaThumbnail.Kind.SONG, id = 0)
        else -> null
    }
}

/**
 * Something with a picture, such as a device or a file, and [details] or what else there is [below]
 * its title.
 *
 * @param titleLines How many the title can take. In a single one its end stays, such as a file's.
 * @param onClick Null for a row that only its parts take a tap in.
 */
@Composable
internal fun PictureRow(
    title: String,
    details: String?,
    shape: Shape,
    picture: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    detailsColor: Color = MaterialTheme.colorScheme.onSurfaceVariant,
    titleLines: Int = 1,
    onClick: (() -> Unit)? = null,
    below: (@Composable () -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val color = MaterialTheme.colorScheme.surfaceContainer
    val content = @Composable {
        Row(
            horizontalArrangement = Arrangement.spacedBy(ItemGap),
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding),
        ) {
            picture()
            Column(Modifier.weight(1f).padding(start = RowLeadingGap - ItemGap)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = titleLines,
                    overflow = if (titleLines == 1) TextOverflow.MiddleEllipsis else TextOverflow.Ellipsis,
                )
                details?.let {
                    Text(
                        text = it,
                        style = MaterialTheme.typography.bodyMedium,
                        color = detailsColor,
                        modifier = Modifier.padding(top = SupportingGap),
                    )
                }
                below?.invoke()
            }
            trailing?.invoke(this)
        }
    }
    val row = modifier.fillMaxWidth()
    if (onClick != null) {
        Surface(onClick = onClick, shape = shape, color = color, modifier = row, content = content)
    } else {
        Surface(shape = shape, color = color, modifier = row, content = content)
    }
}

/** A file with its [size], in words, and what can be done with it at the end. */
@Composable
internal fun FileRow(
    name: String,
    size: String,
    shape: Shape,
    modifier: Modifier = Modifier,
    color: Color = MaterialTheme.colorScheme.surfaceContainer,
    trailing: (@Composable () -> Unit)? = null,
) {
    Surface(shape = shape, color = color, modifier = modifier.fillMaxWidth()) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = IconRowHorizontalPadding, vertical = IconRowVerticalPadding),
        ) {
            Icon(fileIcon(name), contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.width(RowLeadingGap))
            Column(Modifier.weight(1f)) {
                Text(name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
                Text(
                    text = size,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = SupportingGap),
                )
            }
            trailing?.let {
                Spacer(Modifier.width(ItemGap))
                it()
            }
        }
    }
}

/**
 * A device with what there is to say about it, and [below] that how far something is or where it went.
 *
 * @param onClick Null for a row that only its parts take a tap in.
 */
@Composable
internal fun DeviceRow(
    device: NearbyDevice,
    details: String?,
    failed: Boolean,
    shape: Shape,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    below: (@Composable () -> Unit)? = null,
    trailing: @Composable () -> Unit,
) {
    val colors = MaterialTheme.colorScheme
    val content = @Composable {
        Column(Modifier.padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier.size(RowCoverSize).clip(avatarShape(device.id)).background(colors.secondaryContainer),
                ) {
                    Icon(device.kind.icon, contentDescription = null, tint = colors.onSecondaryContainer)
                }
                Spacer(Modifier.width(RowLeadingGap))
                Column(Modifier.weight(1f)) {
                    Text(device.name, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    details?.let {
                        Text(
                            text = it,
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (failed) colors.error else colors.onSurfaceVariant,
                            modifier = Modifier.padding(top = SupportingGap),
                        )
                    }
                }
                Spacer(Modifier.width(ItemGap))
                trailing()
            }
            below?.invoke()
        }
    }
    val row = modifier.fillMaxWidth()
    if (onClick != null) {
        Surface(onClick = onClick, shape = shape, color = colors.surfaceContainer, modifier = row, content = content)
    } else {
        Surface(shape = shape, color = colors.surfaceContainer, modifier = row, content = content)
    }
}

/** What a row's end shows that isn't a button, as far from the edge as one's icon. */
@Composable
internal fun RowSign(icon: ImageVector, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) =
    Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.padding(horizontal = ItemGap))

/**
 * Says what the user would miss off the page: that something arrives, and how a transfer ended.
 *
 * @param pageOpen Whether the page of the transfers is, which shows it all itself.
 * @param onShow Opens that page.
 */
@Composable
internal fun TransferNews(pageOpen: Boolean, onShow: () -> Unit, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val host = remember { SnackbarHostState() }
    val isPageOpen by rememberUpdatedState(pageOpen)
    val show by rememberUpdatedState(onShow)
    val action by rememberUpdatedState(stringResource(R.string.transfer_show))
    LaunchedEffect(host) {
        // The last one takes the place of what is still said.
        Transfers.news.collectLatest { transfer ->
            if (isPageOpen) return@collectLatest
            val result = host.showSnackbar(newsText(context, transfer), action, duration = SnackbarDuration.Long)
            if (result == SnackbarResult.ActionPerformed) {
                Transfers.receives.value = !transfer.sending
                show()
            }
        }
    }
    SnackbarHost(host, modifier)
}
