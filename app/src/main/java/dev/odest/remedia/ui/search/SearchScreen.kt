package dev.odest.remedia.ui.search

import android.icu.text.CompactDecimalFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fitInside
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Button
import androidx.compose.material3.ExpandedFullScreenSearchBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSearchBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.player.formatTime
import dev.odest.remedia.ui.components.EmptyState
import dev.odest.remedia.ui.components.LiveBadge
import dev.odest.remedia.ui.components.LoadMoreFooter
import dev.odest.remedia.ui.components.segmentedShape
import dev.odest.remedia.youtube.YouTubeVideo
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/**
 * The Search tab, built on the Material 3 search bar. Collapsed, the bar floats over the results;
 * tapping it expands it full screen over the search history, narrowed to entries containing what
 * is typed. It opens expanded, with the keyboard up, while nothing has been searched yet.
 *
 * @param titleCollapsedFraction How far the title bar has scrolled away, from 0 to 1.
 * @param onOpenVideo Called when a result is tapped.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SearchScreen(
    contentPadding: PaddingValues,
    titleCollapsedFraction: () -> Float,
    onOpenVideo: (YouTubeVideo) -> Unit,
    viewModel: SearchViewModel = viewModel(),
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()
    val history by viewModel.historyEntries.collectAsStateWithLifecycle()
    val searchBarState = rememberSearchBarState()
    val scope = rememberCoroutineScope()

    // The expanded bar focuses its field itself, which brings up the keyboard.
    LaunchedEffect(Unit) {
        if (viewModel.uiState.value == SearchUiState.Idle) searchBarState.animateToExpanded()
    }

    val submit: (String) -> Unit = { text ->
        if (text.isNotBlank()) {
            viewModel.search(text)
            scope.launch { searchBarState.animateToCollapsed() }
        }
    }

    // Shared by the collapsed and the expanded bar, as the search bar API expects.
    val inputField = @Composable {
        SearchBarDefaults.InputField(
            textFieldState = viewModel.query,
            searchBarState = searchBarState,
            onSearch = submit,
            placeholder = { Text(stringResource(R.string.search_hint)) },
            leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null) },
            trailingIcon = if (viewModel.query.text.isNotEmpty()) {
                {
                    IconButton(
                        onClick = {
                            // Back to the history, ready to type again.
                            viewModel.clear()
                            scope.launch { searchBarState.animateToExpanded() }
                        },
                        shapes = IconButtonDefaults.shapes(),
                    ) {
                        Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.search_clear))
                    }
                }
            } else {
                null
            },
        )
    }

    // The padding goes inside the lists, so they scroll under what floats over them: the search
    // bar at the top and the mini player at the bottom.
    val layoutDirection = LocalLayoutDirection.current
    val bottomPadding = contentPadding.calculateBottomPadding()
    Box(
        Modifier
            .fillMaxSize()
            .padding(
                start = contentPadding.calculateStartPadding(layoutDirection),
                top = contentPadding.calculateTopPadding(),
                end = contentPadding.calculateEndPadding(layoutDirection),
            )
            .consumeWindowInsets(contentPadding),
    ) {
        val fill = Modifier
            .fillMaxSize()
            .padding(top = BarAreaHeight, bottom = bottomPadding)
        when (val state = uiState) {
            SearchUiState.Idle -> EmptyState(
                icon = Icons.Outlined.Search,
                shape = MaterialShapes.SoftBurst,
                title = stringResource(R.string.empty_title),
                message = stringResource(R.string.search_start),
                modifier = fill,
            )
            SearchUiState.Loading -> Loading(fill)
            SearchUiState.Error -> Message(
                text = stringResource(R.string.search_error),
                onRetry = viewModel::retry,
                modifier = fill,
            )
            is SearchUiState.Loaded -> if (state.videos.isEmpty()) {
                Message(text = stringResource(R.string.search_no_results), onRetry = null, modifier = fill)
            } else {
                ResultList(
                    state = state,
                    bottomPadding = bottomPadding,
                    onOpenVideo = onOpenVideo,
                    onLoadMore = viewModel::loadMore,
                )
            }
        }

        SearchBar(
            state = searchBarState,
            inputField = inputField,
            // Lifts it off the list scrolling underneath.
            shadowElevation = 6.dp,
            modifier = Modifier
                .align(Alignment.TopCenter)
                // Right below the title bar; as the title scrolls away it moves down to 16dp below
                // the status bar, as far as it is from the sides. Read during layout, so scrolling
                // doesn't recompose it.
                .offset { IntOffset(0, (BarEdgeMargin.toPx() * titleCollapsedFraction()).roundToInt()) }
                .fillMaxWidth()
                .padding(horizontal = BarEdgeMargin),
        )
    }

    ExpandedFullScreenSearchBar(state = searchBarState, inputField = inputField) {
        val typed = viewModel.query.text.toString().trim()
        val entries = if (typed.isEmpty()) history else history.filter { it.contains(typed, ignoreCase = true) }
        HistoryList(
            entries = entries,
            onSelect = { entry ->
                viewModel.query.setTextAndPlaceCursorAtEnd(entry)
                submit(entry)
            },
            onRemove = viewModel::removeFromHistory,
        )
    }
}

/** The bar's distance from the sides, and from the top once the title has scrolled away. */
private val BarEdgeMargin = 16.dp

