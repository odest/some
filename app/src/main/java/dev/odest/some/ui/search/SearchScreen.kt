package dev.odest.some.ui.search

import android.content.pm.PackageManager
import androidx.activity.compose.BackHandler
import dev.odest.some.ui.library.ClearSelectionOnChange
import dev.odest.some.ui.library.KeptSelection
import dev.odest.some.ui.library.TrackSelectionToolbar
import dev.odest.some.ui.library.YouTubeVideoSelectionToolbar
import dev.odest.some.ui.library.rememberKeptSelection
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
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.itemsIndexed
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
import androidx.compose.material3.SearchBarScrollState
import androidx.compose.runtime.Stable
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.unit.Density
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
import dev.odest.some.ui.components.rememberGridTitleLines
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
import dev.odest.some.youtube.MusicSearchSection
import dev.odest.some.youtube.MusicTrack
import androidx.compose.foundation.layout.Column
import dev.odest.some.ui.home.ArtistShelf
import dev.odest.some.ui.home.CollectionShelf
import dev.odest.some.ui.home.FilterChipRow
import dev.odest.some.ui.home.ArtistGridItem
import dev.odest.some.ui.home.ArtistGridMinWidth
import dev.odest.some.ui.home.CollectionGridItem
import dev.odest.some.ui.home.CollectionGridMinWidth
import dev.odest.some.ui.home.fullBleed
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.FloatingControlElevation
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.IconRowHorizontalPadding
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.home.ShelfHeader
import dev.odest.some.ui.home.ShowAllButton
import dev.odest.some.ui.home.VideoShelf
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.home.LocalOpenArtist
import dev.odest.some.ui.home.LocalOpenVideoPlaylist
import dev.odest.some.ui.home.MenuCollection
import androidx.compose.material.icons.outlined.Album
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.Podcasts
import dev.odest.some.youtube.SearchItem
import dev.odest.some.youtube.SearchKind
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.coroutineScope
import androidx.compose.animation.core.animate
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * The Search tab, built on the Material 3 search bar. Collapsed, the bar floats over the results;
 * tapping it expands it full screen over the search history, narrowed to entries containing what
 * is typed, and YouTube's suggestions for it. It opens expanded, with the keyboard up, while
 * nothing has been searched yet.
 *
 * Once something is searched, YouTube's videos, channels, and playlists and YouTube Music's songs show side by side in a
 * [SectionPager], under the bar and the section switcher. The bar slides away as the results
 * scroll down and comes back as soon as they scroll up, wherever they are; the switcher stays.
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
 * @param reselected Emits when the tab is tapped while showing. Results scrolled down go back to
 *   the top with the bar in view; at the top, the bar expands for a new search.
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
    reselected: Flow<Unit> = emptyFlow(),
    viewModel: SearchViewModel = viewModel(),
) {
    val videos by viewModel.videos.collectAsStateWithLifecycle()
    val videoFilter by viewModel.videoFilter.collectAsStateWithLifecycle()
    val filteredVideos by viewModel.filteredVideos.collectAsStateWithLifecycle()
    val music by viewModel.music.collectAsStateWithLifecycle()
    val musicFilter by viewModel.musicFilter.collectAsStateWithLifecycle()
    val filteredMusic by viewModel.filteredMusic.collectAsStateWithLifecycle()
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
    // A new search starts each list again from the top.
    val videoList = remember((videos as? SearchResults.Loaded)?.items?.firstOrNull()?.url) { LazyGridState() }
    val musicList = remember((music as? SearchResults.Loaded)?.items?.firstOrNull()?.key) { LazyListState() }
    // So does a new filter.
    val filteredVideoGrid = remember(videoFilter, (filteredVideos as? SearchResults.Loaded)?.items?.firstOrNull()?.url) {
        LazyGridState()
    }
    val filteredMusicGrid = remember(musicFilter, (filteredMusic as? SearchResults.Loaded)?.items?.firstOrNull()?.key) {
        LazyGridState()
    }

    // Material's own: the bar slides away as the results scroll down and comes back as soon as
    // they scroll up, wherever they are. One for both pages, so it stays put when swiping across.
    val barScroll = SearchBarDefaults.enterAlwaysSearchBarScrollBehavior()
    val density = LocalDensity.current
    val bottomPadding = contentPadding.calculateBottomPadding()
    val videoPadding = remember(barScroll, density, bottomPadding) {
        ResultsPadding(barScroll.scrollState, density, horizontal = EdgePadding, bottom = EdgePadding + bottomPadding)
    }
    val musicPadding = remember(barScroll, density, bottomPadding) {
        ResultsPadding(barScroll.scrollState, density, horizontal = 0.dp, bottom = EdgePadding + bottomPadding)
    }

    // A second tap on the tab: back to the top first, then a new search.
    LaunchedEffect(reselected, videoList, filteredVideoGrid, musicList, filteredMusicGrid) {
        reselected.collect {
            if (searchBarState.currentValue == SearchBarValue.Expanded) return@collect
            val isMusic = SearchSection.entries[pagerState.currentPage] == SearchSection.MUSIC
            val isFiltered = if (isMusic) viewModel.musicFilter.value != null else viewModel.videoFilter.value != null
            val shown = when {
                isMusic && isFiltered -> viewModel.filteredMusic.value
                isMusic -> viewModel.music.value
                isFiltered -> viewModel.filteredVideos.value
                else -> viewModel.videos.value
            }
            val atTop = when {
                isMusic && isFiltered -> filteredMusicGrid.firstVisibleItemIndex == 0 && filteredMusicGrid.firstVisibleItemScrollOffset == 0
                isMusic -> musicList.firstVisibleItemIndex == 0 && musicList.firstVisibleItemScrollOffset == 0
                isFiltered -> filteredVideoGrid.firstVisibleItemIndex == 0 && filteredVideoGrid.firstVisibleItemScrollOffset == 0
                else -> videoList.firstVisibleItemIndex == 0 && videoList.firstVisibleItemScrollOffset == 0
            }
            val scrollState = barScroll.scrollState
            if (shown !is SearchResults.Loaded || (atTop && scrollState.scrollOffset == 0f)) {
                searchBarState.animateToExpanded()
            } else {
                coroutineScope {
                    launch { animate(scrollState.scrollOffset, 0f) { value, _ -> scrollState.scrollOffset = value } }
                    when {
                        isMusic && isFiltered -> filteredMusicGrid.animateScrollToItem(0)
                        isMusic -> musicList.animateScrollToItem(0)
                        isFiltered -> filteredVideoGrid.animateScrollToItem(0)
                        else -> videoList.animateScrollToItem(0)
                    }
                }
            }
        }
    }

    // A chip: the results of that kind start from the top, with the bar in view.
    val filterVideos: (SearchKind?) -> Unit = { kind ->
        viewModel.filterVideos(kind)
        barScroll.scrollState.scrollOffset = 0f
    }

    // A chip or a section's arrow: the same for music.
    val filterMusic: (MusicSearchSection.Kind?) -> Unit = { kind ->
        viewModel.filterMusic(kind)
        barScroll.scrollState.scrollOffset = 0f
    }

    val submit: (String) -> Unit = { text ->
        if (text.isNotBlank()) {
            val link = parseTypedYouTubeLink(text)
            if (link != null) {
                onOpenLink(link)
            } else {
                viewModel.search(text)
                // New results start from the top, with the bar in view.
                barScroll.scrollState.scrollOffset = 0f
            }
            scope.launch { searchBarState.animateToCollapsed() }
        }
    }

    // Results of one kind can be selected: YouTube's videos, and YouTube Music's songs or its
    // videos, each with its own selection, which a new search or filter ends. A live stream still
    // on stays out, having no file to download and being gone once it ends.
    val videoSelection = rememberKeptSelection(KEY_VIDEO_SELECTION)
    val musicSelection = rememberKeptSelection(KEY_MUSIC_SELECTION)
    val loadedVideos = (filteredVideos as? SearchResults.Loaded)?.takeIf { videoFilter == SearchKind.VIDEOS }
    val loadedMusic = (filteredMusic as? SearchResults.Loaded)
        ?.takeIf { musicFilter == MusicSearchSection.Kind.SONGS || musicFilter == MusicSearchSection.Kind.VIDEOS }
    ClearSelectionOnChange(videoSelection, "$videoFilter ${(filteredVideos as? SearchResults.Loaded)?.items?.firstOrNull()?.url}")
    ClearSelectionOnChange(musicSelection, "$musicFilter ${(filteredMusic as? SearchResults.Loaded)?.items?.firstOrNull()?.key}")
    val selectableVideos = remember(loadedVideos) {
        loadedVideos?.items.orEmpty().filterIsInstance<SearchItem.Video>().map { it.video }.filter { !it.isLive }
    }
    val selectableTracks = remember(loadedMusic) { loadedMusic?.items.orEmpty().filterIsInstance<MusicSearchItem.Song>().map { it.track } }
    val selectableMusicVideos = remember(loadedMusic) {
        loadedMusic?.items.orEmpty().filterIsInstance<MusicSearchItem.Video>().map { it.toVideo() }
    }
    BackHandler(enabled = videoSelection.active || musicSelection.active) {
        videoSelection.clear()
        musicSelection.clear()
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
                .padding(start = EdgePadding, top = EdgePadding, end = EdgePadding),
        ) {
            SearchBar(
                state = searchBarState,
                inputField = inputField,
                // Lifts it off the list scrolling underneath.
                shadowElevation = FloatingControlElevation,
                modifier = Modifier.weight(1f),
            )
            // Beside the bar rather than in it: typing a search and listening for a song are two things.
            if (canRecognize) {
                FilledTonalIconButton(
                    onClick = openRecognition,
                    shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier
                        .size(SearchBarDefaults.InputFieldHeight)
                        .shadow(FloatingControlElevation, CircleShape),
                ) {
                    Icon(Icons.Outlined.GraphicEq, contentDescription = stringResource(R.string.recognition_button))
                }
            }
        }
    }

    // The padding goes inside the lists, so they scroll under what floats over them: the search
    // bar and the section switcher at the top, and the mini player at the bottom.
    val layoutDirection = LocalLayoutDirection.current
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
            val musicPage = SearchSection.entries[pagerState.currentPage] == SearchSection.MUSIC
            SectionPager(
                sections = SearchSection.entries,
                state = pagerState,
                contextualToolbar = when {
                    !musicPage && videoSelection.active -> {
                        { YouTubeVideoSelectionToolbar(videoSelection, selectableVideos, partial = loadedVideos?.hasMore == true) }
                    }
                    musicPage && musicSelection.active -> {
                        {
                            val partial = loadedMusic?.hasMore == true
                            if (musicFilter == MusicSearchSection.Kind.SONGS) {
                                TrackSelectionToolbar(musicSelection, collection = null, tracks = selectableTracks, partial = partial)
                            } else {
                                YouTubeVideoSelectionToolbar(musicSelection, selectableMusicVideos, partial = partial)
                            }
                        }
                    }
                    else -> null
                },
                // As the bar slides away, it gives up its height, and the switcher moves up with it.
                header = { searchBar(Modifier.then(barScroll.searchBarScrollBehaviorModifier)) },
                modifier = Modifier
                    .fillMaxSize()
                    // The screen starts below the status bar; the bar must vanish at that edge
                    // rather than slide on behind the status bar, where it would still show.
                    .clipToBounds()
                    .nestedScroll(barScroll.nestedScrollConnection),
            ) { page ->
                val fill = Modifier
                    .fillMaxSize()
                    .padding(top = ResultsTop, bottom = bottomPadding)
                when (SearchSection.entries[page]) {
                    SearchSection.VIDEOS -> {
                        val chips = @Composable { modifier: Modifier ->
                            VideoFilterChips(selected = videoFilter, onSelect = filterVideos, modifier = modifier)
                        }
                        if (videoFilter == null) {
                            Results(videos, fill, onRetry = viewModel::retryVideos) { state ->
                                VideoResultList(
                                    state = state,
                                    listState = videoList,
                                    contentPadding = videoPadding,
                                    chips = chips,
                                    onOpenVideo = onOpenVideo,
                                    onLoadMore = viewModel::loadMoreVideos,
                                )
                            }
                        } else {
                            val results = filteredVideos
                            if (results is SearchResults.Loaded && results.items.isNotEmpty()) {
                                VideoResultList(
                                    state = results,
                                    listState = filteredVideoGrid,
                                    contentPadding = videoPadding,
                                    chips = chips,
                                    onOpenVideo = onOpenVideo,
                                    onLoadMore = viewModel::loadMoreFilteredVideos,
                                    filtered = true,
                                    selection = videoSelection.takeIf { videoFilter == SearchKind.VIDEOS },
                                )
                            } else {
                                // The chips stay while the results load, fail, or find nothing,
                                // so another kind is still a tap away.
                                Column(Modifier.fillMaxSize().padding(top = ResultsTop, bottom = bottomPadding)) {
                                    chips(Modifier.fillMaxWidth())
                                    Results(results, Modifier.fillMaxWidth().weight(1f), onRetry = viewModel::retryFilteredVideos) {}
                                }
                            }
                        }
                    }
                    SearchSection.MUSIC -> {
                        val open = rememberOpenMusicItem(
                            onPlayTrack = onPlayTrack,
                            onOpenVideo = onOpenVideo,
                            onOpenCollection = { collection -> scope.launch { onOpenCollection(collection) } },
                        )
                        // The mini player shows the video while one is open, so only it is marked.
                        val isCurrent = isCurrentMusicItem(currentVideoId.takeIf { currentVideoUrl == null }, currentVideoUrl)
                        val chips = @Composable { modifier: Modifier ->
                            MusicFilterChips(selected = musicFilter, onSelect = filterMusic, modifier = modifier)
                        }
                        val kind = musicFilter
                        if (kind == null) {
                            Results(music, fill, onRetry = viewModel::retryMusic) { state ->
                                MusicResultList(
                                    state = state,
                                    listState = musicList,
                                    contentPadding = musicPadding,
                                    chips = chips,
                                    isCurrent = isCurrent,
                                    onOpen = open,
                                    onShowAll = filterMusic,
                                )
                            }
                        } else {
                            val results = filteredMusic
                            if (results is SearchResults.Loaded && results.items.isNotEmpty()) {
                                FilteredMusicList(
                                    kind = kind,
                                    state = results,
                                    gridState = filteredMusicGrid,
                                    contentPadding = videoPadding,
                                    chips = chips,
                                    isCurrent = isCurrent,
                                    onOpen = open,
                                    onLoadMore = viewModel::loadMoreFilteredMusic,
                                    selection = musicSelection,
                                )
                            } else {
                                // The chips stay while the results load, fail, or find nothing,
                                // so another kind is still a tap away.
                                Column(Modifier.fillMaxSize().padding(top = ResultsTop, bottom = bottomPadding)) {
                                    chips(Modifier.fillMaxWidth())
                                    Results(results, Modifier.fillMaxWidth().weight(1f), onRetry = viewModel::retryFilteredMusic) {}
                                }
                            }
                        }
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

/** Between the search bar and the button to its right. */
private val BarButtonGap = ItemGap

/** The bar with its margin above, which is how far it slides away. */
private val BarHeight = EdgePadding + SearchBarDefaults.InputFieldHeight

/** The room the floating search bar takes at the top, which the empty state starts below. */
private val BarAreaHeight = BarHeight + EdgePadding

/** The room the bar and the section switcher take at the top, which the results start below. */
private val ResultsTop = BarHeight + SectionSwitcherAreaHeight

private const val CONTENT_TYPE_HISTORY = "history"
private const val KEY_VIDEO_SELECTION = "search-videos"
private const val KEY_MUSIC_SELECTION = "search-music"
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
        contentPadding = PaddingValues(EdgePadding),
        verticalArrangement = Arrangement.spacedBy(SegmentGap),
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

/** Around a suggestion's icon button, which lines its icon up 16 dp from the row's end. */
private val SuggestionActionInset = 4.dp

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
            // The icon button's touch target fills the row's height and end, so it adds no padding.
            modifier = Modifier.padding(start = IconRowHorizontalPadding, end = SuggestionActionInset, top = SuggestionActionInset, bottom = SuggestionActionInset),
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
                    .padding(horizontal = RowLeadingGap),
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
 * A results list's padding: at the top, [ResultsTop] less however far the search bar has slid
 * away, as a Scaffold's padding follows its top bar, so the results move with the bar instead of
 * leaving a gap below the switcher. The top is read while the list measures, so the list follows
 * the bar every frame without recomposing.
 */
@Stable
private class ResultsPadding(
    private val barScroll: SearchBarScrollState,
    private val density: Density,
    private val horizontal: Dp,
    private val bottom: Dp,
) : PaddingValues {
    override fun calculateTopPadding(): Dp = ResultsTop + with(density) { barScroll.scrollOffset.toDp() }
    override fun calculateBottomPadding(): Dp = bottom
    override fun calculateLeftPadding(layoutDirection: LayoutDirection): Dp = horizontal
    override fun calculateRightPadding(layoutDirection: LayoutDirection): Dp = horizontal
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

/** A run reading like "3:45" or "1:02:03". */
private val DurationRun = Regex("^\\d+(:\\d{2})+$")

/**
 * A video's line as YouTube Music words it, such as "Artist • 1.2M views • 3:45", without the
 * length, which a card shows on its thumbnail.
 */
private fun String.withoutDuration(): String =
    split(" • ").filterNot { DurationRun.matches(it.trim()) }.joinToString(" • ")

/**
 * Below the filter chips, as below the mood chips on Home: with the space a section header keeps
 * above its title, the title shows about 18 dp below them.
 */
private val FiltersGap = 8.dp

/** The music results' filters, in YouTube Music's order; null is all of them. */
private val MusicFilters = listOf(
    null,
    MusicSearchSection.Kind.SONGS,
    MusicSearchSection.Kind.VIDEOS,
    MusicSearchSection.Kind.ALBUMS,
    MusicSearchSection.Kind.PLAYLISTS,
    MusicSearchSection.Kind.ARTISTS,
    MusicSearchSection.Kind.PODCASTS,
)
private const val KEY_FILTER_ALL = "all"

/** Below the chips' touch target, above the first result of one kind. */
private val FilteredResultsGap = 8.dp

private const val KEY_FILTERS = "filters"

/**
 * Opens a music result as a tap in the app would: songs play, videos and podcast episodes open
 * in the video player, and albums, playlists, artists, and podcast shows open their pages.
 */
@Composable
private fun rememberOpenMusicItem(
    onPlayTrack: (MusicTrack) -> Unit,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenCollection: (MusicCollection) -> Unit,
): (MusicSearchItem) -> Unit {
    val openArtist = LocalOpenArtist.current
    val openPlaylist = LocalOpenVideoPlaylist.current
    return { item ->
        when (item) {
            is MusicSearchItem.Song -> onPlayTrack(item.track)
            is MusicSearchItem.Video -> onOpenVideo(item.toVideo())
            is MusicSearchItem.Collection -> onOpenCollection(item.collection)
            is MusicSearchItem.Artist -> openArtist(MusicArtistLink(item.artist.browseId, item.artist.name))
            is MusicSearchItem.Podcast -> openPlaylist(item.playlistUrl)
        }
    }
}

/** A podcast is a YouTube playlist, opened and saved as one. */
private val MusicSearchItem.Podcast.playlistUrl get() = "https://www.youtube.com/playlist?list=$playlistId"

/** The podcast's long-press menu, as a YouTube playlist's with its square cover. */
private fun MusicSearchItem.Podcast.menu() = MenuCollection.Video(
    url = playlistUrl,
    title = title,
    channelName = subtitle,
    channelUrl = null,
    thumbnailUrl = thumbnailUrl,
    squareThumbnail = true,
)

/** Whether a music result is the song or video playing now. */
private fun isCurrentMusicItem(currentVideoId: String?, currentVideoUrl: String?): (MusicSearchItem) -> Boolean = { item ->
    when (item) {
        is MusicSearchItem.Song -> item.track.videoId == currentVideoId
        is MusicSearchItem.Video -> item.toVideo().url == currentVideoUrl
        else -> false
    }
}

/**
 * What YouTube Music finds, grouped by kind, each group under its title, as the shelves on Home
 * are. Filter chips above them name the kinds. The best match leads its own group, above what it
 * brings along. Artists, albums and playlists, podcast shows, and videos scroll sideways as on
 * Home; songs are rows of a segmented group. Each group but the best match has an arrow to all
 * the results of its kind, as its chip does. It comes whole, so there is no next page.
 */
@Composable
private fun MusicResultList(
    state: SearchResults.Loaded<MusicSearchSection>,
    listState: LazyListState,
    contentPadding: PaddingValues,
    chips: @Composable (Modifier) -> Unit,
    isCurrent: (MusicSearchItem) -> Boolean,
    onOpen: (MusicSearchItem) -> Unit,
    onShowAll: (MusicSearchSection.Kind) -> Unit,
) {
    var menuItem by remember { mutableStateOf<MusicSearchItem?>(null) }
    LazyColumn(
        state = listState,
        contentPadding = contentPadding,
        horizontalAlignment = Alignment.CenterHorizontally,
        // The whole width scrolls, even beside the sections.
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(state.items, key = { _, section -> section.key }) { index, section ->
            // Shelves that scroll sideways reach the screen's edges on a phone and keep their
            // 16 dp inside; on a wide window they keep to the rows' column, as on an artist's page.
            Column(
                Modifier
                    .padding(top = if (index > 0) GroupGap else 0.dp)
                    .widthIn(max = ListMaxWidth + EdgePadding * 2)
                    .fillMaxWidth(),
            ) {
                // In the first section's item, so they scroll away with the results.
                if (index == 0) {
                    chips(Modifier.padding(bottom = FiltersGap))
                }
                MusicResultSection(
                    section = section,
                    isCurrent = isCurrent,
                    onOpen = onOpen,
                    onLongClick = { menuItem = it },
                    onShowAll = onShowAll,
                )
            }
        }
    }
    menuItem?.let { MusicItemMenu(it, onDismiss = { menuItem = null }) }
}

/**
 * What can be done with a song or a video besides playing it, in the menu its row opens.
 *
 * @param onSelect Starts selecting the results from this one, or null where they can't be selected.
 */
@Composable
private fun MusicItemMenu(item: MusicSearchItem, onDismiss: () -> Unit, onSelect: (() -> Unit)? = null) {
    when (item) {
        is MusicSearchItem.Song -> TrackMenu(item.track, onDismiss, onSelect = onSelect)
        is MusicSearchItem.Video -> VideoMenu(item.toVideo(), onDismiss, onSelect = onSelect)
        else -> Unit
    }
}

/** The ID a song or a video of the music results is selected by, as its toolbar takes it, or null for other kinds. */
private val MusicSearchItem.selectionId: String?
    get() = when (this) {
        is MusicSearchItem.Song -> track.videoId
        is MusicSearchItem.Video -> toVideo().url
        else -> null
    }

/**
 * "All" and a chip for each kind of music result, as YouTube Music's search has them. Picking a
 * kind searches for it alone; "All" goes back to the sections.
 */
@Composable
private fun MusicFilterChips(
    selected: MusicSearchSection.Kind?,
    onSelect: (MusicSearchSection.Kind?) -> Unit,
    modifier: Modifier = Modifier,
) {
    FilterChipRow(
        items = MusicFilters,
        selected = selected,
        key = { it?.name ?: KEY_FILTER_ALL },
        label = { stringResource(it?.title ?: R.string.search_music_all) },
        onSelect = onSelect,
        modifier = modifier,
    )
}

/**
 * The results of one [kind], loading more near the end, under the chips. Songs are rows of a
 * segmented group in the rows' column; videos are cards, and albums, playlists, podcasts, and
 * artists are covers, in grids that fill the width with as many columns as fit.
 */
@Composable
private fun FilteredMusicList(
    kind: MusicSearchSection.Kind,
    state: SearchResults.Loaded<MusicSearchItem>,
    gridState: LazyGridState,
    contentPadding: PaddingValues,
    chips: @Composable (Modifier) -> Unit,
    isCurrent: (MusicSearchItem) -> Boolean,
    onOpen: (MusicSearchItem) -> Unit,
    onLoadMore: () -> Unit,
    selection: KeptSelection? = null,
) {
    var menuItem by remember { mutableStateOf<MusicSearchItem?>(null) }
    // Songs and videos can be selected; the other kinds open their pages.
    val canSelect = selection != null && (kind == MusicSearchSection.Kind.SONGS || kind == MusicSearchSection.Kind.VIDEOS)
    val selecting = canSelect && selection.active
    LoadMoreEffect(gridState, state.items.size, onLoadMore)
    val titleLines = rememberGridTitleLines(gridState)
    val isRows = kind == MusicSearchSection.Kind.SONGS
    val gap = when (kind) {
        MusicSearchSection.Kind.SONGS -> SegmentGap
        MusicSearchSection.Kind.VIDEOS -> VideoCardGap
        else -> ItemGap
    }
    val columns = when (kind) {
        MusicSearchSection.Kind.SONGS -> GridCells.Fixed(1)
        MusicSearchSection.Kind.VIDEOS -> GridCells.Adaptive(VideoCardMinWidth)
        MusicSearchSection.Kind.ARTISTS -> GridCells.Adaptive(ArtistGridMinWidth)
        else -> GridCells.Adaptive(CollectionGridMinWidth)
    }
    LazyVerticalGrid(
        columns = columns,
        state = gridState,
        contentPadding = contentPadding,
        verticalArrangement = Arrangement.spacedBy(gap),
        horizontalArrangement = Arrangement.spacedBy(gap),
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = KEY_FILTERS, contentType = KEY_FILTERS, span = { GridItemSpan(maxLineSpan) }) {
            // To the screen's edges, as on the sections, keeping their 16 dp inside; above rows,
            // in the rows' column on a wide window.
            Box(
                Modifier
                    .fullBleed(EdgePadding)
                    .padding(bottom = (FilteredResultsGap - gap).coerceAtLeast(0.dp)),
                contentAlignment = Alignment.TopCenter,
            ) {
                chips(
                    Modifier
                        .then(if (isRows) Modifier.widthIn(max = ListMaxWidth + EdgePadding * 2) else Modifier)
                        .fillMaxWidth(),
                )
            }
        }
        itemsIndexed(state.items, key = { _, item -> item.key }, contentType = { _, item -> item::class }) { index, item ->
            val checked = canSelect && item.selectionId in selection.ids
            val toggle = { item.selectionId?.let { selection?.toggle(it) }; Unit }
            val click = if (selecting) toggle else ({ onOpen(item) })
            val longClick = if (selecting) toggle else ({ menuItem = item })
            when (item) {
                is MusicSearchItem.Song -> Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                    TrackRow(
                        track = item.track,
                        shape = segmentedShape(index, state.items.size),
                        onClick = click,
                        onLongClick = longClick,
                        isCurrent = isCurrent(item),
                        modifier = Modifier.widthIn(max = ListMaxWidth),
                        checked = checked,
                    )
                }
                is MusicSearchItem.Video -> VideoCard(
                    title = item.title,
                    channelName = null,
                    channelAvatarUrl = null,
                    thumbnail = item.thumbnailUrl,
                    isLive = false,
                    durationSeconds = item.durationSeconds,
                    details = item.subtitle?.withoutDuration().orEmpty(),
                    downloadKeys = emptyList(),
                    onClick = click,
                    onLongClick = longClick,
                    titleMinLines = titleLines,
                    checked = checked,
                )
                is MusicSearchItem.Collection -> CollectionGridItem(
                    thumbnailUrl = item.collection.thumbnailUrl,
                    title = item.collection.title,
                    subtitle = item.collection.subtitle,
                    menu = MenuCollection.Music(item.collection),
                    onClick = { onOpen(item) },
                )
                is MusicSearchItem.Podcast -> CollectionGridItem(
                    thumbnailUrl = item.thumbnailUrl,
                    title = item.title,
                    subtitle = item.subtitle,
                    menu = item.menu(),
                    onClick = { onOpen(item) },
                )
                is MusicSearchItem.Artist -> ArtistGridItem(item.artist, onClick = { onOpen(item) })
            }
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER, span = { GridItemSpan(maxLineSpan) }) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
    menuItem?.let { item ->
        val id = item.selectionId
        MusicItemMenu(
            item,
            onDismiss = { menuItem = null },
            onSelect = if (canSelect && id != null) ({ selection.toggle(id) }) else null,
        )
    }
}

/**
 * One section of the music results under its title: the best match and the songs as rows, the
 * rest as shelves scrolling sideways, as on Home.
 */
@Composable
private fun MusicResultSection(
    section: MusicSearchSection,
    isCurrent: (MusicSearchItem) -> Boolean,
    onOpen: (MusicSearchItem) -> Unit,
    onLongClick: (MusicSearchItem) -> Unit,
    onShowAll: (MusicSearchSection.Kind) -> Unit,
) {
    val title = stringResource(section.kind.title)
    val items = section.items
    // The best match is one result, not a kind of them.
    val showAll: (@Composable () -> Unit)? = if (section.kind == MusicSearchSection.Kind.TOP_RESULT) {
        null
    } else {
        { ShowAllButton { onShowAll(section.kind) } }
    }
    when (section.kind) {
        MusicSearchSection.Kind.TOP_RESULT, MusicSearchSection.Kind.SONGS -> MusicResultRows(
            title = title,
            items = items,
            isTopResult = section.kind == MusicSearchSection.Kind.TOP_RESULT,
            isCurrent = isCurrent,
            onOpen = onOpen,
            onLongClick = onLongClick,
            action = showAll,
        )
        MusicSearchSection.Kind.VIDEOS -> VideoShelf(
            title = title,
            videos = items.filterIsInstance<MusicSearchItem.Video>(),
            thumbnailUrl = { it.thumbnailUrl },
            videoTitle = { it.title },
            // The length shows on the cover, as on the card under the Videos chip.
            subtitle = { it.subtitle?.withoutDuration() },
            durationSeconds = { it.durationSeconds },
            onClick = onOpen,
            onLongClick = onLongClick,
            action = showAll,
        )
        MusicSearchSection.Kind.ALBUMS, MusicSearchSection.Kind.PLAYLISTS -> {
            val collections = items.filterIsInstance<MusicSearchItem.Collection>()
            CollectionShelf(
                title = title,
                collections = collections.map { it.collection },
                opening = null,
                onPlay = { collection -> collections.find { it.collection == collection }?.let(onOpen) },
                action = showAll,
            )
        }
        MusicSearchSection.Kind.ARTISTS -> ArtistShelf(
            title = title,
            artists = items.filterIsInstance<MusicSearchItem.Artist>().map { it.artist },
            onOpen = { artist -> onOpen(MusicSearchItem.Artist(artist)) },
            action = showAll,
        )
        MusicSearchSection.Kind.PODCASTS -> {
            val podcasts = items.filterIsInstance<MusicSearchItem.Podcast>()
            CollectionShelf(
                title = title,
                collections = podcasts.map { MusicCollection(it.playlistId, it.title, it.subtitle, it.thumbnailUrl) },
                opening = null,
                onPlay = { collection -> podcasts.find { it.playlistId == collection.playlistId }?.let(onOpen) },
                action = showAll,
                menuFor = { collection -> podcasts.find { it.playlistId == collection.playlistId }?.menu() },
            )
        }
    }
}

private val MusicSearchSection.Kind.title: Int
    get() = when (this) {
        MusicSearchSection.Kind.TOP_RESULT -> R.string.search_music_top_result
        MusicSearchSection.Kind.SONGS -> R.string.search_music_songs
        MusicSearchSection.Kind.VIDEOS -> R.string.search_music_videos
        MusicSearchSection.Kind.ALBUMS -> R.string.search_music_albums
        MusicSearchSection.Kind.PLAYLISTS -> R.string.search_music_playlists
        MusicSearchSection.Kind.ARTISTS -> R.string.search_music_artists
        MusicSearchSection.Kind.PODCASTS -> R.string.search_music_podcasts
    }

/** Results as rows of one segmented group under [title]; the best match, if it leads, larger. */
@Composable
private fun MusicResultRows(
    title: String,
    items: List<MusicSearchItem>,
    isTopResult: Boolean,
    isCurrent: (MusicSearchItem) -> Boolean,
    onOpen: (MusicSearchItem) -> Unit,
    onLongClick: (MusicSearchItem) -> Unit,
    action: (@Composable () -> Unit)?,
) {
    Column {
        ShelfHeader(title, action)
        Column(
            Modifier.padding(horizontal = EdgePadding),
            verticalArrangement = Arrangement.spacedBy(SegmentGap),
        ) {
            items.forEachIndexed { index, item ->
                val shape = segmentedShape(index, items.size)
                if (isTopResult && index == 0) {
                    TopResult(item, shape, isCurrent(item), onClick = { onOpen(item) }, onLongClick = { onLongClick(item) })
                } else {
                    MusicResultItemRow(
                        item, shape, isCurrent(item), showKind = isTopResult,
                        onClick = { onOpen(item) }, onLongClick = { onLongClick(item) },
                    )
                }
            }
        }
    }
}

/** The best match, as the larger first row of its group; a song's or a video's opens its menu on a long press. */
@Composable
private fun TopResult(item: MusicSearchItem, shape: Shape, isCurrent: Boolean, onClick: () -> Unit, onLongClick: () -> Unit) {
    when (item) {
        is MusicSearchItem.Song -> TopResultRow(
            title = item.track.title,
            subtitle = listOfNotNull(stringResource(R.string.search_kind_song), item.track.artists, item.track.album)
                .joinToString(" • "),
            thumbnailUrl = item.track.thumbnailUrl,
            coverShape = coverShape(item.track.videoId.hashCode().toLong()),
            icon = Icons.Outlined.MusicNote,
            shape = shape,
            onClick = onClick,
            onLongClick = onLongClick,
            isCurrent = isCurrent,
        )
        is MusicSearchItem.Video -> TopResultRow(
            title = item.title,
            subtitle = item.subtitle,
            thumbnailUrl = item.thumbnailUrl,
            coverShape = coverShape(item.videoId.hashCode().toLong()),
            icon = Icons.Outlined.SmartDisplay,
            shape = shape,
            onClick = onClick,
            onLongClick = onLongClick,
            isCurrent = isCurrent,
        )
        is MusicSearchItem.Collection -> TopResultRow(
            title = item.collection.title,
            subtitle = item.collection.subtitle,
            thumbnailUrl = item.collection.thumbnailUrl,
            coverShape = coverShape(item.collection.playlistId.hashCode().toLong()),
            icon = Icons.Outlined.Album,
            shape = shape,
            onClick = onClick,
        )
        is MusicSearchItem.Artist -> TopResultRow(
            title = item.artist.name,
            subtitle = item.artist.subtitle,
            thumbnailUrl = item.artist.thumbnailUrl,
            coverShape = avatarShape(item.artist.name, item.artist.browseId),
            icon = Icons.Outlined.Person,
            shape = shape,
            onClick = onClick,
        )
        is MusicSearchItem.Podcast -> TopResultRow(
            title = item.title,
            subtitle = item.subtitle,
            thumbnailUrl = item.thumbnailUrl,
            coverShape = coverShape(item.playlistId.hashCode().toLong()),
            icon = Icons.Outlined.Podcasts,
            shape = shape,
            onClick = onClick,
        )
    }
}

/**
 * A result as a row of a segmented group; a song's or a video's row opens its menu on a long press.
 *
 * @param showKind Whether a song's line starts with "Song", as among the best match's results of
 *   every kind, whose other lines come from YouTube Music starting with their kind.
 */
@Composable
private fun MusicResultItemRow(
    item: MusicSearchItem,
    shape: Shape,
    isCurrent: Boolean,
    showKind: Boolean,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
) {
    when (item) {
        is MusicSearchItem.Song -> TrackRow(
            track = item.track,
            shape = shape,
            onClick = onClick,
            onLongClick = onLongClick,
            isCurrent = isCurrent,
            supportingText = if (showKind) {
                listOfNotNull(stringResource(R.string.search_kind_song), item.track.artists).joinToString(" • ")
            } else {
                item.track.artists.orEmpty()
            },
        )
        is MusicSearchItem.Video -> MusicResultRow(
            title = item.title,
            subtitle = item.subtitle,
            thumbnailUrl = item.thumbnailUrl,
            coverShape = coverShape(item.videoId.hashCode().toLong()),
            icon = Icons.Outlined.SmartDisplay,
            shape = shape,
            onClick = onClick,
            onLongClick = onLongClick,
            durationSeconds = item.durationSeconds,
            isCurrent = isCurrent,
        )
        is MusicSearchItem.Collection -> MusicResultRow(
            title = item.collection.title,
            subtitle = item.collection.subtitle,
            thumbnailUrl = item.collection.thumbnailUrl,
            coverShape = coverShape(item.collection.playlistId.hashCode().toLong()),
            icon = Icons.Outlined.Album,
            shape = shape,
            onClick = onClick,
        )
        is MusicSearchItem.Artist -> MusicResultRow(
            title = item.artist.name,
            subtitle = item.artist.subtitle,
            thumbnailUrl = item.artist.thumbnailUrl,
            coverShape = avatarShape(item.artist.name, item.artist.browseId),
            icon = Icons.Outlined.Person,
            shape = shape,
            onClick = onClick,
        )
        is MusicSearchItem.Podcast -> MusicResultRow(
            title = item.title,
            subtitle = item.subtitle,
            thumbnailUrl = item.thumbnailUrl,
            coverShape = coverShape(item.playlistId.hashCode().toLong()),
            icon = Icons.Outlined.Podcasts,
            shape = shape,
            onClick = onClick,
        )
    }
}

/** The video results' filters, in YouTube's order; null is all of them. */
private val VideoFilters = listOf(null, SearchKind.VIDEOS, SearchKind.CHANNELS, SearchKind.PLAYLISTS)

private val SearchKind.title: Int
    get() = when (this) {
        SearchKind.VIDEOS -> R.string.search_youtube_videos
        SearchKind.CHANNELS -> R.string.search_youtube_channels
        SearchKind.PLAYLISTS -> R.string.search_youtube_playlists
    }

/**
 * "All" and a chip for each kind of YouTube result, as YouTube's search filters have them.
 * Picking a kind searches for it alone; "All" goes back to them mixed.
 */
@Composable
private fun VideoFilterChips(
    selected: SearchKind?,
    onSelect: (SearchKind?) -> Unit,
    modifier: Modifier = Modifier,
) {
    FilterChipRow(
        items = VideoFilters,
        selected = selected,
        key = { it?.name ?: KEY_FILTER_ALL },
        label = { stringResource(it?.title ?: R.string.search_music_all) },
        onSelect = onSelect,
        modifier = modifier,
    )
}

/**
 * The videos, channels, and playlists, mixed in YouTube's order or of one kind, under the filter
 * chips, in a lazy grid, which composes only the cards on screen, with the same columns as the
 * videos on Home. Scrolling near the end loads the next page; a footer shows its progress or a
 * retry button.
 */
@Composable
private fun VideoResultList(
    state: SearchResults.Loaded<SearchItem>,
    listState: LazyGridState,
    contentPadding: PaddingValues,
    chips: @Composable (Modifier) -> Unit,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onLoadMore: () -> Unit,
    filtered: Boolean = false,
    selection: KeptSelection? = null,
) {
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    val selecting = selection?.active == true
    LoadMoreEffect(listState, state.items.size, onLoadMore)
    val titleLines = rememberGridTitleLines(listState)

    val details = rememberVideoDetails()

    LazyVerticalGrid(
        columns = GridCells.Adaptive(VideoCardMinWidth),
        state = listState,
        contentPadding = contentPadding,
        verticalArrangement = Arrangement.spacedBy(VideoCardGap),
        horizontalArrangement = Arrangement.spacedBy(VideoCardGap),
        modifier = Modifier.fillMaxSize(),
    ) {
        // The first item, so they scroll away with the results; to the screen's edges, as on
        // the music results, keeping their 16 dp inside. The grid's gap follows them.
        item(key = KEY_FILTERS, contentType = KEY_FILTERS, span = { GridItemSpan(maxLineSpan) }) {
            chips(Modifier.fullBleed(EdgePadding))
        }
        items(state.items, key = SearchItem::url, contentType = { it::class }) { item ->
            when (item) {
                is SearchItem.Video -> {
                    val video = item.video
                    // A live stream still on stays out of the selection.
                    val toggle = { if (!video.isLive) selection?.toggle(video.url); Unit }
                    VideoCard(
                        video = video,
                        details = details(video),
                        onClick = if (selecting) toggle else ({ onOpenVideo(video) }),
                        onLongClick = if (selecting) toggle else ({ menuVideo = video }),
                        titleMinLines = titleLines,
                        checked = selection != null && video.url in selection.ids,
                    )
                }
                is SearchItem.Channel -> ChannelCard(item)
                // Under the Playlists chip, only a mix still needs saying what it is.
                is SearchItem.Playlist -> PlaylistCard(item, titleMinLines = titleLines, showKind = !filtered || item.isMix)
            }
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER, span = { GridItemSpan(maxLineSpan) }) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
    menuVideo?.let { video ->
        VideoMenu(
            video,
            onDismiss = { menuVideo = null },
            onSelect = if (selection != null && !video.isLive) ({ selection.toggle(video.url) }) else null,
        )
    }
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
