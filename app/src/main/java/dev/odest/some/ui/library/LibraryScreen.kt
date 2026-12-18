package dev.odest.some.ui.library

import android.content.pm.PackageManager
import android.net.Uri
import android.text.format.Formatter
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.automirrored.outlined.QueueMusic
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.LibraryAdd
import androidx.compose.material.icons.outlined.RemoveCircleOutline
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.VideoLibrary
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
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
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.graphics.shapes.RoundedPolygon
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.library.LocalMedia
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLikedSong
import dev.odest.some.ui.components.rememberLike
import dev.odest.some.ui.components.rememberVideoLike
import dev.odest.some.player.toKeptVideo
import dev.odest.some.ui.home.VideoListKind
import androidx.compose.material.icons.filled.Favorite
import dev.odest.some.library.LocalSong
import dev.odest.some.library.LocalVideo
import dev.odest.some.player.formatTime
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.ScrollToTopOnReselect
import dev.odest.some.ui.components.SectionPager
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.TrackRowEnding
import dev.odest.some.ui.components.VideoCard
import dev.odest.some.ui.components.VideoCardGap
import dev.odest.some.ui.components.rememberGridTitleLines
import dev.odest.some.ui.components.VideoCardMinWidth
import dev.odest.some.ui.music.MusicViewModel
import dev.odest.some.ui.components.currentTrackSemantics
import dev.odest.some.ui.components.musicRowColor
import dev.odest.some.ui.components.musicRowSupportingColor
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.home.CollectionMenu
import dev.odest.some.ui.home.CollectionShelf
import dev.odest.some.ui.home.MenuCollection
import dev.odest.some.ui.home.EmptyShelf
import dev.odest.some.ui.home.LocalOpenVideoPlaylist
import dev.odest.some.ui.home.NewShelfItem
import dev.odest.some.ui.home.VideoListRoute
import dev.odest.some.ui.home.forgetDeletedSong
import dev.odest.some.ui.home.forgetDeletedVideo
import dev.odest.some.library.MusicPlaylists
import dev.odest.some.library.VideoPlaylists
import androidx.compose.material.icons.automirrored.filled.QueueMusic
import dev.odest.some.ui.home.ShelfHeader
import dev.odest.some.ui.home.VideoShelf
import dev.odest.some.ui.home.fullBleed
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.youtube.SavedCollection
import dev.odest.some.youtube.SavedCollections
import dev.odest.some.youtube.SavedKind
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.ui.res.pluralStringResource
import androidx.activity.compose.BackHandler
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material.icons.automirrored.filled.PlaylistPlay
import androidx.compose.foundation.lazy.grid.itemsIndexed as gridItemsIndexed
import dev.odest.some.ui.home.CollectionGridItem
import dev.odest.some.ui.home.CollectionGridMinWidth
import kotlinx.coroutines.launch

/** The kinds of media the Library tab shows, in switcher order. */
private enum class LibrarySection(override val label: Int, override val icon: ImageVector) : PagerSection {
    MUSIC(R.string.library_music, Icons.Outlined.MusicNote),
    VIDEOS(R.string.library_videos, Icons.Outlined.SmartDisplay),
}

