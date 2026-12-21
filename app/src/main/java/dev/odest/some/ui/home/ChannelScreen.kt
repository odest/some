package dev.odest.some.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.ui.graphics.Color
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.SelectionOverlay
import dev.odest.some.ui.library.YouTubeVideoSelectionToolbar
import dev.odest.some.ui.library.rememberKeptSelection
import androidx.compose.animation.animateColorAsState
import dev.odest.some.ui.library.ClearSelectionOnChange
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.odest.some.ui.components.ShortTextPadding
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.CoverBadges
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.CoverRowHorizontalPadding
import dev.odest.some.ui.components.CoverRowVerticalPadding
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.LiveDot
import dev.odest.some.ui.components.OnImage
import dev.odest.some.ui.components.PlaylistStack
import dev.odest.some.ui.components.PrimaryActionHeight
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.rememberImageTextGradient
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import dev.odest.some.ui.components.PressedCoverCorner
import dev.odest.some.ui.components.IconButtonEdgeInset
import dev.odest.some.ui.components.rememberGridTitleLines
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import dev.odest.some.ui.components.ListMaxWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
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
private val Avatar = 80.dp
/** A video's or a horizontal playlist's cover beside its row's text. */
private val Cover = 140.dp
/** Between a live stream's dot and its viewers. */
private val LiveDotGap = 6.dp
/** The narrowest a Short gets in its grid: two side by side on a phone, more on wider windows. */
private val ShortMinWidth = 160.dp
/** The narrowest a playlist gets in its grid, as a Short: two side by side on a phone. */
private val PlaylistMinWidth = ShortMinWidth
/** A grid item's title, a little in from its cover's rounded edges, as on the shelves. */
private val GridTextInset = 4.dp

