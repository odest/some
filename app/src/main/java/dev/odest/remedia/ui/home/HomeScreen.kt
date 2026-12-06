package dev.odest.remedia.ui.home

import android.icu.text.CompactDecimalFormat
import androidx.annotation.StringRes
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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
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
import dev.odest.remedia.ui.music.TrackMenu
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.player.formatTime
import dev.odest.remedia.ui.components.LiveBadge
import dev.odest.remedia.ui.components.LoadMoreFooter
import dev.odest.remedia.ui.components.PagerSection
import dev.odest.remedia.ui.components.SectionPager
import dev.odest.remedia.ui.components.SectionSwitcherAreaHeight
import dev.odest.remedia.ui.components.TrackRow
import dev.odest.remedia.ui.components.segmentedShape
import dev.odest.remedia.youtube.LiveStream
import dev.odest.remedia.youtube.MusicTrack
import dev.odest.remedia.youtube.YouTubeVideo
import dev.odest.remedia.ui.components.VideoMenu
import dev.odest.remedia.ui.components.VideoRow
import dev.odest.remedia.ui.components.rememberVideoDetails

/** What the Home tab shows, in switcher order. */
private enum class HomeSection(override val label: Int, override val icon: ImageVector) : PagerSection {
    VIDEOS(R.string.home_videos, Icons.Outlined.SmartDisplay),
    MUSIC(R.string.home_music, Icons.Outlined.MusicNote),
}

/**
 * The Home tab: videos and the music trending on YouTube Music, side by side in a
 * [SectionPager]. The videos are the newest uploads of the imported subscriptions, or the streams
 * that are live on YouTube now while nothing is imported. Pulling the videos down refreshes them.
 *
 * @param emptyState Shown when there are no videos, filling the given modifier.
 * @param onOpenStream Called when a live stream is tapped.
 * @param onOpenVideo Called when a video from the subscriptions is tapped.
 * @param onOpenShort Called with all the Shorts and the index of the one tapped.
 * @param onPlayTrack Called when a trending song is tapped.
 */