/**
 * The Library tab: the videos and music on the device, each behind its own read permission, side
 * by side in a [SectionPager]. The lists reload whenever the screen resumes, so new files and newly
 * granted access show up. A long press on a file opens its menu: sharing and deleting it, and for
 * a song, queueing it.
 *
 * @param onOpenVideo Called when a video is tapped.
 * @param onPlayMusic Called when a song is tapped, with the whole list and the tapped song's index.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LibraryScreen(
    contentPadding: PaddingValues,
    onOpenVideo: (Uri) -> Unit,
    onPlayMusic: (songs: List<LocalSong>, index: Int) -> Unit,
    onOpenCollection: suspend (MusicCollection) -> Unit,
    onOpenLiked: () -> Unit,
    onOpenMusicPlaylist: (String) -> Unit,
    onOpenVideoList: (VideoListRoute) -> Unit,
    viewModel: LibraryViewModel = viewModel(),
    currentMusicUri: Uri? = null,
) {
    val context = LocalContext.current
    // What was saved from YouTube Music and YouTube, the latest first, each on its own side.
    val savedStore = remember(context) { SavedCollections(context) }
    val saved by savedStore.items.collectAsStateWithLifecycle(initialValue = emptyList())
    val savedMusic = remember(saved) {
        saved.filter { it.kind == SavedKind.MUSIC }.asReversed()
            .map { MusicCollection(it.id, it.title, it.subtitle, it.thumbnailUrl) }
    }
    val savedVideos = remember(saved) { saved.filter { it.kind == SavedKind.VIDEO }.asReversed() }
    // The liked songs lead the playlists as one card, even while nothing is liked, so where they
    // go is known from the start; their page says so while it is empty.
    val likedStore = remember(context) { LikedSongs(context) }
    val liked by likedStore.items.collectAsStateWithLifecycle(initialValue = emptyList())
    val likedTitle = stringResource(R.string.library_liked_songs)
    val likedSubtitle = pluralStringResource(R.plurals.collection_count, liked.size, liked.size)
    val likedCard = MusicCollection(LIKED_ID, likedTitle, likedSubtitle, null)
    // The app's own video lists, the liked ones and watch later, lead the video playlists the same way.
    val videoListCards = VideoListKind.entries.map { rememberVideoListCard(it) }
    val openVideoPlaylist = LocalOpenVideoPlaylist.current
    val scope = rememberCoroutineScope()
    val savedTitle = stringResource(R.string.library_saved)
    // The side whose saved collections show all at once, as a section's arrow in Search does, or
    // null for the shelves. Back returns to them.
    var allSaved by rememberSaveable { mutableStateOf<SavedKind?>(null) }
    // The same for the playlists of one side.
    var allPlaylists by rememberSaveable { mutableStateOf<SavedKind?>(null) }
    BackHandler(enabled = allSaved != null || allPlaylists != null) {
        allSaved = null
        allPlaylists = null
    }
    val openMusic: (MusicCollection) -> Unit = {
        if (it.playlistId == LIKED_ID) onOpenLiked() else scope.launch { onOpenCollection(it) }
    }
    val showAllButton: (() -> Unit) -> @Composable () -> Unit = { onClick ->
        {
            FilledTonalIconButton(onClick = onClick, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.AutoMirrored.Filled.ArrowForward, stringResource(R.string.search_music_show_all))
            }
        }
    }
    val showAll: (SavedKind) -> @Composable () -> Unit = { kind -> showAllButton { allSaved = kind } }
    var savedMenu by remember { mutableStateOf<MenuCollection?>(null) }
    // The playlists made here, each side kept on the device.
    val musicPlaylistsStore = remember(context) { MusicPlaylists(context) }
    val musicPlaylists by musicPlaylistsStore.playlists.collectAsStateWithLifecycle(initialValue = emptyList())
    val videoPlaylistsStore = remember(context) { VideoPlaylists(context) }
    val videoPlaylists by videoPlaylistsStore.playlists.collectAsStateWithLifecycle(initialValue = emptyList())
    var newPlaylistFor by rememberSaveable { mutableStateOf<SavedKind?>(null) }
    val playlistsTitle = stringResource(R.string.library_playlists)
    val newPlaylistLabel = stringResource(R.string.library_create_playlist)
    // Each playlist's cover by its card's ID; null while it is empty, for its icon to stand in.
    val musicCovers = remember(musicPlaylists) { musicPlaylists.associate { playlistId(it.id) to it.musicCover() } }
    val videoCovers = remember(videoPlaylists) { videoPlaylists.associate { playlistId(it.id) to it.videoCover() } }
    // The liked songs first, then the playlists made here, the newest first.
    val musicListCards = listOf(likedCard) + musicPlaylists.asReversed().map { playlist ->
        val count = playlist.items.size
        MusicCollection(playlistId(playlist.id), playlist.name, pluralStringResource(R.plurals.collection_count, count, count), null)
    }
    // The app's own video lists first, then the playlists made here, the newest first.
    val videoListCardsWithPlaylists = videoListCards + videoPlaylists.asReversed().map { playlist ->
        val count = playlist.items.size
        SavedCollection(SavedKind.VIDEO, playlistId(playlist.id), playlist.name, pluralStringResource(R.plurals.search_video_count, count, count), null)
    }
    // The music playlists as the grid of all of them takes them.
    val musicPlaylistItems = musicListCards.map { SavedCollection(SavedKind.MUSIC, it.playlistId, it.title, it.subtitle, null) }
    // The icon a list shows as its cover: always for the app's own, and for a playlist while it is empty.
    val musicPlaylistIcon: (String) -> ImageVector? = { id ->
        when {
            id == LIKED_ID -> Icons.Filled.Favorite
            musicCovers[id] == null -> Icons.AutoMirrored.Filled.QueueMusic
            else -> null
        }
    }
    val videoPlaylistIcon: (String) -> ImageVector? = { id ->
        videoListOf(id)?.coverIcon ?: if (videoCovers[id] == null) Icons.AutoMirrored.Filled.PlaylistPlay else null
    }
    val openMusicList: (String) -> Unit = { id ->
        if (id == LIKED_ID) onOpenLiked() else playlistOf(id)?.let(onOpenMusicPlaylist)
    }
    val openVideoList: (String) -> Unit = { id ->
        val own = videoListOf(id)
        if (own != null) onOpenVideoList(VideoListRoute.Own(own)) else playlistOf(id)?.let { onOpenVideoList(VideoListRoute.Playlist(it)) }
    }
    // Leads the playlists, so the shelf is never empty and a new one is a tap away.
    val newMusicPlaylist = NewShelfItem(newPlaylistLabel) { newPlaylistFor = SavedKind.MUSIC }
    val newVideoPlaylist = NewShelfItem(newPlaylistLabel) { newPlaylistFor = SavedKind.VIDEO }
    // The app's own lists and the playlists made here, then what was saved from YouTube Music.
    // The saved shelf shows even while nothing is saved, so that part of the Library is known
    // from the start.
    val musicShelf: @Composable () -> Unit = {
        Column {
            CollectionShelf(
                title = playlistsTitle,
                collections = musicListCards,
                opening = null,
                action = if (musicListCards.isEmpty()) null else showAllButton { allPlaylists = SavedKind.MUSIC },
                menuFor = { null },
                coverIcon = { musicPlaylistIcon(it.playlistId) },
                cover = { musicCovers[it.playlistId] },
                newItem = newMusicPlaylist,
                onPlay = { openMusicList(it.playlistId) },
            )
            Spacer(Modifier.height(ShelfGap))
            if (savedMusic.isEmpty()) {
                EmptyShelf(savedTitle, stringResource(R.string.library_saved_empty), Icons.Outlined.BookmarkBorder, wide = false)
            } else {
                CollectionShelf(
                    title = savedTitle,
                    collections = savedMusic,
                    opening = null,
                    action = showAll(SavedKind.MUSIC),
                    onPlay = openMusic,
                )
            }
        }
    }
    val videoShelf: @Composable () -> Unit = {
        Column {
            VideoShelf(
                title = playlistsTitle,
                videos = videoListCardsWithPlaylists,
                thumbnailUrl = { videoCovers[it.id] },
                videoTitle = SavedCollection::title,
                subtitle = SavedCollection::subtitle,
                onClick = { card -> openVideoList(card.id) },
                action = if (videoListCardsWithPlaylists.isEmpty()) null else showAllButton { allPlaylists = SavedKind.VIDEO },
                coverIcon = { videoPlaylistIcon(it.id) },
                newItem = newVideoPlaylist,
            )
            Spacer(Modifier.height(ShelfGap))
            if (savedVideos.isEmpty()) {
                EmptyShelf(savedTitle, stringResource(R.string.library_saved_empty), Icons.Outlined.BookmarkBorder, wide = true)
            } else {
                VideoShelf(
                    title = savedTitle,
                    videos = savedVideos,
                    thumbnailUrl = SavedCollection::thumbnailUrl,
                    videoTitle = SavedCollection::title,
                    subtitle = SavedCollection::subtitle,
                    onClick = { card -> openVideoPlaylist(card.id) },
                    onLongClick = { savedMenu = MenuCollection.of(it) },
                    action = showAll(SavedKind.VIDEO),
                )
            }
        }
    }
    newPlaylistFor?.let { kind ->
        NewPlaylistSheet(
            onCreate = { name ->
                if (kind == SavedKind.MUSIC) musicPlaylistsStore.create(name) else videoPlaylistsStore.create(name)
            },
            onDismiss = { newPlaylistFor = null },
        )
    }
    savedMenu?.let { CollectionMenu(it, onDismiss = { savedMenu = null }) }
    var videoGranted by remember { mutableStateOf(context.isGranted(LocalMedia.videoPermission)) }
    var musicGranted by remember { mutableStateOf(context.isGranted(LocalMedia.musicPermission)) }

    LifecycleResumeEffect(Unit) {
        videoGranted = context.isGranted(LocalMedia.videoPermission)
        musicGranted = context.isGranted(LocalMedia.musicPermission)
        viewModel.refresh(videos = videoGranted, music = musicGranted)
        onPauseOrDispose { }
    }

    // The padding goes inside the lists, so they scroll under what floats over them: the section
    // switcher at the top and the mini player at the bottom.
    val layoutDirection = LocalLayoutDirection.current
    val bottomPadding = contentPadding.calculateBottomPadding()

    var menuVideo by remember { mutableStateOf<LocalVideo?>(null) }
    var menuSong by remember { mutableStateOf<LocalSong?>(null) }
    // A deleted file can't be played from the liked ones or the playlists any more, so it leaves them.
    var deletingVideo by remember { mutableStateOf<LocalVideo?>(null) }
    val deleteVideo = rememberMediaDelete(onDeleted = {
        deletingVideo?.let { forgetDeletedVideo(context, it.toKeptVideo()) }
        viewModel.refresh(videos = true, music = false)
    })
    var deletingSong by remember { mutableStateOf<LocalSong?>(null) }
    val deleteSong = rememberMediaDelete(onDeleted = {
        deletingSong?.toLikedSong()?.let { forgetDeletedSong(context, it) }
        viewModel.refresh(videos = false, music = true)
    })

    SectionPager(
        sections = LibrarySection.entries,
        modifier = Modifier
            .fillMaxSize()
            .padding(
                start = contentPadding.calculateStartPadding(layoutDirection),
                top = contentPadding.calculateTopPadding(),
                end = contentPadding.calculateEndPadding(layoutDirection),
            )
            .consumeWindowInsets(contentPadding),
    ) { page ->
        when (LibrarySection.entries[page]) {
            LibrarySection.VIDEOS -> if (allPlaylists == SavedKind.VIDEO && videoListCardsWithPlaylists.isNotEmpty()) {
                AllSaved(
                    title = playlistsTitle,
                    isVideo = true,
                    items = videoListCardsWithPlaylists,
                    bottomPadding = bottomPadding,
                    onBack = { allPlaylists = null },
                    onOpen = { card -> openVideoList(card.id) },
                    iconFor = { videoPlaylistIcon(it.id) },
                    coverFor = { videoCovers[it.id] },
                    menuFor = { null },
                )
            } else if (allSaved == SavedKind.VIDEO && savedVideos.isNotEmpty()) {
                AllSaved(
                    title = savedTitle,
                    isVideo = true,
                    items = savedVideos,
                    bottomPadding = bottomPadding,
                    onBack = { allSaved = null },
                    onOpen = { openVideoPlaylist(it.id) },
                )
            } else if (!videoGranted) {
                AboveSaved(videoShelf, bottomPadding) { modifier ->
                    PermissionRequest(
                        permission = LocalMedia.videoPermission,
                        icon = Icons.Outlined.VideoLibrary,
                        title = stringResource(R.string.library_video_permission_title),
                        message = stringResource(R.string.library_video_permission),
                        onGranted = {
                            videoGranted = true
                            viewModel.refresh(videos = true, music = false)
                        },
                        modifier = modifier,
                    )
                }
            } else {
                val videos by viewModel.videos.collectAsStateWithLifecycle()
                when {
                    videos == null -> AboveSaved(videoShelf, bottomPadding) { Loading(it) }
                    videos!!.isEmpty() -> AboveSaved(videoShelf, bottomPadding) { modifier ->
                        LibraryEmpty(
                            icon = Icons.Outlined.VideoLibrary,
                            shape = MaterialShapes.Clover4Leaf,
                            message = stringResource(R.string.library_no_videos),
                            modifier = modifier,
                        )
                    }
                    else -> VideoGrid(
                        videos = videos!!,
                        bottomPadding = bottomPadding,
                        savedShelf = videoShelf,
                        onOpenVideo = onOpenVideo,
                        onLongClick = { menuVideo = it },
                    )
                }
            }
            LibrarySection.MUSIC -> if (allPlaylists == SavedKind.MUSIC && musicPlaylistItems.isNotEmpty()) {
                AllSaved(
                    title = playlistsTitle,
                    isVideo = false,
                    items = musicPlaylistItems,
                    bottomPadding = bottomPadding,
                    onBack = { allPlaylists = null },
                    onOpen = { openMusicList(it.id) },
                    iconFor = { musicPlaylistIcon(it.id) },
                    coverFor = { musicCovers[it.id] },
                    menuFor = { null },
                )
            } else if (allSaved == SavedKind.MUSIC && savedMusic.isNotEmpty()) {
                AllSaved(
                    title = savedTitle,
                    isVideo = false,
                    items = saved.filter { it.kind == SavedKind.MUSIC }.asReversed(),
                    bottomPadding = bottomPadding,
                    onBack = { allSaved = null },
                    onOpen = { openMusic(MusicCollection(it.id, it.title, it.subtitle, it.thumbnailUrl)) },
                )
            } else if (!musicGranted) {
                AboveSaved(musicShelf, bottomPadding) { modifier ->
                    PermissionRequest(
                        permission = LocalMedia.musicPermission,
                        icon = Icons.Outlined.LibraryMusic,
                        title = stringResource(R.string.library_music_permission_title),
                        message = stringResource(R.string.library_music_permission),
                        onGranted = {
                            musicGranted = true
                            viewModel.refresh(videos = false, music = true)
                        },
                        modifier = modifier,
                    )
                }
            } else {
                val music by viewModel.music.collectAsStateWithLifecycle()
                when {
                    music == null -> AboveSaved(musicShelf, bottomPadding) { Loading(it) }
                    music!!.isEmpty() -> AboveSaved(musicShelf, bottomPadding) { modifier ->
                        LibraryEmpty(
                            icon = Icons.Outlined.LibraryMusic,
                            shape = MaterialShapes.Clover4Leaf,
                            message = stringResource(R.string.library_no_music),
                            modifier = modifier,
                        )
                    }
                    else -> MusicList(
                        music = music!!,
                        bottomPadding = bottomPadding,
                        savedShelf = musicShelf,
                        currentMusicUri = currentMusicUri,
                        onPlayMusic = onPlayMusic,
                        onLongClick = { menuSong = it },
                    )
                }
            }
        }
    }

    menuVideo?.let { video ->
        LocalVideoMenu(
            video = video,
            onDelete = {
                deletingVideo = video
                deleteVideo(video.uri, video.title)
            },
            onDismiss = { menuVideo = null },
        )
    }
    menuSong?.let { song ->
        LocalSongMenu(
            song = song,
            onDelete = {
                deletingSong = song
                deleteSong(song.uri, song.title)
            },
            onDismiss = { menuSong = null },
        )
    }
}

/**
 * What can be done with a song on the device besides playing it: liking it, adding it to a
 * playlist, queueing, sharing and deleting it. The Library and the liked songs open the same menu.
 *
 * @param onDelete Asks to delete the song. The screen owns the asking, which outlives the menu.
 * @param onRemoveFromPlaylist Takes the song out of the playlist whose page the menu opened on, or
 *   null anywhere else.
 */
