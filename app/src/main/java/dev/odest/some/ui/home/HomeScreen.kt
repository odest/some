package dev.odest.some.ui.home

import android.icu.text.CompactDecimalFormat
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.SmartDisplay
import android.widget.Toast
import androidx.compose.material3.Button
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.carousel.HorizontalUncontainedCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.delay
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.launch
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.player.formatTime
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.LiveBadge
import dev.odest.some.ui.components.LoadMoreFooter
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.ScrollToTopOnReselect
import dev.odest.some.ui.components.SectionPager
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.youtube.LiveStream
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.YouTubeVideo
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.VideoCard
import dev.odest.some.ui.components.VideoCardGap
import dev.odest.some.ui.components.VideoCardGridTitleLines
import dev.odest.some.ui.components.VideoCardMinWidth
import dev.odest.some.ui.components.rememberVideoDetails

/** What the Home tab shows, in switcher order. */
private enum class HomeSection(override val label: Int, override val icon: ImageVector) : PagerSection {
    VIDEOS(R.string.home_videos, Icons.Outlined.SmartDisplay),
    MUSIC(R.string.home_music, Icons.Outlined.MusicNote),
}

/**
 * The Home tab: videos and YouTube Music's home page, side by side in a [SectionPager]. The videos are the newest uploads of the imported subscriptions, or the streams
 * that are live on YouTube now while nothing is imported. Pulling the videos down refreshes them.
 *
 * @param emptyState Shown when there are no videos, filling the given modifier.
 * @param onOpenStream Called when a live stream is tapped.
 * @param onOpenVideo Called when a video from the subscriptions is tapped.
 * @param onOpenShort Called with all the Shorts and the index of the one tapped.
 * @param onPlayTrack Called when a song is tapped, to play it and its radio.
 * @param onPlayAll Called to play a shelf of songs from its first.
 * @param onPlayCollection Called when an album or playlist is tapped, to play it whole.
 */
@Composable
fun HomeScreen(
    contentPadding: PaddingValues,
    emptyState: @Composable (Modifier) -> Unit,
    onOpenStream: (LiveStream) -> Unit,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    onPlayAll: (List<MusicTrack>) -> Unit,
    onPlayCollection: suspend (MusicCollection) -> Unit,
    viewModel: HomeViewModel = viewModel(),
    musicViewModel: MusicPageViewModel = viewModel(),
) {
    // The padding goes inside the lists, so they scroll under what floats over them: the section
    // switcher at the top and the mini player at the bottom.
    val layoutDirection = LocalLayoutDirection.current
    val bottomPadding = contentPadding.calculateBottomPadding()
    val fill = Modifier
        .fillMaxSize()
        .padding(top = SectionSwitcherAreaHeight, bottom = bottomPadding)
    SectionPager(
        sections = HomeSection.entries,
        modifier = Modifier
            .fillMaxSize()
            .padding(
                start = contentPadding.calculateStartPadding(layoutDirection),
                top = contentPadding.calculateTopPadding(),
                end = contentPadding.calculateEndPadding(layoutDirection),
            )
            .consumeWindowInsets(contentPadding),
    ) { page ->
        when (HomeSection.entries[page]) {
            HomeSection.VIDEOS -> Videos(
                viewModel = viewModel,
                fill = fill,
                bottomPadding = bottomPadding,
                emptyState = emptyState,
                onOpenStream = onOpenStream,
                onOpenVideo = onOpenVideo,
                onOpenShort = onOpenShort,
            )
            HomeSection.MUSIC -> MusicPage(
                viewModel = musicViewModel,
                fill = fill,
                bottomPadding = bottomPadding,
                onPlayTrack = onPlayTrack,
                onPlayAll = onPlayAll,
                onPlayCollection = onPlayCollection,
            )
        }
    }
}

