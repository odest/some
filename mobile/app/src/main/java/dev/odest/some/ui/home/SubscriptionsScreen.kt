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
import dev.odest.some.ui.library.LibraryAction
import dev.odest.some.ui.library.SelectionToolbar
import dev.odest.some.ui.library.rememberKeptSelection
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.combinedClickable
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.CoverRowHorizontalPadding
import dev.odest.some.ui.components.CoverRowVerticalPadding
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.RowCoverSize
import dev.odest.some.ui.components.FloatingControlElevation
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.library.ListOrder
import dev.odest.some.library.OrderedList
import dev.odest.some.library.SubscriptionSort
import dev.odest.some.library.sortSubscriptions
import dev.odest.some.ui.library.SortButton
import dev.odest.some.ui.library.rememberListOrder
import dev.odest.some.ui.library.subscriptionSortLabel

/** Opens the page listing every subscribed channel. */
val LocalOpenSubscriptions = staticCompositionLocalOf<() -> Unit> { {} }

private val StripAvatarSize = 72.dp

/**
 * Room around a strip item, inside its ripple, so the rounded corners of the ripple don't cut the
 * name. The items' own gap and the list's edge padding give up as much, so the pictures still sit
 * 8 dp apart and 16 dp from the edge.
 */
private val StripItemInset = 4.dp
private val StripNameGap = 4.dp


/** The bar's height with its margin above, which is where the list starts below the status bar. */
private val BarHeight = EdgePadding + SearchBarDefaults.InputFieldHeight

/** How many channels the strip shows; its header's arrow opens all of them. */
private const val STRIP_COUNT = 12

/**
 * The channels that uploaded last on a shelf scrolling sideways, each with its picture and name,
 * under a header whose arrow opens all of them. A tap on a channel opens its page.
 */