@Composable
internal fun LocalSongMenu(
    song: LocalSong,
    onDelete: () -> Unit,
    onDismiss: () -> Unit,
    onRemoveFromPlaylist: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    // The queue actions go to the same MusicViewModel as the player.
    val player: MusicViewModel = viewModel()
    val liked = remember(song) { song.toLikedSong() }
    val like = rememberLike(liked)
    // The playlists to add to open in the menu's place.
    var adding by remember { mutableStateOf(false) }
    if (adding && liked != null) {
        AddSongToPlaylistSheet(liked, onDismiss)
        return
    }
    LibraryMenu(
        title = song.title,
        subtitle = song.artist ?: stringResource(R.string.music_unknown_artist),
        actions = listOfNotNull(
            LibraryAction(like.icon, like.label) { like.toggle() },
            // The queue first, then the playlists, so the two kinds of list don't mix.
            LibraryAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next) { player.playNext(song) },
            LibraryAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue) { player.addToQueue(song) },
            liked?.let { LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) { adding = true } },
            onRemoveFromPlaylist?.let { LibraryAction(Icons.Outlined.RemoveCircleOutline, R.string.playlist_remove, onClick = it) },
            LibraryAction(Icons.Outlined.Share, R.string.track_share) { context.shareFile(song.uri, song.title, "audio/*") },
            LibraryAction(Icons.Outlined.Delete, R.string.library_delete, onClick = onDelete),
        ),
        onDismiss = onDismiss,
    ) {
        SongCover(song, coverShape(song.id), MenuCoverSize)
    }
}