/**
 * The subscriptions' videos, or the live streams while nothing is imported, under a pull to
 * refresh. A refresh keeps what is shown until the new videos are in, and only says so if it fails.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Videos(
    viewModel: HomeViewModel,
    fill: Modifier,
    bottomPadding: Dp,
    emptyState: @Composable (Modifier) -> Unit,
    onOpenStream: (LiveStream) -> Unit,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
) {
    val feed by viewModel.feed.collectAsStateWithLifecycle()
    val live by viewModel.uiState.collectAsStateWithLifecycle()

    val context = LocalContext.current
    LaunchedEffect(viewModel) {
        viewModel.refreshFailures.collect {
            Toast.makeText(context, R.string.home_refresh_failed, Toast.LENGTH_SHORT).show()
        }
    }

    // A pull spins the indicator for a moment even when every channel is fresh and the refresh
    // ends at once; otherwise the indicator would just hang still and slide away.
    var pulled by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val isRefreshing = pulled || when (val state = feed) {
        FeedUiState.Off -> (live as? HomeUiState.Loaded)?.isRefreshing == true
        is FeedUiState.Loaded -> state.isRefreshing
        else -> false
    }
    val pullState = rememberPullToRefreshState()
    val listPadding = PaddingValues(
        start = EdgePadding,
        top = SectionSwitcherAreaHeight,
        end = EdgePadding,
        bottom = EdgePadding + bottomPadding,
    )
    PullToRefreshBox(
        isRefreshing = isRefreshing,
        onRefresh = {
            pulled = true
            viewModel.refreshVideos()
            scope.launch {
                delay(MinRefreshDuration)
                pulled = false
            }
        },
        state = pullState,
        modifier = Modifier.fillMaxSize(),
        indicator = {
            // Below the section switcher, which floats over the top of the list.
            PullToRefreshDefaults.LoadingIndicator(
                state = pullState,
                isRefreshing = isRefreshing,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = SectionSwitcherAreaHeight),
            )
        },
    ) {
        when (val state = feed) {
            FeedUiState.Off -> when (val liveState = live) {
                HomeUiState.Loading -> Loading(fill)
                HomeUiState.Error -> LoadError(R.string.live_load_error, onRetry = viewModel::load, modifier = fill)
                is HomeUiState.Loaded -> if (liveState.streams.isEmpty()) {
                    emptyState(fill)
                } else {
                    LiveStreamList(
                        state = liveState,
                        contentPadding = listPadding,
                        onOpenStream = onOpenStream,
                        onLoadMore = viewModel::loadMore,
                    )
                }
            }
            is FeedUiState.Loading -> FeedLoading(state.progress, fill)
            FeedUiState.Error -> LoadError(R.string.home_feed_error, onRetry = viewModel::retryFeed, modifier = fill)
            is FeedUiState.Loaded -> if (state.videos.isEmpty() && state.shorts.isEmpty()) {
                emptyState(fill)
            } else {
                FeedList(state.videos, state.shorts, state.channels, listPadding, onOpenVideo, onOpenShort)
            }
        }
    }
}

/** How far the subscriptions' feeds have loaded, as a ring and a percentage, once the first one is in. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun FeedLoading(progress: Float?, modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        if (progress == null) {
            LoadingIndicator()
        } else {
            Box(contentAlignment = Alignment.Center) {
                CircularWavyProgressIndicator(progress = { progress }, modifier = Modifier.size(72.dp))
                Text(
                    text = stringResource(R.string.home_feed_progress, (progress * 100).toInt()),
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
        }
    }
}

/**
 * The channels that uploaded last on a shelf scrolling sideways, then the subscriptions' Shorts on
 * another, then their videos below, both newest first. A long press on a video opens what else
 * can be done with it.
 */