/** The room the floating search bar takes at the top, which the lists start below. */
private val BarAreaHeight = SearchBarDefaults.InputFieldHeight + 20.dp

private const val CONTENT_TYPE_HISTORY = "history"

/** Past searches as one segmented group. Tapping one searches it again. */
@Composable
private fun HistoryList(
    entries: List<String>,
    onSelect: (String) -> Unit,
    onRemove: (String) -> Unit,
) {
    LazyColumn(
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier
            .fillMaxSize()
            // Keeps the last entries above the keyboard.
            .fitInside(WindowInsetsRulers.Ime.current),
    ) {
        itemsIndexed(entries, key = { _, entry -> entry }, contentType = { _, _ -> CONTENT_TYPE_HISTORY }) { index, entry ->
            HistoryRow(
                entry = entry,
                shape = segmentedShape(index, entries.size),
                onClick = { onSelect(entry) },
                onRemove = { onRemove(entry) },
            )
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun HistoryRow(entry: String, shape: Shape, onClick: () -> Unit, onRemove: () -> Unit) {
    Surface(
        onClick = onClick,
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                imageVector = Icons.Filled.History,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = entry,
                style = MaterialTheme.typography.bodyLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 16.dp),
            )
            IconButton(onClick = onRemove, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.search_remove_from_history))
            }
        }
    }
}

/** How close to the end, in items, the next page starts loading. */
private const val LOAD_MORE_THRESHOLD = 5
private const val CONTENT_TYPE_VIDEO = "video"
private const val KEY_FOOTER = "footer"

/**
 * The results in a lazy list, which composes only the rows on screen. Scrolling near the end
 * loads the next page; a footer shows its progress or a retry button.
 */
@Composable
private fun ResultList(
    state: SearchUiState.Loaded,
    bottomPadding: Dp,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onLoadMore: () -> Unit,
) {
    // A new search starts again from the top.
    val listState = remember(state.videos.firstOrNull()?.url) { LazyListState() }
    val isNearEnd by remember(listState) {
        derivedStateOf {
            val layoutInfo = listState.layoutInfo
            val lastVisible = layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: return@derivedStateOf false
            lastVisible >= layoutInfo.totalItemsCount - 1 - LOAD_MORE_THRESHOLD
        }
    }
    // Keyed on the size too, so a page too short to fill the screen still pulls the next one.
    LaunchedEffect(isNearEnd, state.videos.size) {
        if (isNearEnd) onLoadMore()
    }

    // Resolved once here rather than in every row.
    val locale = LocalConfiguration.current.locales[0]
    val resources = LocalContext.current.resources
    // Creating an ICU formatter is slow; one per row would make scrolling stutter.
    val details: (YouTubeVideo) -> String = remember(locale, resources) {
        val countFormat = CompactDecimalFormat.getInstance(locale, CompactDecimalFormat.CompactStyle.SHORT)
        val text: (YouTubeVideo) -> String = { video ->
            val count = video.viewCount?.let { views ->
                resources.getQuantityString(
                    if (video.isLive) R.plurals.live_watching else R.plurals.search_views,
                    views.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(),
                    countFormat.format(views),
                )
            }
            listOfNotNull(count, video.uploaded).joinToString(" · ")
        }
        text
    }
    val liveBadge = stringResource(R.string.live_badge)

    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(top = BarAreaHeight, bottom = 8.dp + bottomPadding),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(state.videos, key = YouTubeVideo::url, contentType = { CONTENT_TYPE_VIDEO }) { video ->
            ResultRow(
                video = video,
                details = details(video),
                liveBadge = liveBadge,
                onClick = { onOpenVideo(video) },
            )
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
}

/** A thumbnail with the length or a live badge, next to the title, channel and view count. */
@Composable
private fun ResultRow(video: YouTubeVideo, details: String, liveBadge: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
    ) {
        Box(
            modifier = Modifier
                .width(168.dp)
                .aspectRatio(16f / 9f)
                .clip(MaterialTheme.shapes.large)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        ) {
            AsyncImage(
                model = video.thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            val badgeModifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(6.dp)
            if (video.isLive) {
                LiveBadge(text = liveBadge, modifier = badgeModifier)
            } else if (video.durationSeconds != null) {
                Surface(
                    color = Color.Black.copy(alpha = 0.7f),
                    contentColor = Color.White,
                    shape = MaterialTheme.shapes.small,
                    modifier = badgeModifier,
                ) {
                    Text(
                        text = formatTime(video.durationSeconds * 1_000),
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                    )
                }
            }
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = video.title,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            video.channelName?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (details.isNotEmpty()) {
                Text(
                    text = details,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Loading(modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        LoadingIndicator()
    }
}

/** A centered message, with a retry button if [onRetry] is given. */
@Composable
private fun Message(text: String, onRetry: (() -> Unit)?, modifier: Modifier) {
    Column(
        modifier = modifier.padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyLarge,
            textAlign = TextAlign.Center,
        )
        if (onRetry != null) {
            Spacer(Modifier.height(16.dp))
            Button(onClick = onRetry) {
                Text(stringResource(R.string.retry))
            }
        }
    }
}