/**
 * What can be done with a video on the device besides watching it: liking, adding it to a
 * playlist, sharing and deleting it. The Library and the liked videos open the same menu.
 *
 * @param onDelete Asks to delete the video. The screen owns the asking, which outlives the menu.
 * @param onRemoveFromPlaylist Takes the video out of the playlist whose page the menu opened on, or
 *   null anywhere else.
 */
@Composable
internal fun LocalVideoMenu(
    video: LocalVideo,
    onDelete: () -> Unit,
    onDismiss: () -> Unit,
    onRemoveFromPlaylist: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    val kept = remember(video) { video.toKeptVideo() }
    val like = rememberVideoLike(kept)
    // The playlists to add to open in the menu's place.
    var adding by remember { mutableStateOf(false) }
    if (adding) {
        AddVideoToPlaylistSheet(kept, onDismiss)
        return
    }
    LibraryMenu(
        title = video.title,
        // The liked videos don't keep a file's size.
        subtitle = video.sizeBytes.takeIf { it > 0 }?.let { Formatter.formatShortFileSize(context, it) },
        actions = listOfNotNull(
            LibraryAction(like.icon, like.label) { like.toggle() },
            LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) { adding = true },
            onRemoveFromPlaylist?.let { LibraryAction(Icons.Outlined.RemoveCircleOutline, R.string.playlist_remove, onClick = it) },
            LibraryAction(Icons.Outlined.Share, R.string.track_share) { context.shareFile(video.uri, video.title, "video/*") },
            LibraryAction(Icons.Outlined.Delete, R.string.library_delete, onClick = onDelete),
        ),
        onDismiss = onDismiss,
    ) {
        VideoMenuArt(video)
    }
}