@Composable
fun HomeScreen(
    contentPadding: PaddingValues,
    emptyState: @Composable (Modifier) -> Unit,
    onOpenStream: (LiveStream) -> Unit,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
    onPlayTrack: (MusicTrack) -> Unit,
    viewModel: HomeViewModel = viewModel(),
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
            HomeSection.MUSIC -> {
                val music by viewModel.music.collectAsStateWithLifecycle()
                when (val state = music) {
                    TrendingMusicUiState.Loading -> Loading(fill)
                    TrendingMusicUiState.Error -> LoadError(R.string.home_music_error, onRetry = viewModel::loadMusic, modifier = fill)
                    is TrendingMusicUiState.Loaded -> TrendingMusicList(state.songs, bottomPadding, onPlayTrack)
                }
            }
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
    val listPadding = PaddingValues(top = SectionSwitcherAreaHeight, bottom = 8.dp + bottomPadding)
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
                        contentPadding = PaddingValues(top = SectionSwitcherAreaHeight, bottom = bottomPadding),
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
                FeedList(state.videos, state.shorts, listPadding, onOpenVideo, onOpenShort)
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
 * The subscriptions' Shorts on a shelf scrolling sideways, then their videos below, both newest
 * first. A long press on a video opens what else can be done with it.
 */
@Composable
private fun FeedList(
    videos: List<YouTubeVideo>,
    shorts: List<YouTubeVideo>,
    contentPadding: PaddingValues,
    onOpenVideo: (YouTubeVideo) -> Unit,
    onOpenShort: (List<YouTubeVideo>, Int) -> Unit,
) {
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    val details = rememberVideoDetails()
    val liveBadge = stringResource(R.string.live_badge)
    LazyColumn(
        contentPadding = contentPadding,
        modifier = Modifier.fillMaxSize(),
    ) {
        if (shorts.isNotEmpty()) {
            item(key = KEY_SHORTS, contentType = KEY_SHORTS) {
                ShortsShelf(shorts, details, onOpen = { index -> onOpenShort(shorts, index) })
            }
        }
        items(videos, key = YouTubeVideo::url, contentType = { CONTENT_TYPE_VIDEO }) { video ->
            VideoRow(
                video = video,
                details = details(video),
                liveBadge = liveBadge,
                onClick = { onOpenVideo(video) },
                onLongClick = { menuVideo = video },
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
private fun ShortsShelf(shorts: List<YouTubeVideo>, details: (YouTubeVideo) -> String, onOpen: (Int) -> Unit) {
    // Resolved once here rather than in every card.
    val scrim = remember { Brush.verticalGradient(0f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.75f)) }
    val shape = MaterialTheme.shapes.extraLarge
    val titleStyle = MaterialTheme.typography.titleSmall
    val detailsStyle = MaterialTheme.typography.bodySmall
    // The list already starts 16 dp below the switcher; the first video row adds 8 dp of its own
    // padding to these 8, so the shelf sits 16 dp from both.
    Column(Modifier.padding(bottom = 8.dp)) {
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
                    .clickable { onOpen(index) },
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
                        .padding(start = 10.dp, end = 10.dp, top = 24.dp, bottom = 10.dp),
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
private val MinRefreshDuration = 800.milliseconds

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
    val listState = rememberLazyListState()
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

    LazyColumn(
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = contentPadding,
    ) {
        items(state.streams, key = LiveStream::url, contentType = { CONTENT_TYPE_STREAM }) { stream ->
            LiveStreamItem(
                stream = stream,
                liveBadge = liveBadge,
                viewerText = viewerText,
                onClick = { onOpenStream(stream) },
            )
        }
        if (state.isLoadingMore || state.loadMoreFailed) {
            item(key = KEY_FOOTER, contentType = KEY_FOOTER) {
                LoadMoreFooter(failed = state.loadMoreFailed, onRetry = onLoadMore)
            }
        }
    }
}

private const val CONTENT_TYPE_STREAM = "stream"
private const val CONTENT_TYPE_VIDEO = "video"
private const val CONTENT_TYPE_SONG = "song"
private const val KEY_FOOTER = "footer"
private const val KEY_SHORTS = "shorts"

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Loading(modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        LoadingIndicator()
    }
}

@Composable
private fun LoadError(@StringRes message: Int, onRetry: () -> Unit, modifier: Modifier) {
    Column(
        modifier = modifier.padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = stringResource(message),
            style = MaterialTheme.typography.bodyLarge,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(16.dp))
        Button(onClick = onRetry) {
            Text(stringResource(R.string.retry))
        }
    }
}

/** A thumbnail with a live badge, next to the title, channel and viewer count. */
@Composable
private fun LiveStreamItem(
    stream: LiveStream,
    liveBadge: String,
    viewerText: (Long) -> String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
    ) {
        Box(
            modifier = Modifier
                .width(160.dp)
                .aspectRatio(16f / 9f)
                .clip(MaterialTheme.shapes.medium)
                .background(MaterialTheme.colorScheme.surfaceVariant),
        ) {
            AsyncImage(
                model = stream.thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            LiveBadge(
                text = liveBadge,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(4.dp),
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = stream.title,
                style = MaterialTheme.typography.titleSmall,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            stream.channelName?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            stream.viewerCount?.let { count ->
                Text(
                    text = viewerText(count),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        }
    }
}

/**
 * The trending songs as one segmented group, like the songs in the library: rounded ends, tight
 * corners between the rows, and each cover cut to the song's own Material shape.
 */
@Composable
private fun TrendingMusicList(songs: List<MusicTrack>, bottomPadding: Dp, onPlayTrack: (MusicTrack) -> Unit) {
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    LazyColumn(
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SectionSwitcherAreaHeight, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(songs, key = { _, song -> song.videoId }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, song ->
            TrackRow(
                track = song,
                shape = segmentedShape(index, songs.size),
                onClick = { onPlayTrack(song) },
                onLongClick = { menuTrack = song },
            )
        }
    }
    menuTrack?.let { TrackMenu(it, onDismiss = { menuTrack = null }) }
}
