package dev.odest.some.ui.components

import android.icu.text.CompactDecimalFormat
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import dev.odest.some.ui.home.IconCover
import dev.odest.some.ui.home.LocalOpenChannel
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.player.formatTime
import dev.odest.some.youtube.YouTubeVideo

/** Between two cards in a list, and between the columns of a grid of them. */
val VideoCardGap = 12.dp

/**
 * The narrowest a card gets in an adaptive grid. A grid fits as many columns of at least this
 * width as it can: one on a phone, two on an unfolded foldable or a tablet held upright.
 */
val VideoCardMinWidth = 320.dp

/**
 * The lines a card's title takes at least in [state]'s grid. While cards sit side by side, two, even
 * for a shorter title, so they are the same height and their details line up. In one column there
 * is nothing beside a card to line up with, so a short title takes one line. It changes only when
 * the number of columns does, not as the grid scrolls.
 */
@Composable
fun rememberGridTitleLines(state: LazyGridState): Int {
    val sideBySide by remember(state) { derivedStateOf { state.layoutInfo.maxSpan > 1 } }
    return if (sideBySide) 2 else 1
}

private val CardCorner = 28.dp
/** The corners while pressed, which spring back once let go. */
private val PressedCardCorner = 20.dp
private const val PressedCardScale = 0.98f
/** Around the thumbnail, and below the text. */
private val CardPadding = 8.dp
private val CardBottomPadding = 12.dp
private val ThumbnailCorner = 20.dp
private val BadgeInset = 8.dp
private val BadgeHorizontalPadding = 8.dp
private val BadgeVerticalPadding = 4.dp
private val AvatarSize = 56.dp
/** The card's color around the avatar, setting it apart from the thumbnail it overlaps. */
private val AvatarRing = 4.dp
/** How far the avatar reaches up into the thumbnail. */
private val AvatarOverlap = 24.dp
private val AvatarStart = 8.dp
private val AvatarGap = 8.dp
/** Lines the channel name up with the middle of the avatar's part below the thumbnail. */
private val ChannelNameBottom = 6.dp
/** The text's distance from the card's edge, on top of [CardPadding]. */
private val TextInset = 8.dp
private val TitleTop = 8.dp
private val DetailsTop = 4.dp
private val BadgeIconSize = 16.dp
private val BadgeIconGap = 4.dp
/** How far each cover behind a playlist's thumbnail peeks out above the one in front. */
private val StackStep = 4.dp
/** How much narrower each cover behind is, on each side. */
private val StackInset = 8.dp
private val LiveDotSize = 8.dp
private val LiveDotGap = 8.dp

private const val HQ_DEFAULT = "/hqdefault."
private const val HQ_720 = "/hq720."

/**
 * Formats a video's details line: its view count, or for live streams how many are watching,
 * and when it was uploaded. Remembered, since creating an ICU formatter is slow; one per row
 * would make scrolling stutter.
 */
@Composable
fun rememberVideoDetails(): (YouTubeVideo) -> String {
    val locale = LocalConfiguration.current.locales[0]
    val resources = LocalContext.current.resources
    return remember(locale, resources) {
        val countFormat = CompactDecimalFormat.getInstance(locale, CompactDecimalFormat.CompactStyle.SHORT)
        val timeFormat = uploadTimeFormatter(locale)
        val text: (YouTubeVideo) -> String = { video ->
            val count = video.viewCount?.let { views ->
                resources.getQuantityString(
                    if (video.isLive) R.plurals.live_watching else R.plurals.search_views,
                    views.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(),
                    countFormat.format(views),
                )
            }
            listOfNotNull(count, video.publishedAt?.let { relativeUploadTime(it, System.currentTimeMillis(), timeFormat) } ?: video.uploaded).joinToString(" · ")
        }
        text
    }
}

/**
 * A video or live stream as a card: the thumbnail with its length or a live badge, the channel's
 * picture cut to the channel's own shape and reaching up into the thumbnail, then the title and
 * [details]. The card squeezes while pressed. While the video downloads, its progress shows over
 * the thumbnail.
 *
 * @param channelName Shown with the channel's picture, or null to leave both out.
 * @param thumbnail What Coil loads: a URL, or a frame of a file on the device.
 * @param placeholder Shows until the thumbnail loads, and stays when there is none.
 * @param details The views or viewers and the upload time, from [rememberVideoDetails].
 * @param durationSeconds Shown on the thumbnail; null for live streams and when unknown.
 * @param downloadKeys The video's keys in the downloads, as a video and as music; empty if it
 * can't be downloaded.
 * @param onLongClick Opens what else can be done with the video, or null if there is nothing.
 * @param titleMinLines Keeps cards side by side the same height when their titles differ.
 * @param badge Shown on the thumbnail where the length would be, for what has none, such as a
 * playlist's number of videos.
 * @param badgeIcon Shown before [badge].
 * @param stacked Draws two more covers peeking out above the thumbnail, as a playlist's, so it
 * doesn't pass for a video. They take room of their own above it.
 * @param squareThumbnail Shows a square thumbnail, such as a podcast's cover, whole in the middle
 * of the 16:9 frame instead of cropping it.
 * @param iconCover Fills the thumbnail in place of a picture, for what has none of its own, such
 * as the liked videos.
 */
