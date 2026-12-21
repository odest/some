package dev.odest.some.ui.home

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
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
import androidx.compose.material.icons.filled.WatchLater
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material.icons.outlined.WatchLater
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.library.LocalVideo
import dev.odest.some.player.KeptVideo
import dev.odest.some.player.LikedVideos
import dev.odest.some.player.VideoList
import dev.odest.some.player.WatchLater
import dev.odest.some.player.isLocal
import dev.odest.some.player.thumbnail
import dev.odest.some.player.toKeptVideo
import dev.odest.some.player.toLocalVideo
import dev.odest.some.player.toYouTubeVideo
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeroCoverCorner
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.PrimaryActionHeight
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.VideoMenu
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.library.LocalVideoMenu
import dev.odest.some.ui.library.KeptSelection
import dev.odest.some.ui.library.KeptVideoSelectionToolbar
import dev.odest.some.ui.library.ListRemoval
import dev.odest.some.ui.library.action
import dev.odest.some.ui.library.rememberKeptSelection
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import androidx.compose.animation.animateColorAsState
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.odest.some.ui.library.rememberMediaDelete
import dev.odest.some.youtube.YouTubeVideo
import androidx.compose.foundation.background
import androidx.compose.material.icons.automirrored.filled.PlaylistPlay
import androidx.compose.runtime.LaunchedEffect
import dev.odest.some.library.VideoPlaylists
import dev.odest.some.ui.library.PlaylistOptionsButton
import dev.odest.some.ui.library.videoCover
import androidx.compose.ui.platform.LocalConfiguration
import dev.odest.some.library.KeptVideoSort
import dev.odest.some.library.ListOrder
import dev.odest.some.library.OrderedList
import dev.odest.some.library.sortKeptVideos
import dev.odest.some.ui.library.SortButton
import dev.odest.some.ui.library.keptVideoSortLabel
import dev.odest.some.ui.library.rememberListOrder
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** The app's own lists of videos, each with a card on the Library's saved shelf and a page. */
enum class VideoListKind(
    @param:StringRes val title: Int,
    @param:StringRes val emptyMessage: Int,
    val coverIcon: ImageVector,
    val emptyIcon: ImageVector,
) {
    LIKED(R.string.library_liked_videos, R.string.library_liked_videos_empty, Icons.Filled.Favorite, Icons.Outlined.FavoriteBorder),
    WATCH_LATER(R.string.library_watch_later, R.string.library_watch_later_empty, Icons.Filled.WatchLater, Icons.Outlined.WatchLater),
    ;

    /** Where the order chosen for the list is kept. */
    val orderedList: OrderedList
        get() = when (this) {
            LIKED -> OrderedList.LIKED_VIDEOS
            WATCH_LATER -> OrderedList.WATCH_LATER
        }

    fun store(context: Context): VideoList = when (this) {
        LIKED -> LikedVideos(context)
        WATCH_LATER -> WatchLater(context)
    }

    /** What taking selected videos out of the list is called. */
    @get:StringRes
    val removeLabel: Int
        get() = when (this) {
            LIKED -> R.string.music_unlike
            WATCH_LATER -> R.string.video_watch_later_remove
        }
}

/** A list of videos with a page of its own, opened over the tabs. */
@Serializable
sealed interface VideoListRoute {
    /** One of the app's own lists. */
    @Serializable
    @SerialName("own")
    data class Own(val kind: VideoListKind) : VideoListRoute

    /** A playlist made in the app. */
    @Serializable
    @SerialName("playlist")
    data class Playlist(val id: String) : VideoListRoute
}

/**
 * One of the app's lists of videos, as the liked songs' page shows its songs: the list's icon as
 * the cover and its title, play all and shuffle, and the videos, the latest added first unless
 * another order was chosen. YouTube
 * videos and the device's own share the liked list. A tap opens one video, as on a playlist's page.
 *
 * @param onOpen Opens the one video.
 * @param onPlayAll Plays the videos in the order given.
 */
@Composable
internal fun VideoListScreen(
    kind: VideoListKind,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpen: (KeptVideo) -> Unit,
    onPlayAll: (List<KeptVideo>) -> Unit,
) {
    val context = LocalContext.current
    val store = remember(context, kind) { kind.store(context) }
    val items by store.items.collectAsStateWithLifecycle(initialValue = null)
    VideoListPage(
        title = stringResource(kind.title),
        cover = { IconCover(kind.coverIcon, it) },
        videos = items,
        orderedList = kind.orderedList,
        defaultOrder = ListOrder(KeptVideoSort.RECENT),
        emptyIcon = kind.emptyIcon,
        emptyMessage = stringResource(kind.emptyMessage),
        bottomPadding = bottomPadding,
        onBack = onBack,
        onOpen = onOpen,
        onPlayAll = onPlayAll,
        selection = rememberKeptSelection(kind),
        removal = ListRemoval(kind.removeLabel) { videos -> store.set(videos, false) },
        showLike = kind != VideoListKind.LIKED,
        showWatchLater = kind != VideoListKind.WATCH_LATER,
    )
}

