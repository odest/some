package dev.odest.some.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.library.LocalVideo
import dev.odest.some.player.LikedVideo
import dev.odest.some.player.LikedVideos
import dev.odest.some.player.isLocal
import dev.odest.some.player.thumbnail
import dev.odest.some.player.toLikedVideo
import dev.odest.some.player.toLocalVideo
import dev.odest.some.player.toYouTubeVideo
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.library.LocalVideoMenu
import dev.odest.some.ui.library.rememberMediaDelete
import dev.odest.some.youtube.YouTubeVideo

private val Edge = 16.dp
private val GroupGap = 24.dp
private val ItemGap = 8.dp
private val RowGap = 2.dp
private val HeaderHeight = 48.dp
private val ActionHeight = 64.dp
private val CoverCorner = 32.dp

/**
 * The liked videos, as the liked songs' page shows its songs: the heart cover and the title, play
 * all and shuffle, and the videos, the latest liked first. YouTube videos and the device's own
 * share the list. A tap opens one video, as on a playlist's page.
 *
 * @param onOpen Opens the one video.
 * @param onPlayAll Plays the videos in the order given.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun LikedVideosScreen(
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpen: (LikedVideo) -> Unit,
    onPlayAll: (List<LikedVideo>) -> Unit,
) {
    val context = LocalContext.current
    val likedVideos = remember(context) { LikedVideos(context) }
    val liked by likedVideos.items.collectAsStateWithLifecycle(initialValue = null)
    val videos = remember(liked) { liked.orEmpty().asReversed() }
    BackHandler(onBack = onBack)
    val onDevice = stringResource(R.string.library_on_device)
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    var menuFile by remember { mutableStateOf<LocalVideo?>(null) }
    // Asked here rather than in the menu, which closes while the system asks. A deleted video
    // can't be played any more, so its like goes with it.
    var deletingFile by remember { mutableStateOf<LocalVideo?>(null) }
    val deleteFile = rememberMediaDelete(onDeleted = {
        deletingFile?.let { likedVideos.set(it.toLikedVideo(), false) }
    })
    Surface(Modifier.fillMaxSize(), color = Color.Transparent, contentColor = MaterialTheme.colorScheme.onBackground) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(
                contentPadding = PaddingValues(
                    start = Edge, end = Edge,
                    top = CollectionContentTop, bottom = Edge + bottomPadding,
                ),
                verticalArrangement = Arrangement.spacedBy(RowGap),
                // The whole width scrolls, even beside the column the page keeps to.
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.fillMaxSize(),
            ) {
                item {
                    Column(
                        Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().padding(bottom = GroupGap),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        // Wide, as a playlist's cover of video frames is.
                        IconCover(
                            Icons.Filled.Favorite,
                            Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(CoverCorner)),
                        )
                        Text(
                            stringResource(R.string.library_liked_videos),
                            style = MaterialTheme.typography.headlineLargeEmphasized,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(top = GroupGap),
                        )
                        Row(
                            Modifier.fillMaxWidth().padding(top = GroupGap),
                            horizontalArrangement = Arrangement.spacedBy(ItemGap),
                        ) {
                            Button(
                                onClick = { onPlayAll(videos) },
                                enabled = videos.isNotEmpty(),
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.weight(1f).height(ActionHeight),
                            ) {
                                Icon(Icons.Filled.PlayArrow, null)
                                Spacer(Modifier.width(ItemGap))
                                Text(stringResource(R.string.home_music_play_all), style = MaterialTheme.typography.titleMedium)
                            }
                            FilledTonalIconButton(
                                onClick = { onPlayAll(videos.shuffled()) },
                                enabled = videos.isNotEmpty(),
                                shapes = IconButtonDefaults.shapes(),
                                modifier = Modifier.size(ActionHeight),
                            ) {
                                Icon(Icons.Filled.Shuffle, stringResource(R.string.music_shuffle))
                            }
                        }
                    }
                }
                if (videos.isNotEmpty()) {
                    item {
                        Row(Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().height(HeaderHeight), verticalAlignment = Alignment.CenterVertically) {
                            Text(stringResource(R.string.library_videos), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                            Text(
                                pluralStringResource(R.plurals.search_video_count, videos.size, videos.size),
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                } else if (liked != null) {
                    // Once the last like is taken back here; the Library shows no card without likes.
                    item {
                        EmptyState(
                            icon = Icons.Outlined.FavoriteBorder,
                            shape = MaterialShapes.Clover4Leaf,
                            title = stringResource(R.string.empty_title),
                            message = stringResource(R.string.library_liked_videos_empty),
                            modifier = Modifier.widthIn(max = ListMaxWidth).fillMaxWidth(),
                        )
                    }
                }
                itemsIndexed(videos, key = { _, video -> video.id }) { index, video ->
                    Surface(
                        shape = segmentedShape(index, videos.size),
                        color = MaterialTheme.colorScheme.surfaceContainer,
                        modifier = Modifier.widthIn(max = ListMaxWidth),
                    ) {
                        Box(
                            Modifier.combinedClickable(
                                onClick = { onOpen(video) },
                                onLongClick = {
                                    menuVideo = video.toYouTubeVideo()
                                    menuFile = video.toLocalVideo()
                                },
                            ),
                        ) {
                            MediaRow(
                                image = video.thumbnail,
                                title = video.title,
                                details = if (video.isLocal) onDevice else video.channelName.orEmpty(),
                                duration = video.durationSeconds,
                                isLive = video.isLive,
                            )
                        }
                    }
                }
            }
            CollectionToolbar(onBack)
            menuVideo?.let { VideoMenu(it, onDismiss = { menuVideo = null }) }
            menuFile?.let { file ->
                LocalVideoMenu(
                    video = file,
                    onDelete = {
                        deletingFile = file
                        deleteFile(file.uri, file.title)
                    },
                    onDismiss = { menuFile = null },
                )
            }
        }
    }
}