@Composable
fun VideoCard(
    title: String,
    channelName: String?,
    channelAvatarUrl: String?,
    thumbnail: Any?,
    isLive: Boolean,
    durationSeconds: Long?,
    details: String,
    liveBadge: String,
    downloadKeys: List<String>,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    placeholder: ImageVector? = null,
    titleMinLines: Int = 1,
    channelUrl: String? = null,
    badge: String? = null,
    badgeIcon: ImageVector? = null,
    stacked: Boolean = false,
    squareThumbnail: Boolean = false,
    iconCover: ImageVector? = null,
) {
    val openChannel = LocalOpenChannel.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val corner by animateDpAsState(
        targetValue = if (pressed) PressedCardCorner else CardCorner,
        animationSpec = MaterialTheme.motionScheme.fastSpatialSpec(),
        label = "corner",
    )
    val scale by animateFloatAsState(
        targetValue = if (pressed) PressedCardScale else 1f,
        animationSpec = MaterialTheme.motionScheme.fastSpatialSpec(),
        label = "scale",
    )
    val shape = RoundedCornerShape(corner)
    Surface(
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier
            .fillMaxWidth()
            // Read while drawing, so the squeeze doesn't recompose the card every frame.
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            },
    ) {
        Column(
            Modifier
                .clip(shape)
                .combinedClickable(
                    interactionSource = interactionSource,
                    indication = ripple(),
                    onClick = onClick,
                    onLongClick = onLongClick,
                )
                .padding(start = CardPadding, top = CardPadding, end = CardPadding, bottom = CardBottomPadding),
        ) {
            val thumbnailBadge = durationSeconds?.let { formatTime(it * 1_000) } ?: badge
            if (stacked) {
                Box(Modifier.padding(top = StackStep * 2)) {
                    StackLayer(step = 2, color = MaterialTheme.colorScheme.surfaceContainerHighest)
                    StackLayer(step = 1, color = MaterialTheme.colorScheme.outlineVariant)
                    Thumbnail(thumbnail, placeholder, isLive, thumbnailBadge, badgeIcon, liveBadge, downloadKeys, squareThumbnail, iconCover)
                }
            } else {
                Thumbnail(thumbnail, placeholder, isLive, thumbnailBadge, badgeIcon, liveBadge, downloadKeys, squareThumbnail, iconCover)
            }
            if (channelName != null) {
                Row(
                    verticalAlignment = Alignment.Bottom,
                    modifier = Modifier
                        .overlapUp(AvatarOverlap)
                        .padding(start = AvatarStart)
                        .clickable(enabled = channelUrl != null) { channelUrl?.let(openChannel) },
                ) {
                    ChannelAvatar(channelName, channelUrl, channelAvatarUrl)
                    Spacer(Modifier.width(AvatarGap))
                    Text(
                        text = channelName,
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(bottom = ChannelNameBottom),
                    )
                }
            }
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                minLines = titleMinLines,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = TextInset, top = TitleTop, end = TextInset),
            )
            if (details.isNotEmpty()) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.padding(start = TextInset, top = DetailsTop, end = TextInset),
                ) {
                    if (isLive) {
                        Box(
                            Modifier
                                .size(LiveDotSize)
                                .background(MaterialTheme.colorScheme.error, CircleShape),
                        )
                        Spacer(Modifier.width(LiveDotGap))
                    }
                    Text(
                        text = details,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

/** [video] as a [VideoCard]. */
@Composable
fun VideoCard(
    video: YouTubeVideo,
    details: String,
    liveBadge: String,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
    titleMinLines: Int = 1,
) {
    VideoCard(
        title = video.title,
        channelName = video.channelName,
        channelAvatarUrl = video.channelAvatarUrl,
        channelUrl = video.channelUrl,
        thumbnail = video.thumbnailUrl,
        isLive = video.isLive,
        durationSeconds = video.durationSeconds,
        details = details,
        liveBadge = liveBadge,
        downloadKeys = video.videoId?.let { listOf(Downloads.videoKey(it), Downloads.songKey(it)) }.orEmpty(),
        onClick = onClick,
        onLongClick = onLongClick,
        modifier = modifier,
        titleMinLines = titleMinLines,
    )
}

/** The thumbnail with the live badge, or [badge], such as the length, at the top end. */
@Composable
private fun Thumbnail(
    model: Any?,
    placeholder: ImageVector?,
    isLive: Boolean,
    badge: String?,
    badgeIcon: ImageVector?,
    liveBadge: String,
    downloadKeys: List<String>,
    square: Boolean,
    iconCover: ImageVector?,
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(16f / 9f)
            .clip(RoundedCornerShape(ThumbnailCorner))
            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
    ) {
        if (iconCover != null) {
            IconCover(iconCover, Modifier.fillMaxSize())
        }
        if (placeholder != null) {
            Icon(
                imageVector = placeholder,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.align(Alignment.Center),
            )
        }
        // YouTube's 480 px thumbnail is 4:3 with the 16:9 frame between black bars, and its JPEG
        // edges leave a dark line at the top of the crop. The 1280 px one is the frame alone, but
        // videos uploaded below 720p have none, so they keep the 480 px one.
        val hd = remember(model) { (model as? String)?.takeIf { HQ_DEFAULT in it }?.replace(HQ_DEFAULT, HQ_720) }
        var hdFailed by remember(model) { mutableStateOf(false) }
        AsyncImage(
            model = if (hd != null && !hdFailed) hd else model,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            onError = { if (hd != null) hdFailed = true },
            modifier = if (square) {
                Modifier.fillMaxHeight().aspectRatio(1f).align(Alignment.Center)
            } else {
                Modifier.fillMaxSize()
            },
        )
        // At the top, so the bottom edge stays clear for the avatar. The live badge takes the
        // length's place, since a stream has none.
        if (isLive) {
            LiveBadge(
                text = liveBadge,
                modifier = Modifier.align(Alignment.TopEnd).padding(BadgeInset),
                style = MaterialTheme.typography.labelMedium,
            )
        } else if (badge != null) {
            Surface(
                color = Color.Black.copy(alpha = 0.7f),
                contentColor = Color.White,
                shape = MaterialTheme.shapes.small,
                modifier = Modifier.align(Alignment.TopEnd).padding(BadgeInset),
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(BadgeIconGap),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.padding(horizontal = BadgeHorizontalPadding, vertical = BadgeVerticalPadding),
                ) {
                    if (badgeIcon != null) {
                        Icon(badgeIcon, contentDescription = null, modifier = Modifier.size(BadgeIconSize))
                    }
                    Text(text = badge, style = MaterialTheme.typography.labelMedium)
                }
            }
        }
        // The same keys every time, so each is read on every pass.
        val progress = downloadKeys.map { downloadProgress(it) }.firstOrNull { it != null }
        AnimatedVisibility(visible = progress != null, enter = fadeIn(), exit = fadeOut()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(MaterialTheme.colorScheme.scrim.copy(alpha = 0.6f)),
                contentAlignment = Alignment.Center,
            ) {
                // Full while fading out, once the video has left the downloads.
                DownloadProgress(
                    progress = progress ?: 1f,
                    textColor = Color.White,
                    modifier = Modifier.size(52.dp),
                )
            }
        }
    }
}

