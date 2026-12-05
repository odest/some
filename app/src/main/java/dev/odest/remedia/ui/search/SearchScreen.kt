package dev.odest.remedia.ui.search

import android.icu.text.CompactDecimalFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.NorthWest
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.SmartDisplay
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.odest.remedia.ui.music.TrackMenu
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.util.lerp
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.player.formatTime
import dev.odest.remedia.download.Downloads
import dev.odest.remedia.ui.components.DownloadProgress
import dev.odest.remedia.ui.components.EmptyState
import dev.odest.remedia.ui.components.VideoMenu
import dev.odest.remedia.ui.components.downloadProgress
import dev.odest.remedia.ui.components.videoId
import dev.odest.remedia.ui.components.LiveBadge
import dev.odest.remedia.ui.components.LoadMoreFooter
import dev.odest.remedia.ui.components.PagerSection
import dev.odest.remedia.ui.components.SectionPager
import dev.odest.remedia.ui.components.SectionSwitcherAreaHeight
import dev.odest.remedia.ui.components.TrackRow
import dev.odest.remedia.ui.components.segmentedShape
import dev.odest.remedia.youtube.MusicTrack
import dev.odest.remedia.youtube.YouTubeVideo
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * The Search tab, built on the Material 3 search bar. Collapsed, the bar floats over the results;
 * tapping it expands it full screen over the search history, narrowed to entries containing what
 * is typed, and YouTube's suggestions for it. It opens expanded, with the keyboard up, while
 * nothing has been searched yet.
 *
 * Once something is searched, YouTube's videos and YouTube Music's songs show side by side in a
 * [SectionPager], under the bar and the section switcher. The bar scrolls away with the results
 * and only comes back once they are scrolled back to the top, like part of the page; the switcher
 * stays.
 *
 * @param onOpenVideo Called when a video is tapped.
 * @param onPlayTrack Called when a song is tapped.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SearchScreen(
    contentPadding: PaddingValues,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    viewModel: SearchViewModel = viewModel(),
) {
    val videos by viewModel.videos.collectAsStateWithLifecycle()
    val music by viewModel.music.collectAsStateWithLifecycle()
    val history by viewModel.historyEntries.collectAsStateWithLifecycle()
    val searchBarState = rememberSearchBarState()
    val scope = rememberCoroutineScope()

    // The expanded bar focuses its field itself, which brings up the keyboard.
    LaunchedEffect(Unit) {
        if (viewModel.videos.value == SearchResults.Idle) searchBarState.animateToExpanded()
    }

    val pagerState = rememberPagerState { SearchSection.entries.size }
    // Hoisted so the bar can follow them. A new search starts each list again from the top.
    val videoList = remember((videos as? SearchResults.Loaded)?.items?.firstOrNull()?.url) { LazyListState() }
    val musicList = remember((music as? SearchResults.Loaded)?.items?.firstOrNull()?.videoId) { LazyListState() }
    val barPx = with(LocalDensity.current) { BarHeight.toPx() }
    SnapBarEffect(videoList, barPx)
    SnapBarEffect(musicList, barPx)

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

    val searchBar = @Composable { modifier: Modifier ->
        SearchBar(
            state = searchBarState,
            inputField = inputField,
            // Lifts it off the list scrolling underneath.
            shadowElevation = 6.dp,
            modifier = modifier
                .fillMaxWidth()
                // As far from the status bar as from the sides.
                .padding(start = BarEdgeMargin, top = BarEdgeMargin, end = BarEdgeMargin),
        )
    }

    // The padding goes inside the lists, so they scroll under what floats over them: the search
    // bar and the section switcher at the top, and the mini player at the bottom.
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
        if (videos == SearchResults.Idle) {
            EmptyState(
                icon = Icons.Outlined.Search,
                shape = MaterialShapes.SoftBurst,
                title = stringResource(R.string.empty_title),
                message = stringResource(R.string.search_start),
                modifier = Modifier
                    .fillMaxSize()
                    .padding(top = BarAreaHeight, bottom = bottomPadding),
            )
            searchBar(Modifier.align(Alignment.TopCenter))
        } else {
            SectionPager(
                sections = SearchSection.entries,
                state = pagerState,
                header = { searchBar(Modifier) },
                // Follows the page in view, and blends the two pages' while swiping between them.
                headerOffset = {
                    val position = (pagerState.currentPage + pagerState.currentPageOffsetFraction).coerceIn(0f, 1f)
                    lerp(videoList.barOffset(barPx), musicList.barOffset(barPx), position).roundToInt()
                },
                modifier = Modifier
                    .fillMaxSize()
                    // The screen starts below the status bar; the bar must vanish at that edge
                    // rather than slide on behind the status bar, where it would still show.
                    .clipToBounds(),
            ) { page ->
                val fill = Modifier
                    .fillMaxSize()
                    .padding(top = ResultsTop, bottom = bottomPadding)
                when (SearchSection.entries[page]) {
                    SearchSection.VIDEOS -> Results(videos, fill, onRetry = viewModel::retryVideos) { state ->
                        VideoResultList(
                            state = state,
                            listState = videoList,
                            bottomPadding = bottomPadding,
                            onOpenVideo = onOpenVideo,
                            onLoadMore = viewModel::loadMoreVideos,
                        )
                    }
                    SearchSection.MUSIC -> Results(music, fill, onRetry = viewModel::retryMusic) { state ->
                        MusicResultList(
                            state = state,
                            listState = musicList,
                            bottomPadding = bottomPadding,
                            onPlayTrack = onPlayTrack,
                            onLoadMore = viewModel::loadMoreMusic,
                        )
                    }
                }
            }
        }
    }

    ExpandedFullScreenSearchBar(state = searchBarState, inputField = inputField) {
        val suggestions by viewModel.suggestions.collectAsStateWithLifecycle()
        val typed = viewModel.query.text.toString().trim()
        val entries = if (typed.isEmpty()) history else history.filter { it.contains(typed, ignoreCase = true) }
        // Past searches already listed aren't suggested again.
        val suggested = if (typed.isEmpty()) {
            emptyList()
        } else {
            val listed = entries.mapTo(HashSet()) { it.lowercase() }
            suggestions.filter { it.lowercase() !in listed }
        }
        SuggestionList(
            history = entries,
            suggestions = suggested,
            onSelect = { entry ->
                viewModel.query.setTextAndPlaceCursorAtEnd(entry)
                submit(entry)
            },
            // Puts it in the field to keep typing from, without searching yet.
            onFill = viewModel.query::setTextAndPlaceCursorAtEnd,
            onRemove = viewModel::removeFromHistory,
        )
    }
}

