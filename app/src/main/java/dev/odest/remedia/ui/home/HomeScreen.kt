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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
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

/** What the Home tab shows, in switcher order. */
private enum class HomeSection(override val label: Int, override val icon: ImageVector) : PagerSection {
    VIDEOS(R.string.home_videos, Icons.Outlined.SmartDisplay),
    MUSIC(R.string.home_music, Icons.Outlined.MusicNote),
}

/**
 * The Home tab: streams that are live on YouTube now, and the music trending there, side by side
 * in a [SectionPager].
 *
 * @param emptyState Shown when nothing is live, filling the given modifier.
 * @param onOpenStream Called when a stream is tapped.
 * @param onPlayTrack Called when a trending song is tapped.
 */
@Composable
fun HomeScreen(
    contentPadding: PaddingValues,
    emptyState: @Composable (Modifier) -> Unit,
    onOpenStream: (LiveStream) -> Unit,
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
            HomeSection.VIDEOS -> {
                val live by viewModel.uiState.collectAsStateWithLifecycle()
                when (val state = live) {
                    HomeUiState.Loading -> Loading(fill)
                    HomeUiState.Error -> LoadError(R.string.live_load_error, onRetry = viewModel::load, modifier = fill)
                    is HomeUiState.Loaded -> if (state.streams.isEmpty()) {
                        emptyState(fill)
                    } else {
                        LiveStreamList(
                            state = state,
                            contentPadding = PaddingValues(top = SectionSwitcherAreaHeight, bottom = bottomPadding),
                            onOpenStream = onOpenStream,
                            onLoadMore = viewModel::loadMore,
                        )
                    }
                }
            }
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
private const val CONTENT_TYPE_SONG = "song"
private const val KEY_FOOTER = "footer"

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