@Composable
internal fun SubscriptionStrip(channels: List<FeedChannel>, modifier: Modifier = Modifier) {
    val openChannel = LocalOpenChannel.current
    val openAll = LocalOpenSubscriptions.current
    Column(modifier) {
    ShelfHeader(stringResource(R.string.subscriptions_title)) { ShowAllButton(openAll) }
    LazyRow(
        contentPadding = PaddingValues(horizontal = EdgePadding - StripItemInset),
        horizontalArrangement = Arrangement.spacedBy(ItemGap - StripItemInset * 2),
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
    }
    }
}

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
 * Every subscribed channel in a segmented list, the one that uploaded last first unless another
 * order was chosen, under a floating search bar that filters them by name and holds the order. A row opens the channel's page; its button
 * unsubscribes, after asking. A long press starts selecting channels, which the toolbar taking the
 * search bar's place unsubscribes from together, after asking once.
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
    val orderState = rememberListOrder(OrderedList.SUBSCRIPTIONS, SubscriptionSort.entries, ListOrder(SubscriptionSort.LAST_UPLOAD))
    val order = orderState.order
    // From a medium window up, the rows are wide enough to spell out the unsubscribe button.
    val labeledUnsubscribe = currentWindowAdaptiveInfoV2().windowSizeClass
        .isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND)
    val selection = rememberKeptSelection(OrderedList.SUBSCRIPTIONS)
    val selecting = selection.active
    BackHandler(enabled = selecting, onBack = selection::clear)
    // The selected channels being asked about, to unsubscribe from together.
    var leavingSelected by remember { mutableStateOf<List<FeedChannel>?>(null) }
    val channels = (state as? FeedUiState.Loaded)?.channels
    // Waits for the order too, so the list doesn't jump from one order to another.
    val ordered = remember(channels, order, locale) {
        if (channels == null || order == null) null
        else sortSubscriptions(channels, order, FeedChannel::name, FeedChannel::lastUploadAt)
    }
    val shownChannels = remember(ordered, query) {
        val typed = query.trim()
        if (typed.isEmpty()) ordered else ordered?.filter { it.name.contains(typed, ignoreCase = true) }
    }

    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        when (state) {
            is FeedUiState.Loaded -> if (shownChannels == null) {
                LoadingIndicator(Modifier.align(Alignment.Center))
            } else {
                val shown = shownChannels
                val now = remember { System.currentTimeMillis() }
                // The list scrolls under the search bar and the mini player.
                LazyColumn(
                    contentPadding = PaddingValues(
                        start = EdgePadding,
                        top = BarHeight + EdgePadding,
                        end = EdgePadding,
                        bottom = EdgePadding + bottomPadding,
                    ),
                    verticalArrangement = Arrangement.spacedBy(SegmentGap),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    // The whole width scrolls, even beside the rows.
                    modifier = Modifier.fillMaxSize(),
                ) {
                    itemsIndexed(shown, key = { _, channel -> channel.id }) { index, channel ->
                        val openChannel = LocalOpenChannel.current
                        val toggle = { selection.toggle(channel.id) }
                        SubscriptionRow(
                            channel = channel,
                            shape = segmentedShape(index, shown.size),
                            now = now,
                            timeFormat = timeFormat,
                            labeledUnsubscribe = labeledUnsubscribe,
                            onUnsubscribe = { leaving = channel },
                            onClick = if (selecting) toggle else ({ openChannel(channel.url) }),
                            // No menu to open, so a long press starts selecting.
                            onLongClick = toggle,
                            selecting = selecting,
                            checked = channel.id in selection.ids,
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

        if (selecting) {
            Box(Modifier.align(Alignment.TopCenter).padding(start = EdgePadding, top = EdgePadding, end = EdgePadding)) {
                val shown = shownChannels.orEmpty()
                SelectionToolbar(
                    selection = selection,
                    available = remember(shown) { shown.mapTo(HashSet()) { it.id } },
                    actions = emptyList(),
                    // Ends the selection once it is answered.
                    primary = LibraryAction(Icons.Outlined.PersonRemove, R.string.subscriptions_unsubscribe, opensPanel = true) {
                        leavingSelected = shown.filter { it.id in selection.ids }
                    },
                )
            }
        } else
        // As far from the status bar as from the sides, like the search bar on the Search tab.
        // A collapsed SearchBar only opens its full-screen search when tapped and never takes
        // text, so this is a plain text field on a surface that looks like the search bar.
        Surface(
            shape = SearchBarDefaults.inputFieldShape,
            color = SearchBarDefaults.colors().containerColor,
            shadowElevation = FloatingControlElevation,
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
                // Clearing what was typed, or while nothing is, the order of the channels.
                trailingIcon = if (query.isNotEmpty()) {
                    {
                        IconButton(onClick = queryState::clearText, shapes = IconButtonDefaults.shapes()) {
                            Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.search_clear))
                        }
                    }
                } else if (order != null && (state as? FeedUiState.Loaded)?.channels.orEmpty().size > 1) {
                    { SortButton(SubscriptionSort.entries, order, { subscriptionSortLabel(it) }, orderState.onOrder) }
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
    leavingSelected?.let { selected ->
        ConfirmDialog(
            icon = Icons.Outlined.PersonRemove,
            title = pluralStringResource(R.plurals.subscriptions_unsubscribe_channels_title, selected.size, selected.size),
            message = pluralStringResource(R.plurals.subscriptions_unsubscribe_channels_message, selected.size),
            confirmLabel = stringResource(R.string.subscriptions_unsubscribe),
            onConfirm = {
                viewModel.unsubscribe(selected)
                selection.clear()
            },
            onDismiss = { leavingSelected = null },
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
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    selecting: Boolean,
    checked: Boolean,
    modifier: Modifier = Modifier,
) {
    val container by animateColorAsState(
        if (checked) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer,
        MaterialTheme.motionScheme.fastEffectsSpec(),
        label = "channel selection",
    )
    Surface(
        shape = shape,
        color = container,
        contentColor = if (checked) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurface,
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(RowLeadingGap),
            modifier = Modifier
                .semantics { if (checked) selected = true }
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding),
        ) {
            ChannelPicture(channel, RowCoverSize)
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
                        color = if (checked) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            // While selecting, the toolbar unsubscribes, and the row only marks the selection.
            if (selecting) {
                if (checked) Icon(Icons.Filled.CheckCircle, contentDescription = null)
            } else if (labeledUnsubscribe) {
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
