package dev.odest.some.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Brush
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.ShortTextPadding
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.LiveBadge
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.components.rememberVideoDetails
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.youtube.*
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.text.NumberFormat
import org.schabi.newpipe.extractor.Image
import org.schabi.newpipe.extractor.InfoItem
import kotlin.math.abs
import org.schabi.newpipe.extractor.Page
import org.schabi.newpipe.extractor.channel.ChannelInfo
import org.schabi.newpipe.extractor.playlist.PlaylistInfo
import org.schabi.newpipe.extractor.playlist.PlaylistInfoItem

val LocalOpenChannel = staticCompositionLocalOf<(String) -> Unit> { {} }

/** Opens a YouTube playlist's page from its URL, from anywhere. */
val LocalOpenVideoPlaylist = staticCompositionLocalOf<(String) -> Unit> { {} }
private val Edge = 16.dp
private val Gap = 8.dp
private val Group = 24.dp
private val Header = 48.dp
private val Action = 64.dp
private val Avatar = 80.dp
private val Cover = 140.dp
private val Corner = 28.dp
private val RowGap = 2.dp
private val StackStep = 4.dp
private val StackInset = 8.dp
private val RowHorizontalPadding = 12.dp
private val RowVerticalPadding = 10.dp
private val SupportingGap = 4.dp
private val BadgeVerticalPadding = 4.dp
private val BackButtonInset = 12.dp
/** The narrowest a Short gets in its grid: two side by side on a phone, more on wider windows. */
private val ShortMinWidth = 160.dp
/** A square cover, such as a podcast's, as tall as a horizontal one, rounded to the grid. */
private val SquareCover = 80.dp

/**
 * Whether the largest of [images] is square, as a podcast's or an album's own cover is, so it is
 * shown whole instead of cropped to 16:9. False when its size is unknown. Playlists without a cover
 * of their own show a video's frame, which is horizontal.
 */
internal fun isSquare(images: List<Image>): Boolean {
    val image = images.maxByOrNull { it.height } ?: return false
    return isSquare(image.width, image.height)
}

/** Whether an image of [width] by [height] pixels is square, as for [isSquare]; false if either is unknown. */
internal fun isSquare(width: Int, height: Int): Boolean {
    if (width <= 0 || height <= 0) return false
    return abs(width - height) <= maxOf(width, height) / SQUARE_TOLERANCE
}

/** How far from square, as a fraction of its longer side (1/20), a cover may be and still count. */
private const val SQUARE_TOLERANCE = 20

/** The most pages Play all loads: a playlist holds at most 5,000 videos, 100 to a page. */
private const val MAX_PLAY_ALL_PAGES = 50

/**
 * The channel tabs shown, by NewPipe's name for them, in YouTube's order. Posts and featured
 * channels are left out.
 */
private val ShownTabs = setOf("videos", "shorts", "livestreams", "podcasts", "courses", "albums", "playlists")

/** Tabs that list playlists rather than videos: podcasts, courses, and releases are playlists too. */
private val PlaylistTabs = setOf("podcasts", "courses", "albums", "playlists")