/**
 * A video playlist made in the app, as the app's own lists show theirs: its first video's
 * thumbnail as the cover, play all and shuffle, and the videos, the first added first unless
 * another order was chosen. A video's menu takes it out. Its options rename or delete it; once it is deleted, the page closes.
 */
@Composable
internal fun VideoPlaylistScreen(
    id: String,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpen: (KeptVideo) -> Unit,
    onPlayAll: (List<KeptVideo>) -> Unit,
) {
    val context = LocalContext.current
    val store = remember(context) { VideoPlaylists(context) }
    val playlists by store.playlists.collectAsStateWithLifecycle(initialValue = null)
    val playlist = playlists?.firstOrNull { it.id == id }
    val gone = playlists != null && playlist == null
    LaunchedEffect(gone) { if (gone) onBack() }
    if (playlist == null) return
    VideoListPage(
        title = playlist.name,
        cover = { modifier ->
            val model = playlist.videoCover()
            if (model == null) {
                IconCover(Icons.AutoMirrored.Filled.PlaylistPlay, modifier)
            } else {
                CoverImage(model, modifier.background(MaterialTheme.colorScheme.surfaceContainerHighest))
            }
        },
        videos = playlist.items,
        orderedList = OrderedList.VIDEO_PLAYLIST,
        defaultOrder = ListOrder(KeptVideoSort.RECENT, reversed = true),
        emptyIcon = Icons.AutoMirrored.Filled.PlaylistPlay,
        emptyMessage = stringResource(R.string.playlist_empty),
        bottomPadding = bottomPadding,
        onBack = onBack,
        onOpen = onOpen,
        onPlayAll = onPlayAll,
        selection = rememberKeptSelection(id),
        removal = ListRemoval(R.string.playlist_remove) { videos -> store.set(id, videos, false) },
        onRemove = { video -> store.set(id, video, false) },
        toolbarAction = {
            PlaylistOptionsButton(
                name = playlist.name,
                onRename = { store.rename(id, it) },
                onDelete = { store.delete(id) },
            )
        },
    )
}

/**
 * Forgets a video whose file was deleted, which can't be played any more: it leaves the liked
 * videos and every playlist.
 */
internal fun forgetDeletedVideo(context: Context, video: KeptVideo) = forgetDeletedVideos(context, listOf(video))

/** Forgets videos whose files were deleted, as [forgetDeletedVideo] does one. */
internal fun forgetDeletedVideos(context: Context, videos: List<KeptVideo>) {
    if (videos.isEmpty()) return
    LikedVideos(context).set(videos, false)
    VideoPlaylists(context).removeEverywhere(videos.map { it.id })
}

