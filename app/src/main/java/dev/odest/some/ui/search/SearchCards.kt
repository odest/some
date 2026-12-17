package dev.odest.some.ui.search

import android.icu.text.CompactDecimalFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import dev.odest.some.player.formatTime
import dev.odest.some.ui.components.TrackRowEnding
import dev.odest.some.ui.components.currentTrackSemantics
import dev.odest.some.ui.components.musicRowColor
import dev.odest.some.ui.components.musicRowSupportingColor
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.PlaylistPlay
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.VideoCard
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.home.CollectionMenu
import dev.odest.some.ui.home.LocalOpenChannel
import dev.odest.some.ui.home.MenuCollection
import dev.odest.some.ui.home.LocalOpenVideoPlaylist
import dev.odest.some.ui.home.isSquare
import dev.odest.some.youtube.SearchItem
import dev.odest.some.youtube.Subscription
import dev.odest.some.youtube.Subscriptions
import kotlinx.coroutines.launch

private val RowCoverSize = 52.dp
private val RowPaddingHorizontal = 12.dp
private val RowPaddingVertical = 10.dp
private val RowCoverGap = 16.dp

/**
 * A YouTube Music result that isn't a song, as a row of a segmented group: a video, an album, a
 * playlist, an artist, or a podcast, with its picture cut to [coverShape] over [icon] while it
 * loads, its title, the line below it, and its length at the end if it has one.
 *
 * @param shape The row's place in the group, from [segmentedShape].
 * @param onLongClick Opens what else can be done with the result, or null if there is nothing.
 */
@Composable
internal fun MusicResultRow(
    title: String,
    subtitle: String?,
    thumbnailUrl: String?,
    coverShape: Shape,
    icon: ImageVector,
    shape: Shape,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onLongClick: (() -> Unit)? = null,
    durationSeconds: Long? = null,
    isCurrent: Boolean = false,
) {
    Surface(
        shape = shape,
        color = musicRowColor(isCurrent),
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .currentTrackSemantics(isCurrent)
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = RowPaddingHorizontal, vertical = RowPaddingVertical),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(RowCoverSize)
                    .clip(coverShape)
                    .background(MaterialTheme.colorScheme.secondaryContainer),
            ) {
                Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSecondaryContainer)
                // Covers the icon once the picture loads.
                if (thumbnailUrl != null) {
                    AsyncImage(
                        model = thumbnailUrl,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
            Spacer(Modifier.width(RowCoverGap))
            Column(Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (subtitle != null) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodyMedium,
                        color = musicRowSupportingColor(isCurrent),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            TrackRowEnding(isCurrent, durationSeconds?.let { formatTime(it * 1_000) })
        }
    }
}

/** The best match's picture, larger than a row's so the match stands out from what follows it. */
private val TopCoverSize = 80.dp
private val TopPadding = 16.dp

/**
 * YouTube Music's best match, as the first row of its segmented group: a larger picture cut to
 * [coverShape] over [icon] while it loads, its title in a larger style, and the line below it.
 *
 * @param shape The row's place in the group, from [segmentedShape].
 * @param onLongClick Opens what else can be done with the result, or null if there is nothing.
 */
