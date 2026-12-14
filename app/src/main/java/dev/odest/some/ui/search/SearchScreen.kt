package dev.odest.some.ui.search

import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fitInside
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.NorthWest
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.GraphicEq
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.SearchOff
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material3.Button
import androidx.compose.material3.ExpandedFullScreenSearchBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.SearchBarValue
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSearchBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import dev.odest.some.AppEntry
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.odest.some.ui.music.TrackMenu
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.util.lerp
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.VideoCard
import dev.odest.some.ui.components.VideoCardGap
import dev.odest.some.ui.components.VideoCardGridTitleLines
import dev.odest.some.ui.components.VideoCardMinWidth
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.rememberVideoDetails
import dev.odest.some.ui.components.LoadMoreFooter
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.SectionPager
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.TrackRow
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.share.YouTubeLink
import dev.odest.some.share.parseTypedYouTubeLink
import dev.odest.some.youtube.MusicArtistLink
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicSearchItem
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.home.LocalOpenArtist
import dev.odest.some.ui.home.LocalOpenVideoPlaylist
import androidx.compose.material.icons.outlined.Album
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.Podcasts
import dev.odest.some.youtube.SearchItem
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * The Search tab, built on the Material 3 search bar. Collapsed, the bar floats over the results;
 * tapping it expands it full screen over the search history, narrowed to entries containing what
 * is typed, and YouTube's suggestions for it. It opens expanded, with the keyboard up, while
 * nothing has been searched yet.
 *
 * Once something is searched, YouTube's videos, channels, and playlists and YouTube Music's songs show side by side in a
 * [SectionPager], under the bar and the section switcher. The bar scrolls away with the results
 * and only comes back once they are scrolled back to the top, like part of the page; the switcher
 * stays.
 *
 * A YouTube or YouTube Music link isn't searched; it opens right away.
 *
 * @param onOpenVideo Called when a video is tapped.
 * @param onPlayTrack Called when a song is tapped.
 * @param onOpenCollection Called when an album or playlist is tapped.
 * @param onOpenLink Called when a link to a video or song is entered instead of a search.
 * @param currentVideoId The YouTube Music song playing now, marked in the music results.
 * @param currentVideoUrl The YouTube video open in the player, marked in the music results too.
 * @param entry A widget's or shortcut's search: the bar expanded for a new search, or the recognition.
 * @param onEntryOpened Called once [entry] is open, so it doesn't open again.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SearchScreen(
    contentPadding: PaddingValues,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onOpenCollection: suspend (MusicCollection) -> Unit,
    onOpenLink: (YouTubeLink) -> Unit,
    currentVideoId: String? = null,
    currentVideoUrl: String? = null,
    entry: AppEntry? = null,
    onEntryOpened: () -> Unit = {},
    viewModel: SearchViewModel = viewModel(),
) {
    val videos by viewModel.videos.collectAsStateWithLifecycle()
    val music by viewModel.music.collectAsStateWithLifecycle()
    val history by viewModel.historyEntries.collectAsStateWithLifecycle()
    val searchBarState = rememberSearchBarState()
    val scope = rememberCoroutineScope()
    var recognizing by remember { mutableStateOf(false) }
    val context = LocalContext.current
    // Identifying music needs a microphone; the rest of the tab works without one.
    val canRecognize = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE) }
    val keyboard = LocalSoftwareKeyboardController.current

    // The expanded bar focuses its field itself, which brings up the keyboard.
    LaunchedEffect(Unit) {
        if (viewModel.videos.value == SearchResults.Idle) searchBarState.animateToExpanded()
    }

    val pagerState = rememberPagerState { SearchSection.entries.size }
    // Hoisted so the bar can follow them. A new search starts each list again from the top.
    val videoList = remember((videos as? SearchResults.Loaded)?.items?.firstOrNull()?.url) { LazyGridState() }
    val musicList = remember((music as? SearchResults.Loaded)?.items?.firstOrNull()?.key) { LazyListState() }
    val barPx = with(LocalDensity.current) { BarHeight.toPx() }
    SnapBarEffect(videoList, barPx) { videoList.barOffset(barPx) }
    SnapBarEffect(musicList, barPx) { musicList.barOffset(barPx) }

    val submit: (String) -> Unit = { text ->
        if (text.isNotBlank()) {
            val link = parseTypedYouTubeLink(text)
            if (link != null) onOpenLink(link) else viewModel.search(text)
            scope.launch { searchBarState.animateToCollapsed() }
        }
    }

    val openRecognition = {
        // The sheet would open under the keyboard of the expanded bar.
        keyboard?.hide()
        recognizing = true
    }

    LaunchedEffect(entry) {
        when (entry) {
            // A new search, as the bar's clear button starts one.
            AppEntry.SEARCH -> {
                recognizing = false
                viewModel.clear()
                searchBarState.animateToExpanded()
            }
            AppEntry.RECOGNIZE -> if (canRecognize) {
                searchBarState.animateToCollapsed()
                openRecognition()
            }
            AppEntry.PLAYER, AppEntry.LIBRARY, null -> return@LaunchedEffect
        }
        onEntryOpened()
    }

    // Shared by the collapsed and the expanded bar, as the search bar API expects.
    val inputField = @Composable {
        SearchBarDefaults.InputField(
            textFieldState = viewModel.query,
            searchBarState = searchBarState,
            onSearch = submit,
            placeholder = { Text(stringResource(R.string.search_hint)) },
            leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null) },
            trailingIcon = when {
                viewModel.query.text.isNotEmpty() -> {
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
                }
                // The page opens with the bar expanded, which has no button beside it as the collapsed
                // one does, so the way to a song is in the field until something is typed.
                canRecognize && searchBarState.targetValue == SearchBarValue.Expanded -> {
                    {
                        IconButton(onClick = openRecognition, shapes = IconButtonDefaults.shapes()) {
                            Icon(
                                Icons.Outlined.GraphicEq,
                                contentDescription = stringResource(R.string.recognition_button),
                            )
                        }
                    }
                }
                else -> null
            },
        )
    }

    val searchBar = @Composable { modifier: Modifier ->
        Row(
            horizontalArrangement = Arrangement.spacedBy(BarButtonGap),
            verticalAlignment = Alignment.CenterVertically,
            modifier = modifier
                .fillMaxWidth()
                // As far from the status bar as from the sides.
                .padding(start = BarEdgeMargin, top = BarEdgeMargin, end = BarEdgeMargin),
        ) {
            SearchBar(
                state = searchBarState,
                inputField = inputField,
                // Lifts it off the list scrolling underneath.
                shadowElevation = 6.dp,
                modifier = Modifier.weight(1f),
            )
            // Beside the bar rather than in it: typing a search and listening for a song are two things.
            if (canRecognize) {
                FilledTonalIconButton(
                    onClick = openRecognition,
                    shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier
                        .size(SearchBarDefaults.InputFieldHeight)
                        .shadow(6.dp, CircleShape),
                ) {
                    Icon(Icons.Outlined.GraphicEq, contentDescription = stringResource(R.string.recognition_button))
                }
            }
        }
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
                            // The mini player shows the video while one is open, so only it is marked.
                            currentVideoId = currentVideoId.takeIf { currentVideoUrl == null },
                            currentVideoUrl = currentVideoUrl,
                            onPlayTrack = onPlayTrack,
                            onOpenVideo = onOpenVideo,
                            onOpenCollection = { collection -> scope.launch { onOpenCollection(collection) } },
                        )
                    }
                }
            }
        }
    }

    if (recognizing) {
        RecognitionSheet(
            onPlay = { track ->
                onPlayTrack(track)
                // Out of the way of the player, which the expanded bar would cover.
                scope.launch { searchBarState.animateToCollapsed() }
            },
            onSearch = { text ->
                viewModel.query.setTextAndPlaceCursorAtEnd(text)
                submit(text)
            },
            onDismiss = { recognizing = false },
        )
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

/** Between the search bar and the button to its right. */
private val BarButtonGap = 8.dp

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
        horizontalAlignment = Alignment.CenterHorizontally,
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
                modifier = Modifier.widthIn(max = ListMaxWidth),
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
                modifier = Modifier.widthIn(max = ListMaxWidth),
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
    modifier: Modifier = Modifier,
    action: @Composable () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = modifier.fillMaxWidth(),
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
        SearchResults.Error -> Message(
            title = stringResource(R.string.search_error),
            message = stringResource(R.string.load_error_message),
            onRetry = onRetry,
            modifier = fill,
        )
        is SearchResults.Loaded -> if (results.items.isEmpty()) {
            Message(
                title = stringResource(R.string.search_no_results),
                message = stringResource(R.string.search_no_results_message),
                onRetry = null,
                modifier = fill,
            )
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
    barOffset(firstVisibleItemIndex, firstVisibleItemScrollOffset, max)

/** The same as for a list, for the grid of videos. */
private fun LazyGridState.barOffset(max: Float): Float =
    barOffset(firstVisibleItemIndex, firstVisibleItemScrollOffset, max)

private fun barOffset(firstVisibleIndex: Int, firstVisibleOffset: Int, max: Float): Float =
    if (firstVisibleIndex == 0) firstVisibleOffset.toFloat().coerceAtMost(max) else max

/**
 * When [state] stops with the bar partly scrolled away, by [offset], scrolls on to show or hide it
 * in full, whichever is closer, as a collapsing top app bar settles.
 */
@Composable
private fun SnapBarEffect(state: ScrollableState, barPx: Float, offset: () -> Float) {
    LaunchedEffect(state, barPx) {
        snapshotFlow { state.isScrollInProgress }
            .filter { scrolling -> !scrolling }
            .collect {
                val current = offset()
                if (current > 0f && current < barPx) {
                    state.animateScrollBy(if (current < barPx / 2) -current else barPx - current)
                }
            }
    }
}

/** The same as for a list, for the grid of videos. */
@Composable
private fun LoadMoreEffect(gridState: LazyGridState, count: Int, onLoadMore: () -> Unit) {
    LoadMoreEffect(gridState, count, onLoadMore) {
        gridState.layoutInfo.visibleItemsInfo.lastOrNull()?.index to gridState.layoutInfo.totalItemsCount
    }
}

/**
 * Loads the next page once the last item in view, of the total that [lastVisibleAndTotal] gives,
 * is near the end.
 */
@Composable
private fun LoadMoreEffect(
    state: ScrollableState,
    count: Int,
    onLoadMore: () -> Unit,
    lastVisibleAndTotal: () -> Pair<Int?, Int>,
) {
    val isNearEnd by remember(state) {
        derivedStateOf {
            val (lastVisible, total) = lastVisibleAndTotal()
            lastVisible != null && lastVisible >= total - 1 - LOAD_MORE_THRESHOLD
        }
    }
    // Keyed on the count too, so a page too short to fill the screen still pulls the next one.
    LaunchedEffect(isNearEnd, count) {
        if (isNearEnd) onLoadMore()
    }
}

/** The video the player opens for a YouTube Music video or podcast episode, which is a YouTube video. */
private fun MusicSearchItem.Video.toVideo() = YouTubeVideo(
    url = "https://www.youtube.com/watch?v=$videoId",
    title = title,
    channelName = null,
    channelAvatarUrl = null,
    thumbnailUrl = thumbnailUrl,
    isLive = false,
    durationSeconds = durationSeconds,
    viewCount = null,
    uploaded = null,
)

/**
 * What YouTube Music finds, as one segmented group in its order: songs play, videos and podcast
 * episodes open in the video player, and albums, playlists, artists, and podcast shows open their
 * pages. It comes whole, so there is no next page.
 */
@Composable
private fun MusicResultList(
    state: SearchResults.Loaded<MusicSearchItem>,
    listState: LazyListState,
    bottomPadding: Dp,
    currentVideoId: String?,
    currentVideoUrl: String?,
    onPlayTrack: (MusicTrack) -> Unit,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenCollection: (MusicCollection) -> Unit,
) {
    val items = state.items
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    val openArtist = LocalOpenArtist.current
    val openPlaylist = LocalOpenVideoPlaylist.current
    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = ResultsTop, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        // The whole width scrolls, even beside the rows.
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(items, key = { _, item -> item.key }, contentType = { _, item -> item::class }) { index, item ->
            val shape = segmentedShape(index, items.size)
            val modifier = Modifier.widthIn(max = ListMaxWidth)
            when (item) {
                is MusicSearchItem.Song -> TrackRow(
                    track = item.track,
                    shape = shape,
                    onClick = { onPlayTrack(item.track) },
                    onLongClick = { menuTrack = item.track },
                    modifier = modifier,
                    isCurrent = item.track.videoId == currentVideoId,
                )
                is MusicSearchItem.Video -> MusicResultRow(
                    title = item.title,
                    subtitle = item.subtitle,
                    thumbnailUrl = item.thumbnailUrl,
                    coverShape = coverShape(item.videoId.hashCode().toLong()),
                    icon = Icons.Outlined.SmartDisplay,
                    shape = shape,
                    onClick = { onOpenVideo(item.toVideo()) },
                    modifier = modifier,
                    durationSeconds = item.durationSeconds,
                    isCurrent = item.toVideo().url == currentVideoUrl,
                )
                is MusicSearchItem.Collection -> MusicResultRow(
                    title = item.collection.title,
                    subtitle = item.collection.subtitle,
                    thumbnailUrl = item.collection.thumbnailUrl,
                    coverShape = coverShape(item.collection.playlistId.hashCode().toLong()),
                    icon = Icons.Outlined.Album,
                    shape = shape,
                    onClick = { onOpenCollection(item.collection) },
                    modifier = modifier,
                )
                is MusicSearchItem.Artist -> MusicResultRow(
                    title = item.artist.name,
                    subtitle = item.artist.subtitle,
                    thumbnailUrl = item.artist.thumbnailUrl,
                    coverShape = avatarShape(item.artist.name, item.artist.browseId),
                    icon = Icons.Outlined.Person,
                    shape = shape,
                    onClick = { openArtist(MusicArtistLink(item.artist.browseId, item.artist.name)) },
                    modifier = modifier,
                )
                is MusicSearchItem.Podcast -> MusicResultRow(
                    title = item.title,
                    subtitle = item.subtitle,
                    thumbnailUrl = item.thumbnailUrl,
                    coverShape = coverShape(item.playlistId.hashCode().toLong()),
                    icon = Icons.Outlined.Podcasts,
                    shape = shape,
                    onClick = { openPlaylist("https://www.youtube.com/playlist?list=${item.playlistId}") },
                    modifier = modifier,
                )
            }
        }
    }
    menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
}

/**
 * The videos, channels, and playlists, mixed in YouTube's order, in a lazy grid, which composes
 * only the cards on screen, with the same columns as the videos on Home. Scrolling near the end
 * loads the next page; a footer shows its progress or a retry button.
 */
@Composable
private fun VideoResultList(
    state: SearchResults.Loaded<SearchItem>,
    listState: LazyGridState,
    bottomPadding: Dp,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onLoadMore: () -> Unit,
) {
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    LoadMoreEffect(listState, state.items.size, onLoadMore)

    val details = rememberVideoDetails()
    val liveBadge = stringResource(R.string.live_badge)

    LazyVerticalGrid(
        columns = GridCells.Adaptive(VideoCardMinWidth),
        state = listState,
        contentPadding = PaddingValues(start = 16.dp, top = ResultsTop, end = 16.dp, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(VideoCardGap),
        horizontalArrangement = Arrangement.spacedBy(VideoCardGap),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(state.items, key = SearchItem::url, contentType = { it::class }) { item ->
            when (item) {
                is SearchItem.Video -> VideoCard(
                    video = item.video,
                    details = details(item.video),
                    liveBadge = liveBadge,
                    onClick = { onOpenVideo(item.video) },
                    onLongClick = { menuVideo = item.video },
                    titleMinLines = VideoCardGridTitleLines,
                )
                is SearchItem.Channel -> ChannelCard(item)
                is SearchItem.Playlist -> PlaylistCard(item, liveBadge, titleMinLines = VideoCardGridTitleLines)
            }
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER, span = { GridItemSpan(maxLineSpan) }) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
    menuVideo?.let { VideoMenu(it, onDismiss = { menuVideo = null }) }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Loading(modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        LoadingIndicator()
    }
}

/** A search that found nothing or failed, in the Search tab's empty state shape, with a retry button if [onRetry] is given. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Message(title: String, message: String, onRetry: (() -> Unit)?, modifier: Modifier) {
    EmptyState(
        icon = Icons.Outlined.SearchOff,
        shape = MaterialShapes.SoftBurst,
        title = title,
        message = message,
        modifier = modifier,
        action = onRetry?.let { retry ->
            {
                Button(onClick = retry) {
                    Text(stringResource(R.string.retry))
                }
            }
        },
    )
}