private val MenuThumbnailWidth = 112.dp
private val MenuCoverSize = 64.dp

/** The video's frame in its menu, as the YouTube video menu shows its thumbnail. */
@Composable
private fun VideoMenuArt(video: LocalVideo) {
    Box(
        modifier = Modifier
            .width(MenuThumbnailWidth)
            .aspectRatio(16f / 9f)
            .clip(MaterialTheme.shapes.large)
            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Outlined.Movie,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        AsyncImage(
            model = video.thumbnail,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}

private fun android.content.Context.isGranted(permission: String) =
    ContextCompat.checkSelfPermission(this, permission) == PackageManager.PERMISSION_GRANTED

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Loading(modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        LoadingIndicator()
    }
}

@Composable
private fun LibraryEmpty(icon: ImageVector, shape: RoundedPolygon, message: String, modifier: Modifier) {
    EmptyState(
        icon = icon,
        shape = shape,
        title = stringResource(R.string.empty_title),
        message = message,
        modifier = modifier,
    )
}

private const val CONTENT_TYPE_VIDEO = "video"
private const val CONTENT_TYPE_SONG = "song"
private const val CONTENT_TYPE_SAVED = "saved"

/**
 * Stands for the liked songs or videos among the saved collections, which no YouTube Music ID or
 * YouTube playlist URL can be.
 */
private const val LIKED_ID = "some:liked"

private const val PLAYLIST_PREFIX = "some:playlist:"

/** Stands for a playlist made in the app, which no YouTube ID can be, as [LIKED_ID] does. */
private fun playlistId(id: String) = PLAYLIST_PREFIX + id

/** The playlist made in the app a card's ID stands for, or null for any other list. */
private fun playlistOf(cardId: String) = cardId.takeIf { it.startsWith(PLAYLIST_PREFIX) }?.removePrefix(PLAYLIST_PREFIX)

/** Stands for one of the app's own video lists among the saved collections, as [LIKED_ID] does. */
private fun videoListId(kind: VideoListKind) = "some:${kind.name.lowercase()}"

/** The app's own video list a saved collection stands for, or null for a YouTube playlist. */
private fun videoListOf(id: String) = VideoListKind.entries.firstOrNull { videoListId(it) == id }

/** The card for one of the app's own video lists, shown even while the list is empty. */
@Composable
private fun rememberVideoListCard(kind: VideoListKind): SavedCollection {
    val context = LocalContext.current
    val store = remember(context, kind) { kind.store(context) }
    val items by store.items.collectAsStateWithLifecycle(initialValue = emptyList())
    val title = stringResource(kind.title)
    val subtitle = pluralStringResource(R.plurals.search_video_count, items.size, items.size)
    return SavedCollection(SavedKind.VIDEO, videoListId(kind), title, subtitle, null)
}

/** The content's distance from the sides, which the saved shelf reaches past to scroll edge to edge. */
private val Edge = 16.dp

/** Between the saved shelf and what is below it, as between shelves on Home. */
private val ShelfGap = 24.dp

/** Between the songs in their segmented group. */
private val SongRowGap = 2.dp

/**
 * The saved shelf at the top of a list, then a title for the files on the phone below it, so the
 * two don't run together.
 */
@Composable
private fun SavedHeader(shelf: @Composable () -> Unit, modifier: Modifier) {
    Column(modifier) {
        shelf()
        Spacer(Modifier.height(ShelfGap))
        ShelfHeader(stringResource(R.string.library_on_device))
    }
}

/**
 * The saved shelf above a state centred in the rest: asking for access, loading, or nothing on the
 * phone. The saved shelf doesn't need the access, so it shows anyway. The whole page scrolls, so on
 * a short screen the state below the shelf can still be reached.
 */
@Composable
private fun AboveSaved(shelf: @Composable () -> Unit, bottomPadding: Dp, content: @Composable (Modifier) -> Unit) {
    val scrollState = rememberScrollState()
    ScrollToTopOnReselect(scrollState)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // At least the page's height, so the spacers centre the state when there is room for it.
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(scrollState)
                .heightIn(min = maxHeight)
                .padding(top = SectionSwitcherAreaHeight, bottom = Edge + bottomPadding),
        ) {
            shelf()
            Spacer(Modifier.height(ShelfGap))
            ShelfHeader(stringResource(R.string.library_on_device))
            Spacer(Modifier.weight(1f))
            content(Modifier.fillMaxWidth())
            Spacer(Modifier.weight(1f))
        }
    }
}