@Composable
internal fun TopResultRow(
    title: String,
    subtitle: String?,
    thumbnailUrl: String?,
    coverShape: Shape,
    icon: ImageVector,
    shape: Shape,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onLongClick: (() -> Unit)? = null,
    isCurrent: Boolean = false,
) {
    Surface(
        shape = shape,
        color = musicRowColor(isCurrent),
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .currentTrackSemantics(isCurrent)
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(TopPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(TopCoverSize)
                    .clip(coverShape)
                    .background(MaterialTheme.colorScheme.secondaryContainer),
            ) {
                Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSecondaryContainer)
                if (thumbnailUrl != null) {
                    AsyncImage(
                        model = thumbnailUrl,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
            Spacer(Modifier.width(RowCoverGap))
            Column(Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (subtitle != null) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodyMedium,
                        color = musicRowSupportingColor(isCurrent),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

/** The same corners as a video card, so the cards in one grid look alike. */
private val CardCorner = 28.dp

/** Around the card's content, and between the picture, the text, and the button. */
private val ChannelCardPadding = 16.dp
private val ChannelAvatarSize = 64.dp
private val ChannelTextGap = 4.dp
private val VerifiedIconSize = 16.dp

/**
 * A channel found by a search: its picture in the channel's own shape, its name, how many
 * subscribe to it, and a button to subscribe or unsubscribe, then the start of its description.
 * Tapping it opens the channel.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ChannelCard(channel: SearchItem.Channel, modifier: Modifier = Modifier) {
    val openChannel = LocalOpenChannel.current
    val locale = LocalConfiguration.current.locales[0]
    val countFormat = remember(locale) { CompactDecimalFormat.getInstance(locale, CompactDecimalFormat.CompactStyle.SHORT) }
    val context = LocalContext.current
    val subscriptions = remember(context) { Subscriptions(context) }
    // Null until read, so the button doesn't offer to subscribe to a channel already subscribed to.
    val subscribed by subscriptions.channels.collectAsStateWithLifecycle(initialValue = null)
    val channelId = channel.channelId
    val scope = rememberCoroutineScope()
    Surface(
        onClick = { openChannel(channel.url) },
        shape = RoundedCornerShape(CardCorner),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            verticalArrangement = Arrangement.spacedBy(ChannelCardPadding),
            modifier = Modifier.padding(ChannelCardPadding),
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(ChannelCardPadding),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ChannelPicture(channel)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(ChannelTextGap)) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(ChannelTextGap),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = channel.name,
                            style = MaterialTheme.typography.titleMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (channel.isVerified) {
                            Icon(
                                Icons.Filled.CheckCircle,
                                contentDescription = stringResource(R.string.search_verified),
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(VerifiedIconSize),
                            )
                        }
                    }
                    channel.subscriberCount?.let { count ->
                        Text(
                            text = pluralStringResource(
                                R.plurals.search_subscribers,
                                count.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(),
                                countFormat.format(count),
                            ),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                if (channelId != null) {
                    // One button both ways, as on the channel's page.
                    if (subscribed.orEmpty().any { it.channelId == channelId }) {
                        FilledTonalButton(
                            onClick = { scope.launch { subscriptions.remove(channelId) } },
                            shapes = ButtonDefaults.shapes(),
                        ) {
                            Text(stringResource(R.string.subscriptions_unsubscribe))
                        }
                    } else {
                        Button(
                            onClick = { scope.launch { subscriptions.add(Subscription(channelId, channel.name)) } },
                            enabled = subscribed != null,
                            shapes = ButtonDefaults.shapes(),
                        ) {
                            Text(stringResource(R.string.channel_subscribe))
                        }
                    }
                }
            }
            channel.description?.let { description ->
                Text(
                    text = description,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** The channel's picture in its own shape, or its initial while there is none. */
@Composable
private fun ChannelPicture(channel: SearchItem.Channel) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(ChannelAvatarSize)
            .clip(avatarShape(channel.name, channel.url))
            .background(MaterialTheme.colorScheme.secondaryContainer),
    ) {
        Text(
            text = channel.name.take(1).uppercase(),
            style = MaterialTheme.typography.headlineSmall,
            color = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        // Covers the initial once it loads.
        if (channel.avatarUrl != null) {
            AsyncImage(
                model = channel.avatarUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

/**
 * A playlist found by a search, as a video card set apart from the videos: covers stacked behind
 * its own, the number of videos with a playlist icon where a video's length would be, and
 * "Playlist" or "Mix" and who made it below. A square cover, such as a podcast's, shows whole.
 * Tapping it opens the playlist; a long press opens its menu.
 */
@Composable
internal fun PlaylistCard(playlist: SearchItem.Playlist, liveBadge: String, titleMinLines: Int, modifier: Modifier = Modifier) {
    val openPlaylist = LocalOpenVideoPlaylist.current
    val square = isSquare(playlist.thumbnailWidth, playlist.thumbnailHeight)
    var menuOpen by remember { mutableStateOf(false) }
    if (menuOpen) {
        val menu = MenuCollection.Video(
            url = playlist.url,
            title = playlist.title,
            channelName = playlist.channelName,
            channelUrl = playlist.channelUrl,
            thumbnailUrl = playlist.thumbnailUrl,
            videoCount = playlist.videoCount,
            squareThumbnail = square,
        )
        CollectionMenu(menu, onDismiss = { menuOpen = false })
    }
    val kind = stringResource(if (playlist.isMix) R.string.search_mix else R.string.search_playlist)
    VideoCard(
        title = playlist.title,
        // Search results don't carry the maker's picture, so the maker goes in the details instead
        // of beside a picture, as on a video.
        channelName = null,
        channelAvatarUrl = null,
        thumbnail = playlist.thumbnailUrl,
        isLive = false,
        durationSeconds = null,
        details = listOfNotNull(kind, playlist.channelName).joinToString(" · "),
        liveBadge = liveBadge,
        downloadKeys = emptyList(),
        onClick = { openPlaylist(playlist.url) },
        onLongClick = { menuOpen = true },
        modifier = modifier,
        titleMinLines = titleMinLines,
        badge = playlist.videoCount?.let { count ->
            pluralStringResource(R.plurals.search_video_count, count.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(), count)
        } ?: kind,
        badgeIcon = Icons.AutoMirrored.Filled.PlaylistPlay,
        squareThumbnail = square,
        stacked = true,
    )
}
