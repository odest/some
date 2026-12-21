package dev.odest.some.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.HeroCoverCorner
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.PrimaryActionHeight
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.SaveButton
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.library.YouTubeVideoSelectionToolbar
import dev.odest.some.ui.library.rememberKeptSelection
import androidx.compose.animation.animateColorAsState
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.odest.some.ui.components.rememberVideoDetails
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.youtube.SavedKind
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeVideo

private val AuthorSize = 32.dp
/** A square cover's size, the same as a music album's. */
private val SquareCoverSize = 248.dp

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun VideoPlaylistScreen(
    url: String,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onVideo: (YouTubeVideo) -> Unit,
    onPlayAll: (List<YouTubeVideo>) -> Unit,
    onArtwork: (String?) -> Unit,
) {
    val model: ChannelViewModel = viewModel(key = url)
    LaunchedEffect(url) { if (model.playlist == null) model.load(url, 0, true) }
    val playlist = model.playlist
    val cover = playlist?.thumbnails?.maxByOrNull { it.height }?.url
    // A podcast's or an album's own cover is square; other playlists show a video's frame.
    val squareCover = playlist != null && isSquare(playlist.thumbnails)
    LaunchedEffect(cover) { onArtwork(cover) }
    val selection = rememberKeptSelection(url)
    val selecting = selection.active
    BackHandler {
        if (selecting) selection.clear() else onBack()
    }
    val openChannel = LocalOpenChannel.current
    val videos = YouTube.videos(model.items)
    val details = rememberVideoDetails()
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }

    Surface(Modifier.fillMaxSize(), color = Color.Transparent, contentColor = MaterialTheme.colorScheme.onSurface) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = EdgePadding, end = EdgePadding,
                    top = if (selecting) SectionSwitcherAreaHeight else CollectionContentTop, bottom = bottomPadding + EdgePadding),
                verticalArrangement = Arrangement.spacedBy(SegmentGap),
                // The whole width scrolls, even beside the column the page keeps to.
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                item {
                    Column(Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().padding(bottom = GroupGap - SegmentGap),
                        verticalArrangement = Arrangement.spacedBy(GroupGap)) {
                        AsyncImage(cover, null, contentScale = ContentScale.Crop,
                            modifier = (if (squareCover) Modifier.size(SquareCoverSize).align(Alignment.CenterHorizontally)
                                else Modifier.fillMaxWidth().aspectRatio(16f / 9f))
                                .clip(RoundedCornerShape(HeroCoverCorner))
                                .background(MaterialTheme.colorScheme.surfaceContainerHighest))
                        Column(verticalArrangement = Arrangement.spacedBy(ItemGap)) {
                            Text(playlist?.name.orEmpty(), style = MaterialTheme.typography.headlineLargeEmphasized)
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(EdgePadding)) {
                                Row(Modifier.weight(1f).heightIn(min = HeaderHeight)
                                    .clickable { playlist?.uploaderUrl?.takeIf { it.isNotBlank() }?.let(openChannel) },
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
                                    AsyncImage(playlist?.uploaderAvatars?.maxByOrNull { it.height }?.url,
                                        null, contentScale = ContentScale.Crop,
                                        modifier = Modifier.size(AuthorSize).clip(CircleShape)
                                            .background(MaterialTheme.colorScheme.surfaceContainerHighest))
                                    Text(stringResource(R.string.channel_by, playlist?.uploaderName.orEmpty()),
                                        style = MaterialTheme.typography.titleSmall,
                                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                                playlist?.streamCount?.takeIf { it >= 0 }?.let {
                                    Text(stringResource(R.string.channel_video_count, it),
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            }
                        }
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
                            Button(onClick = { model.playAll(url, onReady = onPlayAll) },
                                enabled = !selecting && videos.isNotEmpty() && !model.loading,
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.weight(1f).height(PrimaryActionHeight)) {
                                Icon(Icons.Default.PlayArrow, null)
                                Spacer(Modifier.width(ItemGap))
                                Text(stringResource(R.string.home_music_play_all), style = MaterialTheme.typography.titleMedium)
                            }
                            FilledTonalIconButton(onClick = { model.playAll(url) { onPlayAll(it.shuffled()) } },
                                enabled = !selecting && videos.isNotEmpty() && !model.loading,
                                shapes = IconButtonDefaults.shapes(),
                                modifier = Modifier.size(PrimaryActionHeight)) {
                                Icon(Icons.Default.Shuffle, stringResource(R.string.music_shuffle))
                            }
                            SaveButton(
                                SavedCollection(SavedKind.VIDEO, url, playlist?.name.orEmpty(),
                                    playlist?.uploaderName, cover,
                                    videoCount = playlist?.streamCount?.takeIf { it >= 0 },
                                    squareThumbnail = squareCover,
                                    channelUrl = playlist?.uploaderUrl?.takeIf { it.isNotBlank() }),
                                Modifier.size(PrimaryActionHeight),
                                enabled = videos.isNotEmpty() && !model.loading)
                        }
                    }
                }
                itemsIndexed(videos, key = { _, video -> video.url }) { index, video ->
                    val checked = video.url in selection.ids
                    val toggle = { selection.toggle(video.url) }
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
                            MediaRow(video.thumbnailUrl, video.title, details(video), video.durationSeconds, video.isLive, checked = checked)
                        }
                    }
                }
                if (model.next != null && !model.loading && !model.failed) {
                    item { LaunchedEffect(model.items.size) { model.load(url, 0, true, true) } }
                }
                if (model.loading || model.failed || model.items.isEmpty()) {
                    item {
                        Column(Modifier.fillMaxWidth().padding(top = EdgePadding),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(ItemGap)) {
                            when {
                                model.loading -> LoadingIndicator()
                                model.failed -> {
                                    Text(stringResource(R.string.load_error_message), style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    Button(onClick = { model.load(url, 0, true, model.items.isNotEmpty()) }) {
                                        Text(stringResource(R.string.retry))
                                    }
                                }
                                else -> Text(stringResource(R.string.collection_empty), style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        }
                    }
                }
            }
            if (selecting) {
                Box(Modifier.align(Alignment.TopCenter).padding(EdgePadding)) {
                    YouTubeVideoSelectionToolbar(selection, videos, partial = model.next != null)
                }
            } else {
                CollectionToolbar(onBack)
            }
            menuVideo?.let { video ->
                VideoMenu(video, onDismiss = { menuVideo = null }, onSelect = { selection.toggle(video.url) })
            }
        }
    }
}
