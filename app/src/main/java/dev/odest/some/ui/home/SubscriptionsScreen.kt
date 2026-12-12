package dev.odest.some.ui.home

import dev.odest.some.ui.components.relativeUploadTime
import dev.odest.some.ui.components.uploadTimeFormatter
import androidx.compose.ui.platform.LocalConfiguration
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.PersonRemove
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.window.core.layout.WindowSizeClass
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.ui.graphics.Color
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.ConfirmDialog
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.components.segmentedShape

/** Opens the page listing every subscribed channel. */
val LocalOpenSubscriptions = staticCompositionLocalOf<() -> Unit> { {} }

// The page's spacing, which follows the other pages: 16 dp from the sides and the status bar,
// 24 dp between shelves, 8 dp between items in a row, 2 dp between the rows of a segmented group.
private val EdgePadding = 16.dp
private val ItemGap = 8.dp
private val StripAvatarSize = 72.dp

/**
 * Room around a strip item, inside its ripple, so the rounded corners of the ripple don't cut the
 * name. The items' own gap and the list's edge padding give up as much, so the pictures still sit
 * 8 dp apart and 16 dp from the edge.
 */
private val StripItemInset = 4.dp
private val StripNameGap = 4.dp
private val RowGap = 2.dp
private val CoverSize = 52.dp
private val RowHorizontalPadding = 12.dp
private val RowVerticalPadding = 10.dp
private val RowContentGap = 16.dp
private val SupportingGap = 4.dp
private val SearchElevation = 6.dp


/** The bar's height with its margin above, which is where the list starts below the status bar. */
private val BarHeight = EdgePadding + SearchBarDefaults.InputFieldHeight

/** How many channels the strip shows before its button to the whole list. */
private const val STRIP_COUNT = 12

/**
 * The channels that uploaded last on a shelf scrolling sideways, each with its picture and name,
 * then a button to all of them. A tap on a channel opens its page.
 */
@Composable
internal fun SubscriptionStrip(channels: List<FeedChannel>, modifier: Modifier = Modifier) {
    val openChannel = LocalOpenChannel.current
    val openAll = LocalOpenSubscriptions.current
    LazyRow(
        contentPadding = PaddingValues(horizontal = EdgePadding - StripItemInset),
        horizontalArrangement = Arrangement.spacedBy(ItemGap - StripItemInset * 2),
        modifier = modifier,
    ) {
        items(channels.take(STRIP_COUNT), key = FeedChannel::id) { channel ->
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(StripNameGap),
                modifier = Modifier
                    .width(StripAvatarSize + StripItemInset * 2)
                    .clip(MaterialTheme.shapes.medium)
                    .clickable { openChannel(channel.url) }
                    .padding(StripItemInset),
            ) {
                ChannelPicture(channel, StripAvatarSize)
                Text(
                    text = channel.name,
                    style = MaterialTheme.typography.labelMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
            }
        }
        item(key = KEY_ALL) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(StripAvatarSize + StripItemInset * 2)
                    .clip(MaterialTheme.shapes.medium)
                    .clickable(onClick = openAll),
            ) {
                Text(
                    text = stringResource(R.string.subscriptions_all),
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
        }
    }
}

private const val KEY_ALL = "all"