/** What the search results show, in switcher order. */
private enum class SearchSection(override val label: Int, override val icon: ImageVector) : PagerSection {
    VIDEOS(R.string.search_videos, Icons.Outlined.SmartDisplay),
    MUSIC(R.string.search_music, Icons.Outlined.MusicNote),
}

/** The bar's distance from the sides and the status bar, and from what is below it. */
private val BarEdgeMargin = 16.dp

/** The bar with its margin above, which is how far it slides away. */
private val BarHeight = BarEdgeMargin + SearchBarDefaults.InputFieldHeight

/** The room the floating search bar takes at the top, which the empty state starts below. */
private val BarAreaHeight = BarHeight + BarEdgeMargin

/** The room the bar and the section switcher take at the top, which the results start below. */
private val ResultsTop = BarHeight + SectionSwitcherAreaHeight

private const val CONTENT_TYPE_HISTORY = "history"
private const val CONTENT_TYPE_SUGGESTION = "suggestion"

/**
 * Past searches followed by YouTube's suggestions, as one segmented group. Tapping either searches
 * it. Past searches can be removed; suggestions can be put in the field to refine.
 */
@Composable
private fun SuggestionList(
    history: List<String>,
    suggestions: List<String>,
    onSelect: (String) -> Unit,
    onFill: (String) -> Unit,
    onRemove: (String) -> Unit,
) {
    val count = history.size + suggestions.size
    LazyColumn(
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier
            .fillMaxSize()
            // Keeps the last entries above the keyboard.
            .fitInside(WindowInsetsRulers.Ime.current),
    ) {
        itemsIndexed(history, key = { _, entry -> "h:$entry" }, contentType = { _, _ -> CONTENT_TYPE_HISTORY }) { index, entry ->
            SuggestionRow(
                text = entry,
                icon = Icons.Filled.History,
                shape = segmentedShape(index, count),
                onClick = { onSelect(entry) },
            ) {
                IconButton(onClick = { onRemove(entry) }, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.search_remove_from_history))
                }
            }
        }
        itemsIndexed(suggestions, key = { _, entry -> "s:$entry" }, contentType = { _, _ -> CONTENT_TYPE_SUGGESTION }) { index, entry ->
            SuggestionRow(
                text = entry,
                icon = Icons.Filled.Search,
                shape = segmentedShape(history.size + index, count),
                onClick = { onSelect(entry) },
            ) {
                IconButton(onClick = { onFill(entry) }, shapes = IconButtonDefaults.shapes()) {
                    Icon(
                        imageVector = Icons.Filled.NorthWest,
                        contentDescription = stringResource(R.string.search_fill),
                        // Points up toward the field, on the side the text starts.
                        modifier = if (LocalLayoutDirection.current == LayoutDirection.Rtl) {
                            Modifier.graphicsLayer { scaleX = -1f }
                        } else {
                            Modifier
                        },
                    )
                }
            }
        }
    }
}

/** A past search or a suggestion, with an icon button at the end. */
@Composable
private fun SuggestionRow(
    text: String,
    icon: ImageVector,
    shape: Shape,
    onClick: () -> Unit,
    action: @Composable () -> Unit,
) {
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
                imageVector = icon,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = text,
                style = MaterialTheme.typography.bodyLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 16.dp),
            )
            action()
        }
    }
}

