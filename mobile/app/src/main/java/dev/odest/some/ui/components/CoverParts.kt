package dev.odest.some.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.PlaylistPlay
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonColors
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.unit.Density
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import dev.odest.some.player.formatTime

// What covers share wherever they show: the badges on them, the stack behind a playlist's, and the
// colours drawn over pictures. AGENTS.md ("Covers, badges, and shelf actions", "Colour") says
// where each goes.

/** Text and icons over a picture or video, which stays white whatever the theme. */
val OnImage = Color.White

/** An icon button over a picture or video: no container, as everywhere, and its icon [OnImage]. */
@Composable
fun onImageIconButtonColors(): IconButtonColors = IconButtonDefaults.iconButtonColors(contentColor = OnImage)

/** How dark a picture gets under something drawn over all of it, such as download progress. */
const val ImageScrimAlpha = 0.6f

/** How dark a badge's background is over a picture. */
private const val ImageBadgeAlpha = 0.7f

/** How dark the bottom of a gradient under text on a picture gets. */
private const val ImageTextGradientAlpha = 0.8f

/** A badge's background over a picture: the theme's scrim, which is dark in every scheme. */
val ImageBadgeColor: Color
    @Composable get() = MaterialTheme.colorScheme.scrim.copy(alpha = ImageBadgeAlpha)

/** Darkens a whole picture under what is drawn over it. */
val ImageScrim: Color
    @Composable get() = MaterialTheme.colorScheme.scrim.copy(alpha = ImageScrimAlpha)

/** A gradient from clear to dark, under text at the bottom of a picture. */
@Composable
fun rememberImageTextGradient(): Brush {
    val scrim = MaterialTheme.colorScheme.scrim
    return remember(scrim) { Brush.verticalGradient(0f to Color.Transparent, 1f to scrim.copy(alpha = ImageTextGradientAlpha)) }
}

/** A badge's distance from the cover's edges. */
private val BadgeInset = 8.dp
private val BadgeHorizontalPadding = 8.dp
private val BadgeVerticalPadding = 4.dp
private val BadgeIconSize = 16.dp
private val BadgeIconGap = 4.dp

/**
 * The badges a cover shows, each in its place: how many videos a playlist holds at the top end,
 * and a video's length, or the live badge for a stream, at the bottom end. Null leaves one out.
 */
@Composable
fun BoxScope.CoverBadges(
    videoCount: Long? = null,
    durationSeconds: Long? = null,
    isLive: Boolean = false,
) {
    if (videoCount != null) {
        CountBadge(videoCount, Modifier.align(Alignment.TopEnd).padding(BadgeInset))
    }
    if (isLive) {
        LiveBadge(Modifier.align(Alignment.BottomEnd).padding(BadgeInset))
    } else if (durationSeconds != null) {
        CoverBadge(
            text = formatTime(durationSeconds * 1_000),
            container = ImageBadgeColor,
            content = OnImage,
            modifier = Modifier.align(Alignment.BottomEnd).padding(BadgeInset),
        )
    }
}

/** A playlist's number of videos with the playlist icon, on its cover. */
@Composable
private fun CountBadge(count: Long, modifier: Modifier) {
    CoverBadge(
        text = pluralStringResource(R.plurals.search_video_count, count.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(), count),
        container = ImageBadgeColor,
        content = OnImage,
        modifier = modifier,
        icon = Icons.AutoMirrored.Filled.PlaylistPlay,
    )
}

/** The red "LIVE" badge, which takes the length's place on a live stream's cover. */
@Composable
fun LiveBadge(modifier: Modifier = Modifier) {
    CoverBadge(
        text = stringResource(R.string.live_badge),
        container = MaterialTheme.colorScheme.error,
        content = MaterialTheme.colorScheme.onError,
        modifier = modifier,
    )
}

/** Every badge's shape, padding, and text, the same on a card as on a row. */
@Composable
private fun CoverBadge(text: String, container: Color, content: Color, modifier: Modifier, icon: ImageVector? = null) {
    Surface(
        color = container,
        contentColor = content,
        shape = MaterialTheme.shapes.small,
        modifier = modifier,
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(BadgeIconGap),
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = BadgeHorizontalPadding, vertical = BadgeVerticalPadding),
        ) {
            if (icon != null) {
                Icon(icon, contentDescription = null, modifier = Modifier.size(BadgeIconSize))
            }
            Text(text = text, style = MaterialTheme.typography.labelMedium)
        }
    }
}

/** How far each cover behind a playlist's peeks out above the one in front. */
private val StackStep = 4.dp

/** How much narrower each cover behind is, on each side. */
private val StackInset = 8.dp

/** The room a [PlaylistStack] takes above its cover. */
val PlaylistStackHeight = StackStep * 2

/**
 * A video playlist's [cover] with two more peeking out above it, so it doesn't pass for one video.
 * They take room of their own above the cover, and share its [corner].
 */
@Composable
fun PlaylistStack(corner: Dp, modifier: Modifier = Modifier, cover: @Composable () -> Unit) {
    Box(modifier.padding(top = PlaylistStackHeight)) {
        StackLayer(step = 2, corner = corner, color = MaterialTheme.colorScheme.surfaceContainerHighest)
        StackLayer(step = 1, corner = corner, color = MaterialTheme.colorScheme.outlineVariant)
        cover()
    }
}

/**
 * Adds the covers behind a [PlaylistStack]'s to [path], for a shape [width] wide whose cover starts
 * [coverTop] down and is [coverHeight] tall. A carousel's mask narrows an item by cutting it to its
 * shape, which would cut the covers behind flush with the one in front; drawn into the mask, they
 * stay narrower however narrow the item gets.
 */
fun addPlaylistStack(path: Path, width: Float, coverTop: Float, coverHeight: Float, radius: Float, density: Density) {
    val step = with(density) { StackStep.toPx() }
    val inset = with(density) { StackInset.toPx() }
    for (layer in 1..2) {
        val side = (inset * layer).coerceAtMost(width / 2)
        path.addRoundRect(
            RoundRect(
                left = side,
                top = coverTop - step * layer,
                right = width - side,
                bottom = coverTop - step * layer + coverHeight,
                cornerRadius = CornerRadius(radius),
            ),
        )
    }
}

/**
 * A cover behind the playlist's, [step] steps up and that much narrower on each side, so its top
 * edge peeks out above the one in front.
 */
@Composable
private fun BoxScope.StackLayer(step: Int, corner: Dp, color: Color) {
    Box(
        Modifier
            .matchParentSize()
            .offset(y = -StackStep * step)
            .padding(horizontal = StackInset * step)
            .clip(RoundedCornerShape(corner))
            .background(color),
    )
}

/** A live stream's mark before its viewers in the line below its title. */
private val LiveDotSize = 8.dp

/** The red dot before a live stream's viewers, on cards and rows alike. */
@Composable
fun LiveDot(modifier: Modifier = Modifier) {
    Box(
        modifier
            .size(LiveDotSize)
            .background(MaterialTheme.colorScheme.error, CircleShape),
    )
}