@Composable
private fun FeedList(
    videos: List<YouTubeVideo>,
    shorts: List<YouTubeVideo>,
    channels: List<FeedChannel>,
    contentPadding: PaddingValues,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
) {
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    val details = rememberVideoDetails()
    val liveBadge = stringResource(R.string.live_badge)
    val gridState = rememberLazyGridState()
    ScrollToTopOnReselect(gridState)
    // As many columns as fit: one on a phone, more on wider windows. The shelves span them all.
    LazyVerticalGrid(
        columns = GridCells.Adaptive(VideoCardMinWidth),
        state = gridState,
        contentPadding = contentPadding,
        verticalArrangement = Arrangement.spacedBy(VideoCardGap),
        horizontalArrangement = Arrangement.spacedBy(VideoCardGap),
        modifier = Modifier.fillMaxSize(),
    ) {
        if (channels.isNotEmpty()) {
            item(key = KEY_CHANNELS, contentType = KEY_CHANNELS, span = { GridItemSpan(maxLineSpan) }) {
                // The gap between the rows adds 12 dp, so the shelves are 24 dp apart.
                SubscriptionStrip(
                    channels,
                    Modifier
                        .fullBleed(EdgePadding)
                        .padding(bottom = ShelfGap - VideoCardGap),
                )
            }
        }
        if (shorts.isNotEmpty()) {
            item(key = KEY_SHORTS, contentType = KEY_SHORTS, span = { GridItemSpan(maxLineSpan) }) {
                ShortsShelf(
                    shorts,
                    details,
                    onOpen = { index -> onOpenShort(shorts, index) },
                    onLongClick = { menuVideo = it },
                    modifier = Modifier.fullBleed(EdgePadding),
                )
            }
        }
        items(videos, key = YouTubeVideo::url, contentType = { CONTENT_TYPE_VIDEO }) { video ->
            VideoCard(
                video = video,
                details = details(video),
                liveBadge = liveBadge,
                onClick = { onOpenVideo(video) },
                onLongClick = { menuVideo = video },
                titleMinLines = VideoCardGridTitleLines,
            )
        }
    }
    menuVideo?.let { VideoMenu(it, onDismiss = { menuVideo = null }) }
}

private val ShortWidth = 136.dp

/**
 * The Shorts in a Material 3 carousel, which composes only the cards on screen.
 *
 * @param details Formats a Short's view count, from [rememberVideoDetails].
 * @param onOpen Called with the index of the Short tapped.
 */