/** Between covers side by side in the grid of saved albums and playlists, as in Search. */
private val CoverGridGap = 8.dp

/** The back button draws its icon 12 dp inside its touch target, so the icon lines up 16 dp from the edge. */
private val BackButtonInset = 4.dp

private val AllSavedHeaderHeight = 48.dp

/**
 * Every saved collection of one side at once, as a section's arrow in Search shows all its
 * results: covers for music, playlist cards for video, as many columns as fit. A back button
 * beside the title returns to the shelves.
 */
@Composable
private fun AllSaved(
    title: String,
    isVideo: Boolean,
    items: List<SavedCollection>,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpen: (SavedCollection) -> Unit,
    iconFor: (SavedCollection) -> ImageVector? = { null },
    coverFor: (SavedCollection) -> Any? = { it.thumbnailUrl },
    menuFor: (SavedCollection) -> MenuCollection? = { MenuCollection.of(it) },
) {
    val gap = if (isVideo) VideoCardGap else CoverGridGap
    val playlistLabel = stringResource(R.string.search_playlist)
    var menu by remember { mutableStateOf<MenuCollection?>(null) }
    val gridState = rememberLazyGridState()
    ScrollToTopOnReselect(gridState)
    val titleLines = rememberGridTitleLines(gridState)
    LazyVerticalGrid(
        columns = GridCells.Adaptive(if (isVideo) VideoCardMinWidth else CollectionGridMinWidth),
        state = gridState,
        contentPadding = PaddingValues(start = Edge, end = Edge, top = SectionSwitcherAreaHeight, bottom = Edge + bottomPadding),
        horizontalArrangement = Arrangement.spacedBy(gap),
        verticalArrangement = Arrangement.spacedBy(gap),
        modifier = Modifier.fillMaxSize(),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }, contentType = CONTENT_TYPE_SAVED) {
            Row(
                Modifier.fullBleed(Edge).height(AllSavedHeaderHeight).padding(start = BackButtonInset),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.player_back))
                }
                Text(title, style = MaterialTheme.typography.titleLarge)
            }
        }
        gridItemsIndexed(items, key = { _, item -> item.id }) { _, item ->
            val icon = iconFor(item)
            val itemMenu = menuFor(item)
            if (isVideo && icon != null) {
                // A list of the app's own, drawn rather than loaded, as on its shelf.
                VideoCard(
                    title = item.title,
                    channelName = null,
                    channelAvatarUrl = null,
                    thumbnail = null,
                    isLive = false,
                    durationSeconds = null,
                    details = item.subtitle.orEmpty(),
                    liveBadge = "",
                    downloadKeys = emptyList(),
                    onClick = { onOpen(item) },
                    onLongClick = itemMenu?.let { { menu = it } },
                    titleMinLines = titleLines,
                    iconCover = icon,
                )
            } else if (isVideo) {
                VideoCard(
                    title = item.title,
                    channelName = null,
                    channelAvatarUrl = null,
                    thumbnail = coverFor(item),
                    isLive = false,
                    durationSeconds = null,
                    // As a playlist in Search: the kind and who made it below, the number of
                    // videos on the cover.
                    details = listOfNotNull(playlistLabel, item.subtitle).joinToString(" · "),
                    liveBadge = "",
                    downloadKeys = emptyList(),
                    onClick = { onOpen(item) },
                    onLongClick = itemMenu?.let { { menu = it } },
                    titleMinLines = titleLines,
                    badge = item.videoCount?.let { count ->
                        pluralStringResource(R.plurals.search_video_count, count.coerceAtMost(Int.MAX_VALUE.toLong()).toInt(), count)
                    } ?: playlistLabel,
                    badgeIcon = Icons.AutoMirrored.Filled.PlaylistPlay,
                    stacked = true,
                    squareThumbnail = item.squareThumbnail,
                )
            } else {
                CollectionGridItem(
                    thumbnailUrl = coverFor(item),
                    title = item.title,
                    subtitle = item.subtitle,
                    menu = itemMenu,
                    onClick = { onOpen(item) },
                    icon = icon,
                )
            }
        }
    }
    menu?.let { CollectionMenu(it, onDismiss = { menu = null }) }
}