/** Tabs that list playlists rather than videos: podcasts, courses, and releases are playlists too. */
private val PlaylistTabs = setOf("podcasts", "courses", "albums", "playlists")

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
    // The videos selected in the tab shown; a live stream still on isn't, having no file to
    // download and being gone once it ends.
    val selection = rememberKeptSelection(url)
    val selecting = selection.active
    BackHandler {
        if (selecting) selection.clear() else onBack()
    }
    val channel = model.channel
    val tabs = channel?.tabs.orEmpty().filter { it.contentFilters.firstOrNull() in ShownTabs }
    val details = rememberVideoDetails()
    val pager = rememberPagerState { tabs.size.coerceAtLeast(1) }
    // A selection stays in its own tab.
    ClearSelectionOnChange(selection, pager.currentPage.toString())
    val shownModel: ChannelViewModel = if (pager.currentPage == 0) model else viewModel(key = "$url-tab-${pager.currentPage}")
    val shownSelectable = if (tabs.getOrNull(pager.currentPage)?.contentFilters?.firstOrNull() in PlaylistTabs) {
        emptyList()
    } else {
        YouTube.videos(shownModel.items).filter { !it.isLive }
    }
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
    var headerHeight by remember { mutableStateOf(Avatar + PrimaryActionHeight + GroupGap * 3) }
    Box(Modifier.fillMaxSize()) {
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)
        .nestedScroll(scrollBehavior.nestedScrollConnection)) {
        TwoRowsTopAppBar(
            title = { expanded ->
                if (expanded) {
                // In the same centred column as the tabs and the content on a wide window.
                Column(verticalArrangement = Arrangement.spacedBy(GroupGap),
                    modifier = Modifier.fillMaxWidth()
                        .onSizeChanged { headerHeight = with(density) { it.height.toDp() } }
                        .padding(end = ItemGap, bottom = GroupGap)
                        .wrapContentWidth()
                        .widthIn(max = ListMaxWidth)) {
                    val banner = channel?.banners?.maxByOrNull { it.height }?.url
                    banner?.let {
                        AsyncImage(it, null, contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxWidth().aspectRatio(3f).clip(RoundedCornerShape(ContainerCorner))
                                .background(MaterialTheme.colorScheme.surfaceContainerHighest))
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(RowLeadingGap)) {
                        AsyncImage(channel?.avatars?.maxByOrNull { it.height }?.url, null, contentScale = ContentScale.Crop,
                            modifier = Modifier.size(Avatar).clip(avatarShape(channel?.name.orEmpty(), url)).background(MaterialTheme.colorScheme.surfaceContainerHighest))
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(ItemGap)) {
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
                                modifier = Modifier.fillMaxWidth().height(PrimaryActionHeight),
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
                                modifier = Modifier.fillMaxWidth().height(PrimaryActionHeight),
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
                IconButton(onClick = onBack, shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier.padding(start = IconButtonEdgeInset)) {
                    Icon(Icons.AutoMirrored.Default.ArrowBack, stringResource(R.string.player_back))
                }
            },
            collapsedHeight = HeaderHeight + EdgePadding * 2,
            expandedHeight = headerHeight + HeaderHeight + EdgePadding * 2,
            windowInsets = WindowInsets(0),
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = MaterialTheme.colorScheme.surface,
                scrolledContainerColor = MaterialTheme.colorScheme.surface),
            scrollBehavior = scrollBehavior,
        )
        if (tabs.isNotEmpty()) {
            Column(Modifier.fillMaxWidth().padding(horizontal = EdgePadding).wrapContentWidth().widthIn(max = ListMaxWidth)) {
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
        HorizontalPager(
            state = pager,
            verticalAlignment = Alignment.Top,
            userScrollEnabled = !selecting,
            modifier = Modifier.fillMaxWidth().weight(1f),
        ) { tab ->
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
                val side = maxOf(EdgePadding, (maxWidth - ListMaxWidth) / 2)
                LazyVerticalGrid(
                    columns = GridCells.Adaptive(ShortMinWidth),
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = side, end = side,
                        top = EdgePadding, bottom = bottomPadding + EdgePadding),
                    horizontalArrangement = Arrangement.spacedBy(ItemGap),
                    verticalArrangement = Arrangement.spacedBy(ItemGap),
                ) {
                    itemsIndexed(videos, key = { _, video -> video.url }) { index, video ->
                        val toggle = { if (!video.isLive) selection.toggle(video.url) }
                        ShortTile(video, Modifier,
                            checked = video.url in selection.ids,
                            onClick = if (selecting) toggle else ({ onShort(videos, index) }),
                            onLongClick = if (selecting) toggle else ({ menuVideo = video }))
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
        if (filter in PlaylistTabs) {
            val playlists = pageModel.items.filterIsInstance<PlaylistInfoItem>()
            // Square frames only when every cover is square, as a podcast's or an album's own is,
            // so the covers in a row stay the same height.
            val squareFrames = playlists.isNotEmpty() && playlists.all { isSquare(it.thumbnails) }
            val gridState = rememberLazyGridState()
            val titleLines = rememberGridTitleLines(gridState)
            // In the same centred column as the Shorts.
            BoxWithConstraints(Modifier.fillMaxSize()) {
                val side = maxOf(EdgePadding, (maxWidth - ListMaxWidth) / 2)
                LazyVerticalGrid(
                    columns = GridCells.Adaptive(PlaylistMinWidth),
                    state = gridState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = side, end = side,
                        top = EdgePadding, bottom = bottomPadding + EdgePadding),
                    horizontalArrangement = Arrangement.spacedBy(ItemGap),
                    verticalArrangement = Arrangement.spacedBy(ItemGap),
                ) {
                    items(playlists, key = { it.url }) { item ->
                        PlaylistGridItem(item, squareFrames, titleLines, onClick = { onPlaylist(item.url) })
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
            contentPadding = PaddingValues(start = EdgePadding, end = EdgePadding,
                top = EdgePadding, bottom = bottomPadding + EdgePadding),
            verticalArrangement = Arrangement.spacedBy(SegmentGap),
            // The whole width scrolls, even beside the rows.
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            items(videos.indices.toList()) { index ->
                val video = videos[index]
                val checked = video.url in selection.ids
                // A live stream still on stays out of the selection.
                val toggle = { if (!video.isLive) selection.toggle(video.url) }
                val container by animateColorAsState(
                    if (checked) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer,
                    MaterialTheme.motionScheme.fastEffectsSpec(),
                    label = "video selection",
                )
                Surface(shape = segmentedShape(index, videos.size), color = container,
                    modifier = Modifier.widthIn(max = ListMaxWidth)) {
                    Box(
                        Modifier.semantics { selected = checked }.combinedClickable(
                            onClick = if (selecting) toggle else ({ onVideo(video) }),
                            onLongClick = if (selecting) toggle else ({ menuVideo = video }),
                        ),
                    ) {
                        MediaRow(video.thumbnailUrl, video.title,
                            details(if (filter == "livestreams")
                                video.copy(uploaded = video.uploaded?.removePrefix("Streamed live ")?.removePrefix("Streamed "))
                            else video), video.durationSeconds, video.isLive, checked = checked)
                    }
                }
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
    if (selecting) {
        Box(Modifier.align(Alignment.TopCenter).padding(EdgePadding)) {
            YouTubeVideoSelectionToolbar(selection, shownSelectable, partial = shownModel.next != null)
        }
    }
    }
    menuVideo?.let { video ->
        VideoMenu(
            video,
            onDismiss = { menuVideo = null },
            onSelect = if (video.isLive) null else ({ selection.toggle(video.url) }),
        )
    }
}

/** A tab's loading indicator, its error with a retry button, or that it is empty. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PageStatus(pageModel: ChannelViewModel, onRetry: () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(top = EdgePadding),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(ItemGap)) {
        when {
            pageModel.loading -> LoadingIndicator()
            pageModel.failed -> {
                Text(stringResource(R.string.load_error_message), style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                Button(onClick = onRetry) { Text(stringResource(R.string.retry)) }
            }
            pageModel.items.isEmpty() -> Text(stringResource(R.string.collection_empty), style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
internal fun MediaRow(image: Any?, title: String, details: String, duration: Long? = null, isLive: Boolean = false, checked: Boolean = false) {
    Row(Modifier.fillMaxWidth().padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding), horizontalArrangement = Arrangement.spacedBy(RowLeadingGap), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(Cover).aspectRatio(16f / 9f).clip(RoundedCornerShape(CoverCorner)).background(MaterialTheme.colorScheme.surfaceContainerHighest)) {
            AsyncImage(image, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
            CoverBadges(durationSeconds = duration, isLive = isLive)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
            Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (isLive) {
                    LiveDot()
                    Spacer(Modifier.width(LiveDotGap))
                }
                Text(details, style = MaterialTheme.typography.bodyMedium, color = if (checked) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        if (checked) Icon(Icons.Filled.CheckCircle, contentDescription = null)
    }
}

@Composable
private fun ShortTile(video: YouTubeVideo, modifier: Modifier, checked: Boolean, onClick: () -> Unit, onLongClick: () -> Unit) {
    Box(modifier.aspectRatio(9f / 16f).clip(RoundedCornerShape(CoverCorner))
        .background(MaterialTheme.colorScheme.surfaceContainerHighest)
        .semantics { selected = checked }
        .combinedClickable(onClick = onClick, onLongClick = onLongClick)) {
        AsyncImage(video.thumbnailUrl, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth()
            .background(rememberImageTextGradient())
            .padding(start = ShortTextPadding, end = ShortTextPadding, top = GroupGap, bottom = ShortTextPadding),
        ) {
            Text(video.title, style = MaterialTheme.typography.titleSmall, color = OnImage, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (checked) SelectionOverlay()
    }
}

/**
 * A playlist in a channel's grid, as on the Library's shelves: its cover stack with the number of
 * videos on it, and the title below, without a card around them. The tab says what kind of list it
 * is and the channel made it, so the title stands alone. The cover's frame is square when
 * [squareFrame], horizontal otherwise, with a square cover whole in the middle. A long press opens
 * its menu.
 */
@Composable
private fun PlaylistGridItem(item: PlaylistInfoItem, squareFrame: Boolean, titleLines: Int, onClick: () -> Unit) {
    val square = isSquare(item.thumbnails)
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val corner by animateDpAsState(if (pressed) PressedCoverCorner else CoverCorner,
        MaterialTheme.motionScheme.fastSpatialSpec(), label = "corner")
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
    Column(Modifier.clip(RoundedCornerShape(corner))
        .combinedClickable(interactionSource = interactions, indication = ripple(),
            onClick = onClick, onLongClick = { menuOpen = true })) {
        PlaylistStack(corner) {
            Box(Modifier.fillMaxWidth().aspectRatio(if (squareFrame) 1f else 16f / 9f).clip(RoundedCornerShape(corner))
                .background(MaterialTheme.colorScheme.surfaceContainerHighest)) {
                AsyncImage(item.thumbnails.maxByOrNull { it.height }?.url, null, contentScale = ContentScale.Crop,
                    modifier = if (square && !squareFrame) Modifier.fillMaxHeight().aspectRatio(1f).align(Alignment.Center)
                        else Modifier.fillMaxSize())
                CoverBadges(videoCount = item.streamCount.takeIf { it >= 0 })
            }
        }
        Text(item.name, style = MaterialTheme.typography.titleSmall, minLines = titleLines, maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = GridTextInset, end = GridTextInset, top = ItemGap))
    }
}