@Composable
private fun ShortsShelf(
    shorts: List<YouTubeVideo>,
    details: (YouTubeVideo) -> String,
    onOpen: (Int) -> Unit,
    onLongClick: (YouTubeVideo) -> Unit,
    modifier: Modifier = Modifier,
) {
    // Resolved once here rather than in every card.
    val scrim = remember { Brush.verticalGradient(0f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.75f)) }
    // The same corners as the album and playlist cards on the Music page.
    val shape = MaterialTheme.shapes.large
    val titleStyle = MaterialTheme.typography.titleSmall
    val detailsStyle = MaterialTheme.typography.bodySmall
    // The list already starts 16 dp below the switcher; the gap between the list's items adds
    // 12 dp to these 4, so the shelf sits 16 dp from both.
    Column(modifier.padding(bottom = 4.dp)) {
        HorizontalUncontainedCarousel(
            state = rememberCarouselState { shorts.size },
            itemWidth = ShortWidth,
            itemSpacing = 8.dp,
            contentPadding = PaddingValues(horizontal = 16.dp),
            modifier = Modifier.height(ShortWidth * 16 / 9),
        ) { index ->
            val short = shorts[index]
            Box(
                Modifier
                    .fillMaxSize()
                    .maskClip(shape)
                    .background(MaterialTheme.colorScheme.surfaceContainerHighest)
                    .combinedClickable(onClick = { onOpen(index) }, onLongClick = { onLongClick(short) }),
            ) {
                AsyncImage(
                    model = short.thumbnailUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
                Column(
                    Modifier
                        .align(Alignment.BottomStart)
                        .fillMaxWidth()
                        .background(scrim)
                        .padding(start = dev.odest.some.ui.components.ShortTextPadding, end = dev.odest.some.ui.components.ShortTextPadding, top = 24.dp, bottom = dev.odest.some.ui.components.ShortTextPadding),
                    verticalArrangement = Arrangement.spacedBy(dev.odest.some.ui.components.ShortDetailsGap),
                ) {
                    Text(
                        text = short.title,
                        style = titleStyle,
                        color = Color.White,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val views = details(short)
                    if (views.isNotEmpty()) {
                        Text(
                            text = views,
                            style = detailsStyle,
                            color = Color.White.copy(alpha = 0.8f),
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

/** How long a pull to refresh spins the indicator at least. */
internal val MinRefreshDuration = 800.milliseconds

/** How close to the end, in items, the next page starts loading. */
private const val LOAD_MORE_THRESHOLD = 5

/**
 * The streams in a lazy list, which composes only the rows on screen. Scrolling near the end
 * loads the next page; a footer shows its progress or a retry button.
 */
@Composable
private fun LiveStreamList(
    state: HomeUiState.Loaded,
    contentPadding: PaddingValues,
    onOpenStream: (LiveStream) -> Unit,
    onLoadMore: () -> Unit,
) {
    val listState = rememberLazyGridState()
    ScrollToTopOnReselect(listState)
    val isNearEnd by remember(listState) {
        derivedStateOf {
            val layoutInfo = listState.layoutInfo
            val lastVisible = layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: return@derivedStateOf false
            lastVisible >= layoutInfo.totalItemsCount - 1 - LOAD_MORE_THRESHOLD
        }
    }
    // Keyed on the size too, so a page too short to fill the screen still pulls the next one.
    LaunchedEffect(isNearEnd, state.streams.size) {
        if (isNearEnd) onLoadMore()
    }

    // Resolved once here rather than in every row.
    val locale = LocalConfiguration.current.locales[0]
    val resources = LocalContext.current.resources
    // Creating an ICU formatter is slow; one per item made scrolling stutter.
    val viewerText: (Long) -> String = remember(locale, resources) {
        val countFormat = CompactDecimalFormat.getInstance(locale, CompactDecimalFormat.CompactStyle.SHORT)
        val text: (Long) -> String = { count ->
            resources.getQuantityString(
                R.plurals.live_watching,
                count.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(),
                countFormat.format(count),
            )
        }
        text
    }
    val liveBadge = stringResource(R.string.live_badge)

    LazyVerticalGrid(
        columns = GridCells.Adaptive(VideoCardMinWidth),
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = contentPadding,
        verticalArrangement = Arrangement.spacedBy(VideoCardGap),
        horizontalArrangement = Arrangement.spacedBy(VideoCardGap),
    ) {
        items(state.streams, key = LiveStream::url, contentType = { CONTENT_TYPE_STREAM }) { stream ->
            VideoCard(
                title = stream.title,
                channelName = stream.channelName,
                channelAvatarUrl = stream.channelAvatarUrl,
                channelUrl = stream.channelUrl,
                thumbnail = stream.thumbnailUrl,
                isLive = true,
                durationSeconds = null,
                details = stream.viewerCount?.let(viewerText).orEmpty(),
                liveBadge = liveBadge,
                downloadKeys = emptyList(),
                onClick = { onOpenStream(stream) },
                onLongClick = null,
                titleMinLines = VideoCardGridTitleLines,
            )
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER, span = { GridItemSpan(maxLineSpan) }) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
}

private const val CONTENT_TYPE_STREAM = "stream"
private const val CONTENT_TYPE_VIDEO = "video"
private const val KEY_FOOTER = "footer"
private const val KEY_SHORTS = "shorts"
private const val KEY_CHANNELS = "channels"

/** The space between shelves. */
private val ShelfGap = 24.dp

/** The cards' distance from the sides of the screen. */
private val EdgePadding = 16.dp

/**
 * Lets a shelf that spans every column reach past the grid's side padding to the edges of the
 * screen, where it scrolls sideways; the shelf keeps the same padding inside itself instead.
 */
internal fun Modifier.fullBleed(edge: Dp): Modifier = layout { measurable, constraints ->
    val extra = edge.roundToPx() * 2
    val width = constraints.maxWidth + extra
    val placeable = measurable.measure(constraints.copy(minWidth = width, maxWidth = width))
    layout(constraints.maxWidth, placeable.height) {
        placeable.place(-extra / 2, 0)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Loading(modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        LoadingIndicator()
    }
}

/** The videos section's load failure, in the Home tab's empty state shape, with a retry button. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun LoadError(@StringRes title: Int, onRetry: () -> Unit, modifier: Modifier) {
    EmptyState(
        icon = Icons.Outlined.SmartDisplay,
        shape = MaterialShapes.Cookie9Sided,
        title = stringResource(title),
        message = stringResource(R.string.load_error_message),
        modifier = modifier,
        action = {
            Button(onClick = onRetry) {
                Text(stringResource(R.string.retry))
            }
        },
    )
}