@Composable
private fun VideoGrid(
    videos: List<LocalVideo>,
    bottomPadding: Dp,
    savedShelf: @Composable () -> Unit,
    onOpenVideo: (Uri) -> Unit,
    onLongClick: (LocalVideo) -> Unit,
) {
    // Resolved once here rather than in every cell, and again when the language changes.
    val context = LocalContext.current
    val locales = LocalConfiguration.current.locales
    val formatSize: (Long) -> String = remember(context, locales) { { bytes -> Formatter.formatShortFileSize(context, bytes) } }

    val gridState = rememberLazyGridState()
    ScrollToTopOnReselect(gridState)
    val titleLines = rememberGridTitleLines(gridState)
    // The same columns as the videos on Home: one on a phone, more on wider windows.
    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = VideoCardMinWidth),
        state = gridState,
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SectionSwitcherAreaHeight, bottom = 16.dp + bottomPadding),
        horizontalArrangement = Arrangement.spacedBy(VideoCardGap),
        verticalArrangement = Arrangement.spacedBy(VideoCardGap),
        modifier = Modifier.fillMaxSize(),
    ) {
        // Across every column and out to the screen's edges, with a title for the videos below.
        item(span = { GridItemSpan(maxLineSpan) }, contentType = CONTENT_TYPE_SAVED) {
            SavedHeader(savedShelf, Modifier.fullBleed(Edge))
        }
        items(videos, key = LocalVideo::id, contentType = { CONTENT_TYPE_VIDEO }) { video ->
            // The same card as the videos on Home and in Search, with the file size for details
            // and no channel.
            VideoCard(
                title = video.title,
                channelName = null,
                channelAvatarUrl = null,
                thumbnail = video.thumbnail,
                isLive = false,
                durationSeconds = video.durationMs.takeIf { it > 0 }?.div(1_000),
                details = formatSize(video.sizeBytes),
                liveBadge = "",
                downloadKeys = emptyList(),
                onClick = { onOpenVideo(video.uri) },
                onLongClick = { onLongClick(video) },
                placeholder = Icons.Outlined.Movie,
                titleMinLines = titleLines,
            )
        }
    }
}

