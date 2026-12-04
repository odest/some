package dev.odest.remedia.ui.home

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
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.youtube.LiveStream

/**
 * The Home tab: streams that are live on YouTube now.
 *
 * @param emptyState Shown when nothing is live, filling the given modifier.
 * @param onOpenStream Called when a stream is tapped.
 */
@Composable
fun HomeScreen(
    contentPadding: PaddingValues,
    emptyState: @Composable (Modifier) -> Unit,
    onOpenStream: (LiveStream) -> Unit,
    viewModel: HomeViewModel = viewModel(),
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()
    val fillModifier = Modifier
        .fillMaxSize()
        .padding(contentPadding)
        .consumeWindowInsets(contentPadding)

    when (val state = uiState) {
        HomeUiState.Loading -> Loading(fillModifier)
        HomeUiState.Error -> LoadError(onRetry = viewModel::load, modifier = fillModifier)
        is HomeUiState.Loaded -> if (state.streams.isEmpty()) {
            emptyState(fillModifier)
        } else {
            LiveStreamList(
                state = state,
                contentPadding = contentPadding,
                onOpenStream = onOpenStream,
                onLoadMore = viewModel::loadMore,
            )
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
private const val KEY_FOOTER = "footer"

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun LoadMoreFooter(failed: Boolean, onRetry: () -> Unit) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (failed) {
            Button(onClick = onRetry) {
                Text(stringResource(R.string.retry))
            }
        } else {
            LoadingIndicator()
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

@Composable
private fun LoadError(onRetry: () -> Unit, modifier: Modifier) {
    Column(
        modifier = modifier.padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = stringResource(R.string.live_load_error),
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

@Composable
private fun LiveBadge(text: String, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier,
        color = MaterialTheme.colorScheme.error,
        contentColor = MaterialTheme.colorScheme.onError,
        shape = MaterialTheme.shapes.extraSmall,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp),
        )
    }
}