/** The channel's picture in the channel's own shape, or its initial while there is none. */
@Composable
private fun ChannelPicture(channel: FeedChannel, size: Dp) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(size)
            .clip(avatarShape(channel.name, channel.url))
            .background(MaterialTheme.colorScheme.secondaryContainer),
    ) {
        Text(
            text = channel.name.take(1).uppercase(),
            style = MaterialTheme.typography.titleLarge,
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
 * Every subscribed channel in a segmented list, the one that uploaded last first, under a
 * floating search bar that filters them by name. A row opens the channel's page; its button
 * unsubscribes, after asking.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun SubscriptionsScreen(
    bottomPadding: Dp,
    onBack: () -> Unit,
    viewModel: HomeViewModel = viewModel(),
) {
    BackHandler(onBack = onBack)
    val feed by viewModel.feed.collectAsStateWithLifecycle()
    val queryState = rememberTextFieldState()
    val query = queryState.text.toString()
    val state = feed
    val locale = LocalConfiguration.current.locales[0]
    val timeFormat = remember(locale) { uploadTimeFormatter(locale) }
    var leaving by remember { mutableStateOf<FeedChannel?>(null) }
    // From a medium window up, the rows are wide enough to spell out the unsubscribe button.
    val labeledUnsubscribe = currentWindowAdaptiveInfoV2().windowSizeClass
        .isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND)

    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        when (state) {
            is FeedUiState.Loaded -> {
                val shown = remember(state.channels, query) {
                    val typed = query.trim()
                    if (typed.isEmpty()) state.channels else state.channels.filter { it.name.contains(typed, ignoreCase = true) }
                }
                val now = remember { System.currentTimeMillis() }
                // The list scrolls under the search bar and the mini player.
                LazyColumn(
                    contentPadding = PaddingValues(
                        start = EdgePadding,
                        top = BarHeight + EdgePadding,
                        end = EdgePadding,
                        bottom = EdgePadding + bottomPadding,
                    ),
                    verticalArrangement = Arrangement.spacedBy(RowGap),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    // The whole width scrolls, even beside the rows.
                    modifier = Modifier.fillMaxSize(),
                ) {
                    itemsIndexed(shown, key = { _, channel -> channel.id }) { index, channel ->
                        SubscriptionRow(
                            channel = channel,
                            shape = segmentedShape(index, shown.size),
                            now = now,
                            timeFormat = timeFormat,
                            labeledUnsubscribe = labeledUnsubscribe,
                            onUnsubscribe = { leaving = channel },
                            modifier = Modifier.widthIn(max = ListMaxWidth),
                        )
                    }
                }
                if (shown.isEmpty()) {
                    Text(
                        text = stringResource(if (state.channels.isEmpty()) R.string.subscriptions_empty else R.string.search_no_results),
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.align(Alignment.Center),
                    )
                }
            }
            is FeedUiState.Loading -> LoadingIndicator(Modifier.align(Alignment.Center))
            else -> Text(
                // Off once the last channel is unsubscribed from.
                text = stringResource(if (state == FeedUiState.Off) R.string.subscriptions_empty else R.string.home_feed_error),
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.align(Alignment.Center),
            )
        }

        // As far from the status bar as from the sides, like the search bar on the Search tab.
        // A collapsed SearchBar only opens its full-screen search when tapped and never takes
        // text, so this is a plain text field on a surface that looks like the search bar.
        Surface(
            shape = SearchBarDefaults.inputFieldShape,
            color = SearchBarDefaults.colors().containerColor,
            shadowElevation = SearchElevation,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(start = EdgePadding, top = EdgePadding, end = EdgePadding)
                .widthIn(max = ListMaxWidth)
                .fillMaxWidth(),
        ) {
            TextField(
                state = queryState,
                lineLimits = TextFieldLineLimits.SingleLine,
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = Color.Transparent,
                    unfocusedContainerColor = Color.Transparent,
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent,
                ),
                placeholder = { Text(stringResource(R.string.search_hint)) },
                leadingIcon = {
                    IconButton(onClick = onBack, shapes = IconButtonDefaults.shapes()) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
                    }
                },
                trailingIcon = if (query.isNotEmpty()) {
                    {
                        IconButton(onClick = queryState::clearText, shapes = IconButtonDefaults.shapes()) {
                            Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.search_clear))
                        }
                    }
                } else {
                    null
                },
            )
        }
    }

    leaving?.let { channel ->
        ConfirmDialog(
            icon = Icons.Outlined.PersonRemove,
            title = stringResource(R.string.subscriptions_unsubscribe_title, channel.name),
            message = stringResource(R.string.subscriptions_unsubscribe_message),
            confirmLabel = stringResource(R.string.subscriptions_unsubscribe),
            onConfirm = { viewModel.unsubscribe(channel) },
            onDismiss = { leaving = null },
        )
    }
}

/**
 * A channel's row: its picture, name and when it last uploaded, and a button to unsubscribe.
 */
@Composable
private fun SubscriptionRow(
    channel: FeedChannel,
    shape: androidx.compose.ui.graphics.Shape,
    now: Long,
    timeFormat: android.icu.text.RelativeDateTimeFormatter,
    labeledUnsubscribe: Boolean,
    onUnsubscribe: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val openChannel = LocalOpenChannel.current
    Surface(
        onClick = { openChannel(channel.url) },
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(RowContentGap),
            modifier = Modifier.padding(horizontal = RowHorizontalPadding, vertical = RowVerticalPadding),
        ) {
            ChannelPicture(channel, CoverSize)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
                Text(
                    text = channel.name,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                channel.lastUploadAt?.let { uploaded ->
                    Text(
                        text = stringResource(
                            R.string.subscriptions_last_upload,
                            relativeUploadTime(uploaded, now, timeFormat),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (labeledUnsubscribe) {
                FilledTonalButton(
                    onClick = onUnsubscribe,
                    shapes = ButtonDefaults.shapes(),
                    contentPadding = ButtonDefaults.ButtonWithIconContentPadding,
                ) {
                    Icon(Icons.Outlined.PersonRemove, contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
                    Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                    Text(stringResource(R.string.subscriptions_unsubscribe), maxLines = 1)
                }
            } else {
                FilledTonalIconButton(onClick = onUnsubscribe, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.Outlined.PersonRemove, contentDescription = stringResource(R.string.subscriptions_unsubscribe))
                }
            }
        }
    }
}