/**
 * Songs as one segmented group: rounded ends, tight corners between the rows. Each cover is cut to
 * the song's own Material shape.
 */
@Composable
private fun MusicList(
    music: List<LocalSong>,
    bottomPadding: Dp,
    savedShelf: @Composable () -> Unit,
    currentMusicUri: Uri?,
    onPlayMusic: (List<LocalSong>, Int) -> Unit,
    onLongClick: (LocalSong) -> Unit,
) {
    val listState = rememberLazyListState()
    ScrollToTopOnReselect(listState)
    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SectionSwitcherAreaHeight, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(SongRowGap),
        horizontalAlignment = Alignment.CenterHorizontally,
        // The whole width scrolls, even beside the rows.
        modifier = Modifier.fillMaxSize(),
    ) {
        // Out to the screen's edges, with a title for the songs below.
        item(contentType = CONTENT_TYPE_SAVED) {
            SavedHeader(savedShelf, Modifier.fullBleed(Edge))
        }
        itemsIndexed(music, key = { _, song -> song.id }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, song ->
            SongRow(
                song = song,
                shape = segmentedShape(index, music.size),
                artShape = coverShape(song.id),
                isCurrent = song.uri == currentMusicUri,
                onClick = { onPlayMusic(music, index) },
                onLongClick = { onLongClick(song) },
                modifier = Modifier.widthIn(max = ListMaxWidth),
            )
        }
    }
}

/** The album cover next to the title, artist and duration. */
@Composable
internal fun SongRow(
    song: LocalSong,
    shape: Shape,
    artShape: Shape,
    isCurrent: Boolean,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        shape = shape,
        color = musicRowColor(isCurrent),
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .currentTrackSemantics(isCurrent)
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SongCover(song, artShape, RowCoverSize)
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = song.title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = song.artist ?: stringResource(R.string.music_unknown_artist),
                    style = MaterialTheme.typography.bodyMedium,
                    color = musicRowSupportingColor(isCurrent),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            val duration = song.durationMs.takeIf { it > 0 }?.let(::formatTime)
            TrackRowEnding(isCurrent, duration)
        }
    }
}

private val RowCoverSize = 52.dp

/** The song's cover, or a note while it has none. */
@Composable
private fun SongCover(song: LocalSong, shape: Shape, size: Dp) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(shape)
            .background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Outlined.MusicNote,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        // Covers the note when the song has a cover.
        AsyncImage(
            model = song.thumbnail,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}