/** How close to the end, in items, the next page starts loading. */
private const val LOAD_MORE_THRESHOLD = 5
private const val CONTENT_TYPE_VIDEO = "video"
private const val CONTENT_TYPE_SONG = "song"
private const val KEY_FOOTER = "footer"

/** One service's results: loading, an error, nothing found, or [list] once they are in. */
@Composable
private fun <T> Results(
    results: SearchResults<T>,
    fill: Modifier,
    onRetry: () -> Unit,
    list: @Composable (SearchResults.Loaded<T>) -> Unit,
) {
    when (results) {
        SearchResults.Idle, SearchResults.Loading -> Loading(fill)
        SearchResults.Error -> Message(text = stringResource(R.string.search_error), onRetry = onRetry, modifier = fill)
        is SearchResults.Loaded -> if (results.items.isEmpty()) {
            Message(text = stringResource(R.string.search_no_results), onRetry = null, modifier = fill)
        } else {
            list(results)
        }
    }
}

/**
 * How far, in pixels, the search bar is scrolled away over this list: as far as the list has
 * scrolled, up to [max]. Results rows are taller than the bar, so once the first one is gone, so
 * is the bar.
 */
private fun LazyListState.barOffset(max: Float): Float =
    if (firstVisibleItemIndex == 0) firstVisibleItemScrollOffset.toFloat().coerceAtMost(max) else max

/**
 * When the list stops with the bar partly scrolled away, scrolls on to show or hide it in full,
 * whichever is closer, as a collapsing top app bar settles.
 */
@Composable
private fun SnapBarEffect(listState: LazyListState, barPx: Float) {
    LaunchedEffect(listState, barPx) {
        snapshotFlow { listState.isScrollInProgress }
            .filter { scrolling -> !scrolling }
            .collect {
                val offset = listState.barOffset(barPx)
                if (offset > 0f && offset < barPx) {
                    listState.animateScrollBy(if (offset < barPx / 2) -offset else barPx - offset)
                }
            }
    }
}

/** Loads the next page once [listState] scrolls near the end of its [count] results. */
@Composable
private fun LoadMoreEffect(listState: LazyListState, count: Int, onLoadMore: () -> Unit) {
    val isNearEnd by remember(listState) {
        derivedStateOf {
            val layoutInfo = listState.layoutInfo
            val lastVisible = layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: return@derivedStateOf false
            lastVisible >= layoutInfo.totalItemsCount - 1 - LOAD_MORE_THRESHOLD
        }
    }
    // Keyed on the count too, so a page too short to fill the screen still pulls the next one.
    LaunchedEffect(isNearEnd, count) {
        if (isNearEnd) onLoadMore()
    }
}

/**
 * The songs as one segmented group, like the trending songs on Home. Scrolling near the end loads
 * the next page; a footer shows its progress or a retry button.
 */
@Composable
private fun MusicResultList(
    state: SearchResults.Loaded<MusicTrack>,
    listState: LazyListState,
    bottomPadding: Dp,
    onPlayTrack: (MusicTrack) -> Unit,
    onLoadMore: () -> Unit,
) {
    val tracks = state.items
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    LoadMoreEffect(listState, tracks.size, onLoadMore)
    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = ResultsTop, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(tracks, key = { _, track -> track.videoId }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, track ->
            TrackRow(
                track = track,
                shape = segmentedShape(index, tracks.size),
                onClick = { onPlayTrack(track) },
                onLongClick = { menuTrack = track },
            )
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
    menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
}

/**
 * The videos in a lazy list, which composes only the rows on screen. Scrolling near the end
 * loads the next page; a footer shows its progress or a retry button.
 */
@Composable
private fun VideoResultList(
    state: SearchResults.Loaded<YouTubeVideo>,
    listState: LazyListState,
    bottomPadding: Dp,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onLoadMore: () -> Unit,
) {
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    LoadMoreEffect(listState, state.items.size, onLoadMore)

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
        contentPadding = PaddingValues(top = ResultsTop, bottom = 8.dp + bottomPadding),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(state.items, key = YouTubeVideo::url, contentType = { CONTENT_TYPE_VIDEO }) { video ->
            ResultRow(
                video = video,
                details = details(video),
                liveBadge = liveBadge,
                onClick = { onOpenVideo(video) },
                onLongClick = { menuVideo = video },
            )
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
    menuVideo?.let { VideoMenu(it, onDismiss = { menuVideo = null }) }
}

/**
 * A thumbnail with the length or a live badge, next to the title, channel and view count. While
 * the video downloads, its progress shows over the thumbnail.
 *
 * @param onLongClick Opens what else can be done with the video.
 */
@Composable
private fun ResultRow(
    video: YouTubeVideo,
    details: String,
    liveBadge: String,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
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
            val progress = downloadProgress(video.videoId?.let(Downloads::videoKey))
            // Named in full, since the RowScope one doesn't apply inside the thumbnail's Box.
            androidx.compose.animation.AnimatedVisibility(visible = progress != null, enter = fadeIn(), exit = fadeOut()) {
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