internal class ChannelViewModel : ViewModel() {
    var channel by mutableStateOf<ChannelInfo?>(null)
    var playlist by mutableStateOf<PlaylistInfo?>(null)
    var items by mutableStateOf(emptyList<InfoItem>())
    var next: Page? = null
    var loading by mutableStateOf(false)
    var failed by mutableStateOf(false)
    /**
     * Loads the rest of the playlist at [url] and hands over all its videos. From a long press, its
     * page may not have opened yet, so the first page loads too.
     */
    fun playAll(url: String, onFailure: () -> Unit = {}, onReady: (List<YouTubeVideo>) -> Unit) {
        if (loading) return
        loading = true
        failed = false
        viewModelScope.launch {
            try {
                if (playlist == null) {
                    val first = YouTube.playlist(url)
                    playlist = first
                    items = first.relatedItems.distinctBy { it.url }
                    next = first.nextPage
                }
                val seen = mutableSetOf<Page>()
                // A mix from a search never ends: each page follows on from the last. It stops once a
                // page brings nothing new, or after as many pages as the longest playlist has.
                while (next != null && seen.size < MAX_PLAY_ALL_PAGES && seen.add(checkNotNull(next))) {
                    val page = YouTube.playlistAfter(url, checkNotNull(next))
                    val before = items.size
                    items = (items + page.items).distinctBy { it.url }
                    next = page.next.takeIf { items.size > before }
                }
                val videos = YouTube.videos(items)
                onReady(videos)
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { failed = true; onFailure() }
            finally { loading = false }
        }
    }
    private var request = 0
    fun load(url: String, tab: Int, playlistMode: Boolean, more: Boolean = false) {
        val generation = ++request
        loading = true
        failed = false
        if (!more) { items = emptyList(); next = null }
        viewModelScope.launch {
            try {
                val page = if (playlistMode) {
                    if (more) YouTube.playlistAfter(url, checkNotNull(next))
                    else YouTube.playlist(url).let { playlist = it; BrowsePage(it.relatedItems, it.nextPage) }
                } else {
                    val info = channel ?: YouTube.channel(url).also { channel = it }
                    val tabs = info.tabs.filter { it.contentFilters.firstOrNull() in ShownTabs }
                    tabs.getOrNull(tab)?.let { YouTube.channelItems(it, if (more) next else null) }
                        ?: BrowsePage(emptyList(), null)
                }
                if (generation == request) {
                    items = (items + page.items).distinctBy { it.url }
                    next = page.next
                }
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { if (generation == request) failed = true }
            finally { if (generation == request) loading = false }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ChannelScreen(
    url: String, bottomPadding: Dp, onBack: () -> Unit,
    onPlaylist: (String) -> Unit, onVideo: (YouTubeVideo) -> Unit,
    onShort: (List<YouTubeVideo>, Int) -> Unit,
    onPlayAll: (List<YouTubeVideo>) -> Unit,
    playlistMode: Boolean = false,
    onArtwork: (String?) -> Unit = {},
) {
    if (playlistMode) {
        VideoPlaylistScreen(url, bottomPadding, onBack, onVideo, onPlayAll, onArtwork)
        return
    }
    val model: ChannelViewModel = viewModel(key = url)
    LaunchedEffect(url) { if (model.items.isEmpty()) model.load(url, 0, false) }
    BackHandler(onBack = onBack)
    val channel = model.channel
    val tabs = channel?.tabs.orEmpty().filter { it.contentFilters.firstOrNull() in ShownTabs }
    val details = rememberVideoDetails()
    val pager = rememberPagerState { tabs.size.coerceAtLeast(1) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val subscriptions = remember(context) { Subscriptions(context) }
    // Null until read, so the button doesn't offer to subscribe to a channel already subscribed to.
    val subscribed by subscriptions.channels.collectAsStateWithLifecycle(initialValue = null)
    // Known from the address before the channel loads, when the address has it.
    val channelId = channel?.id?.takeIf { it.isNotEmpty() }
        ?: url.substringAfter("/channel/", "").substringBefore('/').substringBefore('?').takeIf { it.isNotEmpty() }
    val isSubscribed = channelId != null && subscribed.orEmpty().any { it.channelId == channelId }
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    val scrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val density = LocalDensity.current
    var headerHeight by remember { mutableStateOf(Avatar + Action + Group * 3) }
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)
        .nestedScroll(scrollBehavior.nestedScrollConnection)) {
        TwoRowsTopAppBar(
            title = { expanded ->
                if (expanded) {
                // In the same centred column as the tabs and the content on a wide window.
                Column(verticalArrangement = Arrangement.spacedBy(Group),
                    modifier = Modifier.fillMaxWidth()
                        .onSizeChanged { headerHeight = with(density) { it.height.toDp() } }
                        .padding(end = Gap, bottom = Group)
                        .wrapContentWidth()
                        .widthIn(max = ListMaxWidth)) {
                    val banner = channel?.banners?.maxByOrNull { it.height }?.url
                    banner?.let {
                        AsyncImage(it, null, contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxWidth().aspectRatio(3f).clip(RoundedCornerShape(Corner)))
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Edge)) {
                        AsyncImage(channel?.avatars?.maxByOrNull { it.height }?.url, null, contentScale = ContentScale.Crop,
                            modifier = Modifier.size(Avatar).clip(avatarShape(channel?.name.orEmpty(), url)).background(MaterialTheme.colorScheme.secondaryContainer))
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Gap)) {
                            Text(channel?.name.orEmpty(), style = MaterialTheme.typography.headlineLargeEmphasized)

                                channel?.originalUrl?.substringAfterLast('/')?.takeIf { it.startsWith("@") }?.let { Text(it, style = MaterialTheme.typography.bodyLarge) }
                                channel?.subscriberCount?.takeIf { it >= 0 }?.let { Text(stringResource(R.string.channel_subscribers, NumberFormat.getIntegerInstance(LocalConfiguration.current.locales[0]).format(it)), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }

                        }
                    }

                        // One button both ways: it subscribes, then offers to unsubscribe.
                        if (isSubscribed) {
                            FilledTonalButton(
                                onClick = { scope.launch { subscriptions.remove(channelId) } },
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.fillMaxWidth().height(Action),
                            ) {
                                Text(stringResource(R.string.subscriptions_unsubscribe), style = MaterialTheme.typography.titleMedium)
                            }
                        } else {
                            Button(
                                onClick = {
                                    val id = channelId
                                    val name = channel?.name
                                    if (id != null && name != null) scope.launch { subscriptions.add(Subscription(id, name)) }
                                },
                                enabled = channelId != null && channel != null && subscribed != null,
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.fillMaxWidth().height(Action),
                            ) {
                                Text(stringResource(R.string.channel_subscribe), style = MaterialTheme.typography.titleMedium)
                            }
                        }

                }
                } else {
                    Text(channel?.name.orEmpty(),
                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            },
            navigationIcon = {
                FilledTonalIconButton(onClick = onBack, shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier.padding(start = BackButtonInset)) {
                    Icon(Icons.AutoMirrored.Default.ArrowBack, stringResource(R.string.player_back))
                }
            },
            collapsedHeight = Header + Edge * 2,
            expandedHeight = headerHeight + Header + Edge * 2,
            windowInsets = WindowInsets(0),
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = MaterialTheme.colorScheme.background,
                scrolledContainerColor = MaterialTheme.colorScheme.background),
            scrollBehavior = scrollBehavior,
        )
        if (tabs.isNotEmpty()) {
            Column(Modifier.fillMaxWidth().padding(horizontal = Edge).wrapContentWidth().widthIn(max = ListMaxWidth)) {
                        PrimaryScrollableTabRow(selectedTabIndex = pager.currentPage, edgePadding = 0.dp, containerColor = Color.Transparent) {
                            tabs.forEachIndexed { index, handler ->
                                val label = when (handler.contentFilters.firstOrNull()) {
                                    "shorts" -> R.string.channel_shorts
                                    "livestreams" -> R.string.channel_live
                                    "podcasts" -> R.string.channel_podcasts
                                    "courses" -> R.string.channel_courses
                                    "albums" -> R.string.channel_releases
                                    "playlists" -> R.string.channel_playlists
                                    else -> R.string.channel_videos
                                }
                                Tab(selected = index == pager.currentPage,
                                    onClick = { scope.launch { pager.animateScrollToPage(index) } },
                                    text = { Text(stringResource(label), maxLines = 1) })
                            }
                        }
                    }
        }
        HorizontalPager(state = pager, verticalAlignment = Alignment.Top, modifier = Modifier.fillMaxWidth().weight(1f)) { tab ->
        val pageModel: ChannelViewModel = if (tab == 0) model else viewModel(key = "$url-tab-$tab")
        LaunchedEffect(url, tab) {
            if (tab != 0 && pageModel.items.isEmpty()) {
                pageModel.channel = channel
                pageModel.load(url, tab, false)
            }
        }
        val videos = YouTube.videos(pageModel.items)
        val filter = tabs.getOrNull(tab)?.contentFilters?.firstOrNull()
        if (filter == "shorts") {
            // The grid fills the page so it scrolls everywhere, while its cells keep to the same
            // centred column as the rest of the page.
            BoxWithConstraints(Modifier.fillMaxSize()) {
                val side = maxOf(Edge, (maxWidth - ListMaxWidth) / 2)
                LazyVerticalGrid(
                    columns = GridCells.Adaptive(ShortMinWidth),
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = side, end = side,
                        top = Edge, bottom = bottomPadding + Edge),
                    horizontalArrangement = Arrangement.spacedBy(Gap),
                    verticalArrangement = Arrangement.spacedBy(Gap),
                ) {
                    itemsIndexed(videos, key = { _, video -> video.url }) { index, video ->
                        ShortTile(video, Modifier,
                            onClick = { onShort(videos, index) },
                            onLongClick = { menuVideo = video })
                    }
                    if (pageModel.next != null && !pageModel.loading && !pageModel.failed) {
                        item(span = { GridItemSpan(maxLineSpan) }) {
                            LaunchedEffect(pageModel.items.size) { pageModel.load(url, tab, false, true) }
                        }
                    }
                    if (pageModel.loading || pageModel.failed || pageModel.items.isEmpty()) {
                        item(span = { GridItemSpan(maxLineSpan) }) {
                            PageStatus(pageModel, onRetry = { pageModel.load(url, tab, false, pageModel.items.isNotEmpty()) })
                        }
                    }
                }
            }
            return@HorizontalPager
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = Edge, end = Edge,
                top = Edge, bottom = bottomPadding + Edge),
            verticalArrangement = Arrangement.spacedBy(if (filter in PlaylistTabs) Gap else RowGap),
            // The whole width scrolls, even beside the rows.
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            items(videos.indices.toList()) { index ->
                val video = videos[index]
                Surface(shape = segmentedShape(index, videos.size), color = MaterialTheme.colorScheme.surfaceContainer,
                    modifier = Modifier.widthIn(max = ListMaxWidth)) {
                    Box(Modifier.combinedClickable(onClick = { onVideo(video) }, onLongClick = { menuVideo = video })) {
                        MediaRow(video.thumbnailUrl, video.title,
                            details(if (filter == "livestreams")
                                video.copy(uploaded = video.uploaded?.removePrefix("Streamed live ")?.removePrefix("Streamed "))
                            else video), video.durationSeconds, video.isLive)
                    }
                }
            }
            items(pageModel.items.filterIsInstance<PlaylistInfoItem>(), key = { it.url }) { item ->
                PlaylistTile(item, Modifier.widthIn(max = ListMaxWidth).fillMaxWidth(), onClick = { onPlaylist(item.url) })
            }
            if (pageModel.next != null && !pageModel.loading && !pageModel.failed) {
                item { LaunchedEffect(pageModel.items.size) { pageModel.load(url, tab, false, true) } }
            }
            if (pageModel.loading || pageModel.failed || pageModel.items.isEmpty()) {
                item {
                    PageStatus(pageModel, onRetry = { pageModel.load(url, tab, false, pageModel.items.isNotEmpty()) })
                }
            }
        }
        }
    }
    menuVideo?.let { VideoMenu(it, onDismiss = { menuVideo = null }) }
}

/** A tab's loading indicator, its error with a retry button, or that it is empty. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PageStatus(pageModel: ChannelViewModel, onRetry: () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(top = Edge),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Gap)) {
        when {
            pageModel.loading -> LoadingIndicator()
            pageModel.failed -> {
                Text(stringResource(R.string.load_error_message))
                Button(onClick = onRetry) { Text(stringResource(R.string.retry)) }
            }
            pageModel.items.isEmpty() -> Text(stringResource(R.string.collection_empty))
        }
    }
}

@Composable
internal fun MediaRow(image: String?, title: String, details: String, duration: Long? = null, isLive: Boolean = false) {
    Row(Modifier.fillMaxWidth().padding(horizontal = RowHorizontalPadding, vertical = RowVerticalPadding), horizontalArrangement = Arrangement.spacedBy(Edge), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(Cover).aspectRatio(16f / 9f).clip(MaterialTheme.shapes.large).background(MaterialTheme.colorScheme.surfaceContainerHigh)) {
            AsyncImage(image, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
            // The live badge takes the length's place, since a stream has none, as on the cards.
            if (isLive) {
                LiveBadge(stringResource(R.string.live_badge), Modifier.align(Alignment.BottomEnd).padding(Gap))
            } else duration?.let {
                Surface(color = androidx.compose.ui.graphics.Color.Black.copy(alpha = 0.7f), contentColor = androidx.compose.ui.graphics.Color.White,
                    shape = MaterialTheme.shapes.small, modifier = Modifier.align(Alignment.BottomEnd).padding(Gap)) {
                    Text(dev.odest.some.player.formatTime(it * 1000), style = MaterialTheme.typography.labelSmall, modifier = Modifier.padding(horizontal = Gap, vertical = BadgeVerticalPadding))
                }
            }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
            Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(details, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun ShortTile(video: YouTubeVideo, modifier: Modifier, onClick: () -> Unit, onLongClick: () -> Unit) {
    Box(modifier.aspectRatio(9f / 16f).clip(RoundedCornerShape(Corner))
        .background(MaterialTheme.colorScheme.surfaceContainerHigh)
        .combinedClickable(onClick = onClick, onLongClick = onLongClick)) {
        AsyncImage(video.thumbnailUrl, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth()
            .background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.85f))))
            .padding(start = ShortTextPadding, end = ShortTextPadding, top = Group, bottom = ShortTextPadding),
        ) {
            Text(video.title, style = MaterialTheme.typography.titleSmall, color = Color.White, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A playlist beside its cover stack, square or horizontal as its cover is. A long press opens its menu. */
@Composable
private fun PlaylistTile(item: PlaylistInfoItem, modifier: Modifier, onClick: () -> Unit) {
    val square = isSquare(item.thumbnails)
    var menuOpen by remember { mutableStateOf(false) }
    if (menuOpen) {
        val menu = MenuCollection.Video(
            url = item.url,
            title = item.name,
            channelName = item.uploaderName?.takeIf { it.isNotBlank() },
            channelUrl = item.uploaderUrl?.takeIf { it.isNotBlank() },
            thumbnailUrl = item.thumbnails.maxByOrNull { it.height }?.url,
            videoCount = item.streamCount.takeIf { it >= 0 },
            squareThumbnail = square,
        )
        CollectionMenu(menu, onDismiss = { menuOpen = false })
    }
    Row(modifier.clip(RoundedCornerShape(Corner)).background(MaterialTheme.colorScheme.surfaceContainer)
        .combinedClickable(onClick = onClick, onLongClick = { menuOpen = true }).padding(horizontal = RowHorizontalPadding, vertical = RowVerticalPadding), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Edge)) {
        Box(Modifier.width(if (square) SquareCover else Cover).padding(top = StackStep * 2)) {
            Box(Modifier.matchParentSize().offset(y = -StackStep * 2).padding(horizontal = StackInset * 2)
                .clip(MaterialTheme.shapes.large).background(MaterialTheme.colorScheme.surfaceContainerHighest))
            Box(Modifier.matchParentSize().offset(y = -StackStep).padding(horizontal = StackInset)
                .clip(MaterialTheme.shapes.large).background(MaterialTheme.colorScheme.outlineVariant))
            Box(Modifier.fillMaxWidth().aspectRatio(if (square) 1f else 16f / 9f).clip(MaterialTheme.shapes.large)
                .background(MaterialTheme.colorScheme.surfaceContainerHigh)) {
                AsyncImage(item.thumbnails.maxByOrNull { it.height }?.url, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
            }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
            Text(item.name, style = MaterialTheme.typography.titleMedium, maxLines = 2,
                overflow = TextOverflow.Ellipsis)
            if (item.streamCount >= 0) {
                Text(stringResource(R.string.channel_video_count, item.streamCount),
                    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}