/**
 * A page of videos kept in the app: the [cover], wide as a playlist's cover of video frames is, and
 * the [title], play all and shuffle, and the videos in the order chosen for [orderedList], which
 * play all follows. While there are none, it says what will show there.
 *
 * @param videos The videos, oldest first, or null until they have been read.
 * @param removal Takes selected videos out of the list.
 * @param showLike Whether the selection can be liked, which the liked videos' page leaves to [removal].
 * @param showWatchLater Whether the selection can be saved to watch later, which that list's page
 *   leaves to [removal].
 * @param onRemove Takes a video out of the list from its menu, or null where the menu can't.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun VideoListPage(
    title: String,
    cover: @Composable (Modifier) -> Unit,
    videos: List<KeptVideo>?,
    orderedList: OrderedList,
    defaultOrder: ListOrder<KeptVideoSort>,
    emptyIcon: ImageVector,
    emptyMessage: String,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpen: (KeptVideo) -> Unit,
    onPlayAll: (List<KeptVideo>) -> Unit,
    selection: KeptSelection,
    removal: ListRemoval<KeptVideo>,
    showLike: Boolean = true,
    showWatchLater: Boolean = true,
    onRemove: ((KeptVideo) -> Unit)? = null,
    toolbarAction: @Composable () -> Unit = {},
) {
    val context = LocalContext.current
    // Shown once the order has been read too, so the list doesn't jump from one order to another.
    val orderState = rememberListOrder(orderedList, KeptVideoSort.entries, defaultOrder)
    val order = orderState.order
    val locales = LocalConfiguration.current.locales
    val ordered = remember(videos, order, locales) {
        if (videos == null || order == null) null
        else sortKeptVideos(videos, order, KeptVideo::title, KeptVideo::channelName, KeptVideo::durationSeconds)
    }
    val shown = ordered.orEmpty()
    val selecting = selection.active
    BackHandler {
        if (selecting) selection.clear() else onBack()
    }
    val onDevice = stringResource(R.string.library_on_device)
    var menuVideo by remember { mutableStateOf<YouTubeVideo?>(null) }
    var menuFile by remember { mutableStateOf<LocalVideo?>(null) }
    // The video as the list keeps it, for taking it out from either menu.
    var menuItem by remember { mutableStateOf<KeptVideo?>(null) }
    val removeMenuItem = onRemove?.let { remove -> { menuItem?.let(remove); Unit } }
    // Asked here rather than in the menu, which closes while the system asks.
    var deletingFile by remember { mutableStateOf<LocalVideo?>(null) }
    val deleteFile = rememberMediaDelete(onDeleted = {
        deletingFile?.let { forgetDeletedVideo(context, it.toKeptVideo()) }
    })
    Surface(Modifier.fillMaxSize(), color = Color.Transparent, contentColor = MaterialTheme.colorScheme.onSurface) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(
                contentPadding = PaddingValues(
                    start = EdgePadding, end = EdgePadding,
                    top = if (selecting) SectionSwitcherAreaHeight else CollectionContentTop,
                    bottom = EdgePadding + bottomPadding,
                ),
                verticalArrangement = Arrangement.spacedBy(SegmentGap),
                // The whole width scrolls, even beside the column the page keeps to.
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.fillMaxSize(),
            ) {
                item {
                    Column(
                        // With the gap between the rows, 24 dp above the videos.
                        Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().padding(bottom = GroupGap - SegmentGap),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        cover(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(HeroCoverCorner)))
                        Text(
                            title,
                            style = MaterialTheme.typography.headlineLargeEmphasized,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(top = GroupGap),
                        )
                        // How many videos, below the title as on a playlist's page.
                        if (shown.isNotEmpty()) {
                            Text(
                                pluralStringResource(R.plurals.search_video_count, shown.size, shown.size),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                textAlign = TextAlign.Center,
                                modifier = Modifier.padding(top = ItemGap),
                            )
                        }
                        Row(
                            Modifier.fillMaxWidth().padding(top = GroupGap),
                            horizontalArrangement = Arrangement.spacedBy(ItemGap),
                        ) {
                            Button(
                                onClick = { onPlayAll(shown) },
                                enabled = !selecting && shown.isNotEmpty(),
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.weight(1f).height(PrimaryActionHeight),
                            ) {
                                Icon(Icons.Filled.PlayArrow, null)
                                Spacer(Modifier.width(ItemGap))
                                Text(stringResource(R.string.home_music_play_all), style = MaterialTheme.typography.titleMedium)
                            }
                            FilledTonalIconButton(
                                onClick = { onPlayAll(shown.shuffled()) },
                                enabled = !selecting && shown.isNotEmpty(),
                                shapes = IconButtonDefaults.shapes(),
                                modifier = Modifier.size(PrimaryActionHeight),
                            ) {
                                Icon(Icons.Filled.Shuffle, stringResource(R.string.music_shuffle))
                            }
                        }
                    }
                }
                if (shown.isEmpty() && ordered != null) {
                    item {
                        EmptyState(
                            icon = emptyIcon,
                            shape = MaterialShapes.Clover4Leaf,
                            title = stringResource(R.string.empty_title),
                            message = emptyMessage,
                            modifier = Modifier.widthIn(max = ListMaxWidth).fillMaxWidth(),
                        )
                    }
                }
                itemsIndexed(shown, key = { _, video -> video.id }) { index, video ->
                    val checked = video.id in selection.ids
                    val toggle = { selection.toggle(video.id) }
                    val container by animateColorAsState(
                        if (checked) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer,
                        MaterialTheme.motionScheme.fastEffectsSpec(),
                        label = "video selection",
                    )
                    Surface(
                        shape = segmentedShape(index, shown.size),
                        color = container,
                        modifier = Modifier.widthIn(max = ListMaxWidth),
                    ) {
                        Box(
                            Modifier.semantics { selected = checked }.combinedClickable(
                                onClick = if (selecting) toggle else ({ onOpen(video) }),
                                onLongClick = if (selecting) toggle else ({
                                    menuItem = video
                                    menuVideo = video.toYouTubeVideo()
                                    menuFile = video.toLocalVideo()
                                }),
                            ),
                        ) {
                            MediaRow(
                                checked = checked,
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
            if (selecting) {
                Box(Modifier.align(Alignment.TopCenter).padding(EdgePadding)) {
                    KeptVideoSelectionToolbar(
                        selection = selection,
                        videos = ordered,
                        primary = removal::action,
                        showLike = showLike,
                        showWatchLater = showWatchLater,
                    )
                }
            } else CollectionToolbar(onBack) {
                // Icon buttons side by side, their touch targets meeting.
                Row {
                    // Only once there is something to order.
                    if (order != null && shown.size > 1) {
                        SortButton(KeptVideoSort.entries, order, { keptVideoSortLabel(it) }, orderState.onOrder)
                    }
                    toolbarAction()
                }
            }
            val selectMenuItem = { menuItem?.let { selection.toggle(it.id) }; Unit }
            menuVideo?.let {
                VideoMenu(it, onDismiss = { menuVideo = null }, onRemoveFromPlaylist = removeMenuItem, onSelect = selectMenuItem)
            }
            menuFile?.let { file ->
                LocalVideoMenu(
                    video = file,
                    onDelete = {
                        deletingFile = file
                        deleteFile(file.uri, file.title)
                    },
                    onDismiss = { menuFile = null },
                    onRemoveFromPlaylist = removeMenuItem,
                    onSelect = selectMenuItem,
                )
            }
        }
    }
}