/**
 * The channel's picture, or its initial while there is none, cut to the channel's own shape
 * inside a ring of the card's color.
 */
@Composable
private fun ChannelAvatar(channelName: String, channelUrl: String?, url: String?) {
    val shape = avatarShape(channelName, channelUrl)
    Box(
        modifier = Modifier
            .size(AvatarSize)
            .clip(shape)
            .background(MaterialTheme.colorScheme.surfaceContainer)
            .padding(AvatarRing)
            .clip(shape)
            .background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = channelName.take(1).uppercase(),
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        // Covers the initial once it loads.
        if (url != null) {
            AsyncImage(
                model = url,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

/**
 * A cover behind the thumbnail, [step] steps up and that much narrower on each side, so its top
 * edge peeks out above the one in front.
 */
@Composable
private fun BoxScope.StackLayer(step: Int, color: Color) {
    Box(
        Modifier
            .matchParentSize()
            .offset(y = -StackStep * step)
            .padding(horizontal = StackInset * step)
            .clip(RoundedCornerShape(ThumbnailCorner))
            .background(color),
    )
}

/** Moves the content up by [by] and takes that much less room, so it overlaps what is above. */
private fun Modifier.overlapUp(by: Dp) = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    val shift = by.roundToPx()
    layout(placeable.width, placeable.height - shift) {
        placeable.place(0, -shift)
    }
}
