package dev.odest.some.ui.library

import dev.odest.some.ui.components.SelectionOverlay
import androidx.compose.animation.animateColorAsState
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.pager.rememberPagerState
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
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
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.MenuArtSize
import dev.odest.some.ui.components.MenuArtWideWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import dev.odest.some.ui.components.CoverRowHorizontalPadding
import dev.odest.some.ui.components.CoverRowVerticalPadding
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.RowCoverSize
import dev.odest.some.ui.components.IconButtonEdgeInset
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.home.ShowAllButton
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
import dev.odest.some.ui.home.forgetDeletedSongs
import dev.odest.some.ui.home.forgetDeletedVideos
import dev.odest.some.library.MusicPlaylists
import dev.odest.some.library.VideoPlaylists
import androidx.compose.material.icons.automirrored.filled.QueueMusic
import dev.odest.some.ui.home.ShelfHeader
import dev.odest.some.ui.home.FilterChipRow
import dev.odest.some.ui.home.ArtistGridItem
import dev.odest.some.ui.search.MusicResultRow
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.library.DeviceGroup
import dev.odest.some.library.DeviceGroupKind
import dev.odest.some.library.GroupSort
import dev.odest.some.library.groupSongs
import dev.odest.some.library.sortGroups
import androidx.compose.material.icons.outlined.Album
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Person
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
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material.icons.automirrored.filled.PlaylistPlay
import androidx.compose.foundation.lazy.grid.itemsIndexed as gridItemsIndexed
import dev.odest.some.ui.home.CollectionGridItem
import dev.odest.some.ui.home.CollectionGridMinWidth
import dev.odest.some.ui.home.ItemText
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.material3.ripple
import dev.odest.some.ui.components.PressedCoverCorner
import dev.odest.some.ui.home.MediaRow
import dev.odest.some.ui.components.ImageScrim
import dev.odest.some.ui.components.OnImage
import androidx.compose.material.icons.filled.GraphicEq
import dev.odest.some.library.CollectionSort
import dev.odest.some.library.ListLayout
import dev.odest.some.library.ListOptions
import dev.odest.some.library.ListOrder
import dev.odest.some.library.OrderedList
import dev.odest.some.library.SongSort
import dev.odest.some.library.VideoSort
import dev.odest.some.library.sortCollections
import dev.odest.some.library.sortSongs
import dev.odest.some.library.sortVideos
import kotlinx.coroutines.launch

/**
 * The ways the music on the device can be browsed, in chip order: the songs themselves, or grouped
 * by [kind], with the order kept in [list].
 */
private enum class DeviceMusicView(val label: Int, val kind: DeviceGroupKind?, val list: OrderedList) {
    SONGS(R.string.songs, null, OrderedList.DEVICE_SONGS),
    ALBUMS(R.string.albums, DeviceGroupKind.ALBUM, OrderedList.DEVICE_ALBUMS),
    ARTISTS(R.string.artists, DeviceGroupKind.ARTIST, OrderedList.DEVICE_ARTISTS),
    FOLDERS(R.string.library_folders, DeviceGroupKind.FOLDER, OrderedList.DEVICE_FOLDERS),
}

private const val CONTENT_TYPE_GROUP = "group"

/** From the chips' touch target to the first song, as below the filter chips in Search. */
private val ChipsToListGap = 8.dp

/** The kinds of media the Library tab shows, in switcher order. */
private enum class LibrarySection(override val label: Int, override val icon: ImageVector) : PagerSection {
    VIDEOS(R.string.video, Icons.Outlined.SmartDisplay),
    MUSIC(R.string.music, Icons.Outlined.MusicNote),
}

/**
 * The Library tab: the videos and music on the device, each behind its own read permission, side
 * by side in a [SectionPager]. The lists track MediaStore while visible and reload on resume. A long press on a file opens its menu: sharing and deleting it, and for
 * a song, queueing it.
 *
 * @param onOpenVideo Called when a video is tapped.
 * @param onPlayMusic Called when a song is tapped, with the whole list and the tapped song's index.
 * @param side Which side to turn to, as to one that something was just added to.
 * @param onSideOpened Called once [side] shows, so it isn't turned to again.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun LibraryScreen(
    selection: DeviceSelection,
    contentPadding: PaddingValues,
    onOpenVideo: (Uri) -> Unit,
    onPlayMusic: (songs: List<LocalSong>, index: Int) -> Unit,
    onOpenCollection: suspend (MusicCollection) -> Unit,
    onOpenLiked: () -> Unit,
    onOpenMusicPlaylist: (String) -> Unit,
    onOpenDeviceGroup: (DeviceGroupKind, String) -> Unit,
    onOpenVideoList: (VideoListRoute) -> Unit,
    viewModel: LibraryViewModel = viewModel(),
    currentMusicUri: Uri? = null,
    side: SavedKind? = null,
    onSideOpened: () -> Unit = {},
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
    val likedSubtitle = pluralStringResource(R.plurals.song_count, liked.size, liked.size)
    val likedCard = MusicCollection(LIKED_ID, likedTitle, likedSubtitle, null)
    // The app's own video lists, the liked ones and watch later, lead the video playlists the same way.
    val videoListCards = VideoListKind.entries.map { rememberVideoListCard(it) }
    val openVideoPlaylist = LocalOpenVideoPlaylist.current
    val scope = rememberCoroutineScope()
    // How each list is ordered and laid out, as it was left. The device's own lists wait for
    // theirs, so they don't show in one order and then jump to another.
    val listOptions = remember(context) { ListOptions(context) }
    val songOrder = rememberListOrder(OrderedList.DEVICE_SONGS, SongSort.entries, ListOrder(SongSort.TITLE))
    val songLayout by listOptions.songLayout.collectAsStateWithLifecycle(initialValue = null)
    val videoOrder = rememberListOrder(OrderedList.DEVICE_VIDEOS, VideoSort.entries, ListOrder(VideoSort.RECENT))
    val videoLayout by listOptions.videoLayout.collectAsStateWithLifecycle(initialValue = null)
    val musicPlaylistOrder = rememberCollectionOrder(OrderedList.MUSIC_PLAYLISTS)
    val videoPlaylistOrder = rememberCollectionOrder(OrderedList.VIDEO_PLAYLISTS)
    val savedMusicOrder = rememberCollectionOrder(OrderedList.SAVED_MUSIC)
    val savedVideoOrder = rememberCollectionOrder(OrderedList.SAVED_VIDEOS)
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
    // The saved collections selected while they show all at once, in the order shown.
    val savedSelection = rememberKeptSelection(KEY_SAVED)
    val allSavedItems = when (allSaved) {
        SavedKind.MUSIC -> sortCollections(saved.filter { it.kind == SavedKind.MUSIC }.asReversed(), savedMusicOrder.order, SavedCollection::title) { false }
        SavedKind.VIDEO -> sortCollections(savedVideos, savedVideoOrder.order, SavedCollection::title) { false }
        null -> emptyList()
    }
    LaunchedEffect(allSaved) { if (allSaved == null) savedSelection.clear() }
    val openMusic: (MusicCollection) -> Unit = {
        if (it.playlistId == LIKED_ID) onOpenLiked() else scope.launch { onOpenCollection(it) }
    }
    val showAllButton: (() -> Unit) -> @Composable () -> Unit = { onClick -> { ShowAllButton(onClick) } }
    val showAll: (SavedKind) -> @Composable () -> Unit = { kind -> showAllButton { allSaved = kind } }
    var savedMenu by remember { mutableStateOf<MenuCollection?>(null) }
    // The playlists made here, each side kept on the device.
    val musicPlaylistsStore = remember(context) { MusicPlaylists(context) }
    val musicPlaylists by musicPlaylistsStore.playlists.collectAsStateWithLifecycle(initialValue = emptyList())
    val videoPlaylistsStore = remember(context) { VideoPlaylists(context) }
    val videoPlaylists by videoPlaylistsStore.playlists.collectAsStateWithLifecycle(initialValue = emptyList())
    var newPlaylistFor by rememberSaveable { mutableStateOf<SavedKind?>(null) }
    val playlistsTitle = stringResource(R.string.playlists)
    val newPlaylistLabel = stringResource(R.string.library_create_playlist)
    // Each playlist's cover by its card's ID; null while it is empty, for its icon to stand in.
    val musicCovers = remember(musicPlaylists) { musicPlaylists.associate { playlistId(it.id) to it.musicCover() } }
    val videoCovers = remember(videoPlaylists) { videoPlaylists.associate { playlistId(it.id) to it.videoCover() } }
    // The liked songs first, then the playlists made here, the newest first.
    val musicListCards = listOf(likedCard) + musicPlaylists.asReversed().map { playlist ->
        val count = playlist.items.size
        MusicCollection(playlistId(playlist.id), playlist.name, pluralStringResource(R.plurals.song_count, count, count), null)
    }
    // The app's own video lists first, then the playlists made here, the newest first. Their
    // count is on the cover, so they need no line below the title.
    val videoListCardsWithPlaylists = videoListCards + videoPlaylists.asReversed().map { playlist ->
        SavedCollection(SavedKind.VIDEO, playlistId(playlist.id), playlist.name, null, null, videoCount = playlist.items.size.toLong())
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
            Spacer(Modifier.height(GroupGap))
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
                stacked = true,
                videoCount = SavedCollection::videoCount,
            )
            Spacer(Modifier.height(GroupGap))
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
                    stacked = true,
                    videoCount = SavedCollection::videoCount,
                    squareThumbnail = SavedCollection::squareThumbnail,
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

    LifecycleResumeEffect(viewModel, videoGranted, musicGranted) {
        videoGranted = context.isGranted(LocalMedia.videoPermission)
        musicGranted = context.isGranted(LocalMedia.musicPermission)
        val stopObserving = viewModel.observeMedia(videos = videoGranted, music = musicGranted)
        onPauseOrDispose { stopObserving() }
    }

    // The padding goes inside the lists, so they scroll under what floats over them: the section
    // switcher at the top and the mini player at the bottom.
    val layoutDirection = LocalLayoutDirection.current
    val bottomPadding = contentPadding.calculateBottomPadding()

    var menuVideo by remember { mutableStateOf<LocalVideo?>(null) }
    var menuSong by remember { mutableStateOf<LocalSong?>(null) }
    // A deleted file can't be played from the liked ones or the playlists any more, so it leaves
    // them. One file from its menu and the selected ones from the toolbar are deleted alike.
    var deletingVideos by remember { mutableStateOf(emptyList<LocalVideo>()) }
    val deleteVideoFiles = rememberMediaFilesDelete(onDeleted = { uris ->
        forgetDeletedVideos(context, deletingVideos.filter { it.uri in uris }.map { it.toKeptVideo() })
        viewModel.refresh(videos = true, music = false)
    })
    val deleteVideos = { videos: List<LocalVideo> ->
        deletingVideos = videos
        deleteVideoFiles(videos.map { MediaFile(it.uri, it.title) })
    }
    var deletingSongs by remember { mutableStateOf(emptyList<LocalSong>()) }
    val deleteSongFiles = rememberMediaFilesDelete(onDeleted = { uris ->
        forgetDeletedSongs(context, deletingSongs.filter { it.uri in uris }.mapNotNull { it.toLikedSong() })
        viewModel.refresh(videos = false, music = true)
    })
    val deleteSongs = { songs: List<LocalSong> ->
        deletingSongs = songs
        deleteSongFiles(songs.map { MediaFile(it.uri, it.title) })
    }

    val music by viewModel.music.collectAsStateWithLifecycle()
    val videos by viewModel.videos.collectAsStateWithLifecycle()
    val pager = rememberPagerState { LibrarySection.entries.size }
    LaunchedEffect(side) {
        if (side == null) return@LaunchedEffect
        allSaved = null
        allPlaylists = null
        pager.scrollToPage((if (side == SavedKind.MUSIC) LibrarySection.MUSIC else LibrarySection.VIDEOS).ordinal)
        onSideOpened()
    }
    val musicPage = pager.currentPage == LibrarySection.MUSIC.ordinal
    val granted = if (musicPage) musicGranted else videoGranted
    LaunchedEffect(granted, allSaved, allPlaylists) {
        if (!granted || allSaved != null || allPlaylists != null) selection.clear()
    }
    BackHandler(enabled = selection.active, onBack = selection::clear)
    BackHandler(enabled = savedSelection.active, onBack = savedSelection::clear)
    val savedKind = allSaved

    SectionPager(
        sections = LibrarySection.entries,
        state = pager,
        contextualToolbar = when {
            savedKind != null && savedSelection.active -> {
                {
                    SavedSelectionToolbar(savedSelection, allSavedItems) { removed ->
                        scope.launch { savedStore.remove(savedKind, removed.mapTo(HashSet()) { it.id }) }
                    }
                }
            }
            selection.active -> {
                {
                    if (musicPage) SongSelectionToolbar(selection, music, onDelete = deleteSongs)
                    else VideoSelectionToolbar(selection, videos, onDelete = deleteVideos)
                }
            }
            else -> null
        },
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
                    // The app's own lists stay first, as on the shelf.
                    items = sortCollections(videoListCardsWithPlaylists, videoPlaylistOrder.order, SavedCollection::title) {
                        videoListOf(it.id) != null
                    },
                    order = videoPlaylistOrder.order,
                    onOrder = videoPlaylistOrder.onOrder,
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
                    items = allSavedItems,
                    order = savedVideoOrder.order,
                    onOrder = savedVideoOrder.onOrder,
                    bottomPadding = bottomPadding,
                    onBack = { allSaved = null },
                    onOpen = { openVideoPlaylist(it.id) },
                    selection = savedSelection,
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
                        },
                        modifier = modifier,
                    )
                }
            } else {
                val order = videoOrder.order
                val layout = videoLayout
                when {
                    videos == null || order == null || layout == null -> AboveSaved(videoShelf, bottomPadding) { Loading(it) }
                    videos!!.isEmpty() -> AboveSaved(videoShelf, bottomPadding) { modifier ->
                        LibraryEmpty(
                            icon = Icons.Outlined.VideoLibrary,
                            shape = MaterialShapes.Clover4Leaf,
                            message = stringResource(R.string.library_no_videos),
                            modifier = modifier,
                        )
                    }
                    else -> DeviceVideos(
                        videos = videos!!,
                        order = order,
                        layout = layout,
                        onOrder = videoOrder.onOrder,
                        onLayout = { scope.launch { listOptions.setVideoLayout(it) } },
                        bottomPadding = bottomPadding,
                        savedShelf = videoShelf,
                        onOpenVideo = onOpenVideo,
                        selection = selection,
                        onLongClick = { menuVideo = it },
                    )
                }
            }
            LibrarySection.MUSIC -> if (allPlaylists == SavedKind.MUSIC && musicPlaylistItems.isNotEmpty()) {
                AllSaved(
                    title = playlistsTitle,
                    isVideo = false,
                    // The liked songs stay first, as on the shelf.
                    items = sortCollections(musicPlaylistItems, musicPlaylistOrder.order, SavedCollection::title) { it.id == LIKED_ID },
                    order = musicPlaylistOrder.order,
                    onOrder = musicPlaylistOrder.onOrder,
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
                    items = allSavedItems,
                    order = savedMusicOrder.order,
                    onOrder = savedMusicOrder.onOrder,
                    bottomPadding = bottomPadding,
                    onBack = { allSaved = null },
                    onOpen = { openMusic(MusicCollection(it.id, it.title, it.subtitle, it.thumbnailUrl)) },
                    selection = savedSelection,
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
                        },
                        modifier = modifier,
                    )
                }
            } else {
                val order = songOrder.order
                val layout = songLayout
                when {
                    music == null || order == null || layout == null -> AboveSaved(musicShelf, bottomPadding) { Loading(it) }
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
                        order = order,
                        layout = layout,
                        onOrder = songOrder.onOrder,
                        onLayout = { scope.launch { listOptions.setSongLayout(it) } },
                        bottomPadding = bottomPadding,
                        savedShelf = musicShelf,
                        currentMusicUri = currentMusicUri,
                        onPlayMusic = onPlayMusic,
                        onOpenGroup = { onOpenDeviceGroup(it.kind, it.key) },
                        selection = selection,
                        onLongClick = { menuSong = it },
                    )
                }
            }
        }
    }

    menuVideo?.let { video ->
        LocalVideoMenu(
            video = video,
            onDelete = { deleteVideos(listOf(video)) },
            onSelect = { selection.toggle(video.id) },
            onDismiss = { menuVideo = null },
        )
    }
    menuSong?.let { song ->
        LocalSongMenu(
            song = song,
            onDelete = { deleteSongs(listOf(song)) },
            onSelect = { selection.toggle(song.id) },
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
    onSelect: (() -> Unit)? = null,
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
        subtitle = song.artist ?: stringResource(R.string.unknown_artist),
        actions = listOfNotNull(
            LibraryAction(like.icon, like.label) { like.toggle() },
            // The queue first, then the playlists, so the two kinds of list don't mix.
            LibraryAction(Icons.AutoMirrored.Outlined.PlaylistPlay, R.string.track_play_next) { player.playNext(song) },
            LibraryAction(Icons.AutoMirrored.Outlined.QueueMusic, R.string.track_add_to_queue) { player.addToQueue(song) },
            liked?.let { LibraryAction(Icons.Outlined.LibraryAdd, R.string.playlist_add, opensPanel = true) { adding = true } },
            onRemoveFromPlaylist?.let { LibraryAction(Icons.Outlined.RemoveCircleOutline, R.string.playlist_remove, onClick = it) },
            onSelect?.let { LibraryAction(Icons.Outlined.CheckCircle, R.string.select, onClick = it) },
            LibraryAction(Icons.Outlined.Share, R.string.share) { context.shareFile(song.uri, song.title, "audio/*") },
            LibraryAction(Icons.Outlined.Delete, R.string.delete, onClick = onDelete),
        ),
        onDismiss = onDismiss,
    ) {
        SongCover(song, coverShape(song.id), Modifier.size(MenuArtSize))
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
    onSelect: (() -> Unit)? = null,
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
            onSelect?.let { LibraryAction(Icons.Outlined.CheckCircle, R.string.select, onClick = it) },
            LibraryAction(Icons.Outlined.Share, R.string.share) { context.shareFile(video.uri, video.title, "video/*") },
            LibraryAction(Icons.Outlined.Delete, R.string.delete, onClick = onDelete),
        ),
        onDismiss = onDismiss,
    ) {
        VideoMenuArt(video)
    }
}

/** The video's frame in its menu, as the YouTube video menu shows its thumbnail. */
@Composable
private fun VideoMenuArt(video: LocalVideo) {
    Box(
        modifier = Modifier
            .width(MenuArtWideWidth)
            .aspectRatio(16f / 9f)
            .clip(RoundedCornerShape(CoverCorner))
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
private const val KEY_SAVED = "saved"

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
    return SavedCollection(SavedKind.VIDEO, videoListId(kind), title, null, null, videoCount = items.size.toLong())
}

/** The order kept for one page of collections, the latest first until it has been read. */
@Composable
private fun rememberCollectionOrder(list: OrderedList): CollectionOrder {
    val default = ListOrder(CollectionSort.RECENT)
    val state = rememberListOrder(list, CollectionSort.entries, default)
    return CollectionOrder(state.order ?: default, state.onOrder)
}

/** A page of collections' order and how to change it. */
private class CollectionOrder(val order: ListOrder<CollectionSort>, val onOrder: (ListOrder<CollectionSort>) -> Unit)

/**
 * The saved shelf at the top of a list, then a title for the files on the phone below it, so the
 * two don't run together, with the list's [controls] at its end. [chips], when given, sit below
 * the title, [listGap] being the list's own gap below this header.
 */
@Composable
private fun SavedHeader(
    shelf: @Composable () -> Unit,
    modifier: Modifier,
    chips: (@Composable () -> Unit)? = null,
    listGap: Dp = 0.dp,
    controls: @Composable () -> Unit,
) {
    Column(modifier) {
        shelf()
        Spacer(Modifier.height(GroupGap))
        ShelfHeader(stringResource(R.string.library_on_device), action = controls)
        if (chips != null) {
            chips()
            Spacer(Modifier.height(ChipsToListGap - listGap))
        }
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
                .padding(top = SectionSwitcherAreaHeight, bottom = EdgePadding + bottomPadding),
        ) {
            shelf()
            Spacer(Modifier.height(GroupGap))
            ShelfHeader(stringResource(R.string.library_on_device))
            Spacer(Modifier.weight(1f))
            content(Modifier.fillMaxWidth())
            Spacer(Modifier.weight(1f))
        }
    }
}



/**
 * Every saved collection of one side at once, as a section's arrow in Search shows all its
 * results: covers for music, playlist cards for video, as many columns as fit. A back button
 * beside the title returns to the shelves.
 *
 * @param selection The collections selected, or null where they can't be selected.
 */
@Composable
private fun AllSaved(
    title: String,
    isVideo: Boolean,
    items: List<SavedCollection>,
    order: ListOrder<CollectionSort>,
    onOrder: (ListOrder<CollectionSort>) -> Unit,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onOpen: (SavedCollection) -> Unit,
    iconFor: (SavedCollection) -> ImageVector? = { null },
    coverFor: (SavedCollection) -> Any? = { it.thumbnailUrl },
    menuFor: (SavedCollection) -> MenuCollection? = { MenuCollection.of(it) },
    selection: KeptSelection? = null,
) {
    val gap = if (isVideo) VideoCardGap else ItemGap
    val playlistLabel = stringResource(R.string.playlist)
    // The collection whose menu is open, with the menu.
    var menu by remember { mutableStateOf<Pair<String, MenuCollection>?>(null) }
    val selecting = selection?.active == true
    val gridState = rememberLazyGridState()
    ScrollToTopOnReselect(gridState)
    val titleLines = rememberGridTitleLines(gridState)
    LazyVerticalGrid(
        columns = GridCells.Adaptive(if (isVideo) VideoCardMinWidth else CollectionGridMinWidth),
        state = gridState,
        contentPadding = PaddingValues(start = EdgePadding, end = EdgePadding, top = SectionSwitcherAreaHeight, bottom = EdgePadding + bottomPadding),
        horizontalArrangement = Arrangement.spacedBy(gap),
        verticalArrangement = Arrangement.spacedBy(gap),
        modifier = Modifier.fillMaxSize(),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }, contentType = CONTENT_TYPE_SAVED) {
            // The order at the end, its container 16 dp from the edge as the back button's is.
            Row(
                Modifier.fullBleed(EdgePadding).height(HeaderHeight).padding(start = IconButtonEdgeInset, end = IconButtonEdgeInset),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onBack, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back))
                }
                Spacer(Modifier.width(ItemGap))
                Text(
                    title,
                    style = MaterialTheme.typography.titleLarge,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                ListControls(CollectionSort.entries, order, { collectionSortLabel(it) }, onOrder)
            }
        }
        gridItemsIndexed(items, key = { _, item -> item.id }) { _, item ->
            val icon = iconFor(item)
            val itemMenu = menuFor(item)
            val checked = selection != null && item.id in selection.ids
            val toggle = { selection?.toggle(item.id); Unit }
            val click = if (selecting) toggle else ({ onOpen(item) })
            val longClick = if (selecting) toggle else itemMenu?.let { { menu = item.id to it } }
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
                    downloadKeys = emptyList(),
                    checked = checked,
                    onClick = click,
                    onLongClick = longClick,
                    titleMinLines = titleLines,
                    iconCover = icon,
                    videoCount = item.videoCount,
                    stacked = true,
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
                    downloadKeys = emptyList(),
                    checked = checked,
                    onClick = click,
                    onLongClick = longClick,
                    titleMinLines = titleLines,
                    videoCount = item.videoCount,
                    stacked = true,
                    squareThumbnail = item.squareThumbnail,
                )
            } else {
                CollectionGridItem(
                    thumbnailUrl = coverFor(item),
                    title = item.title,
                    subtitle = item.subtitle,
                    menu = itemMenu,
                    onClick = click,
                    icon = icon,
                    checked = checked,
                    onLongClick = if (selecting) toggle else null,
                    onSelect = selection?.let { toggle },
                )
            }
        }
    }
    menu?.let { (id, collection) ->
        CollectionMenu(collection, onDismiss = { menu = null }, onSelect = selection?.let { { it.toggle(id) } })
    }
}

/**
 * The videos on the device below the saved shelf, in the chosen order: cards in as many columns as
 * fit, or one segmented group of rows, as a list of the app's own shows its videos.
 */
@Composable
private fun DeviceVideos(
    videos: List<LocalVideo>,
    order: ListOrder<VideoSort>,
    layout: ListLayout,
    onOrder: (ListOrder<VideoSort>) -> Unit,
    onLayout: (ListLayout) -> Unit,
    bottomPadding: Dp,
    savedShelf: @Composable () -> Unit,
    onOpenVideo: (Uri) -> Unit,
    selection: DeviceSelection,
    onLongClick: (LocalVideo) -> Unit,
) {
    // Resolved once here rather than in every cell, and again when the language changes.
    val context = LocalContext.current
    val locales = LocalConfiguration.current.locales
    val formatSize: (Long) -> String = remember(context, locales) { { bytes -> Formatter.formatShortFileSize(context, bytes) } }
    val sorted = remember(videos, order, locales) { sortVideos(videos, order) }
    // One grid for both layouts, one column for rows, so a switch keeps each video's item and
    // animateItem moves it to its new place instead of the page jumping.
    val gridState = rememberLazyGridState()
    ScrollToTopOnReselect(gridState)
    val titleLines = rememberGridTitleLines(gridState)
    val isGrid = layout == ListLayout.GRID
    val gap = if (isGrid) VideoCardGap else SegmentGap
    LazyVerticalGrid(
        // The same columns as the videos on Home: one on a phone, more on wider windows.
        columns = if (isGrid) GridCells.Adaptive(minSize = VideoCardMinWidth) else GridCells.Fixed(1),
        state = gridState,
        contentPadding = PaddingValues(start = EdgePadding, end = EdgePadding, top = SectionSwitcherAreaHeight, bottom = EdgePadding + bottomPadding),
        horizontalArrangement = Arrangement.spacedBy(VideoCardGap),
        verticalArrangement = Arrangement.spacedBy(gap),
        // The whole width scrolls, even beside the rows.
        modifier = Modifier.fillMaxSize(),
    ) {
        // Across every column and out to the screen's edges, with a title for the videos below.
        item(key = KEY_SAVED, span = { GridItemSpan(maxLineSpan) }, contentType = CONTENT_TYPE_SAVED) {
            SavedHeader(savedShelf, Modifier.fullBleed(EdgePadding).animateItem()) {
                ListControls(VideoSort.entries, order, { videoSortLabel(it) }, onOrder, layout, onLayout)
            }
        }
        gridItemsIndexed(sorted, key = { _, video -> video.id }, contentType = { _, _ -> CONTENT_TYPE_VIDEO }) { index, video ->
            val checked = video.id in selection.ids
            val toggle = { selection.toggle(video.id) }
            val click = if (selection.active) toggle else ({ onOpenVideo(video.uri) })
            val longClick = if (selection.active) toggle else ({ onLongClick(video) })
            val duration = video.durationMs.takeIf { it > 0 }?.div(1_000)
            if (isGrid) {
                // The same card as the videos on Home and in Search, with the file size for
                // details and no channel.
                VideoCard(
                    title = video.title,
                    channelName = null,
                    channelAvatarUrl = null,
                    thumbnail = video.thumbnail,
                    isLive = false,
                    durationSeconds = duration,
                    details = formatSize(video.sizeBytes),
                    downloadKeys = emptyList(),
                    checked = checked,
                    onClick = click,
                    onLongClick = longClick,
                    modifier = Modifier.animateItem(),
                    placeholder = Icons.Outlined.Movie,
                    titleMinLines = titleLines,
                )
            } else {
                Box(Modifier.fillMaxWidth().animateItem(), contentAlignment = Alignment.TopCenter) {
                    Surface(
                        shape = segmentedShape(index, sorted.size),
                        color = if (checked) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceContainer,
                        modifier = Modifier.widthIn(max = ListMaxWidth),
                    ) {
                        Box(Modifier.semantics { selected = checked }.combinedClickable(onClick = click, onLongClick = longClick)) {
                            MediaRow(
                                checked = checked,
                                image = video.thumbnail,
                                title = video.title,
                                details = formatSize(video.sizeBytes),
                                duration = duration,
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * The songs on the device below the saved shelf, in the chosen order: one segmented group, rounded
 * ends and tight corners between the rows, or a grid of covers as many columns wide as fit. Each
 * cover is cut to the song's own Material shape. A tap plays them in the order shown.
 */
@Composable
private fun MusicList(
    music: List<LocalSong>,
    order: ListOrder<SongSort>,
    layout: ListLayout,
    onOrder: (ListOrder<SongSort>) -> Unit,
    onLayout: (ListLayout) -> Unit,
    bottomPadding: Dp,
    savedShelf: @Composable () -> Unit,
    currentMusicUri: Uri?,
    onPlayMusic: (List<LocalSong>, Int) -> Unit,
    onOpenGroup: (DeviceGroup) -> Unit,
    selection: DeviceSelection,
    onLongClick: (LocalSong) -> Unit,
) {
    val locales = LocalConfiguration.current.locales
    var view by rememberSaveable { mutableStateOf(DeviceMusicView.SONGS) }
    // Each grouping keeps its own order, as each list does.
    val groupOrders = mapOf(
        DeviceMusicView.ALBUMS to rememberListOrder(OrderedList.DEVICE_ALBUMS, GroupSort.entries, ListOrder(GroupSort.NAME)),
        DeviceMusicView.ARTISTS to rememberListOrder(OrderedList.DEVICE_ARTISTS, GroupSort.entries, ListOrder(GroupSort.NAME)),
        DeviceMusicView.FOLDERS to rememberListOrder(OrderedList.DEVICE_FOLDERS, GroupSort.entries, ListOrder(GroupSort.NAME)),
    )
    val groupOrder = groupOrders[view]
    // And its own layout: albums, artists, and folders are known by their covers, so they start
    // as a grid, as the saved collections do; the songs keep theirs.
    val context = LocalContext.current
    val listOptions = remember(context) { ListOptions(context) }
    val scope = rememberCoroutineScope()
    val groupLayouts = DeviceMusicView.entries.filter { it.kind != null }.associateWith { groupView ->
        val flow = remember(listOptions, groupView) { listOptions.layout(groupView.list, ListLayout.GRID) }
        flow.collectAsStateWithLifecycle(initialValue = null).value
    }
    val kind = view.kind
    val shownLayout = if (kind == null) layout else groupLayouts[view]
    val onShownLayout: (ListLayout) -> Unit =
        if (kind == null) onLayout else { chosen -> scope.launch { listOptions.setLayout(view.list, chosen) } }
    val sorted = remember(music, order, locales) { sortSongs(music, order) }
    // Empty while the songs show, or until the grouping's order and layout have been read, so
    // they don't show one way and then jump to another.
    val groups = remember(music, kind, groupOrder?.order, shownLayout == null, locales) {
        val groupBy = groupOrder?.order
        if (kind == null || groupBy == null || shownLayout == null) emptyList() else sortGroups(groupSongs(music, kind), groupBy)
    }
    // One grid for both layouts, one column for rows, so a switch keeps each song's item and
    // animateItem moves it to its new place instead of the page jumping.
    val gridState = rememberLazyGridState()
    ScrollToTopOnReselect(gridState)
    val isGrid = shownLayout == ListLayout.GRID
    val listGap = if (isGrid) ItemGap else SegmentGap
    LazyVerticalGrid(
        // As wide as an album's cover in a grid, as many columns as fit.
        columns = if (isGrid) GridCells.Adaptive(CollectionGridMinWidth) else GridCells.Fixed(1),
        state = gridState,
        contentPadding = PaddingValues(start = EdgePadding, end = EdgePadding, top = SectionSwitcherAreaHeight, bottom = EdgePadding + bottomPadding),
        horizontalArrangement = Arrangement.spacedBy(ItemGap),
        verticalArrangement = Arrangement.spacedBy(listGap),
        // The whole width scrolls, even beside the rows.
        modifier = Modifier.fillMaxSize(),
    ) {
        // Across every column and out to the screen's edges, with a title for the songs below.
        item(key = KEY_SAVED, span = { GridItemSpan(maxLineSpan) }, contentType = CONTENT_TYPE_SAVED) {
            SavedHeader(
                shelf = savedShelf,
                modifier = Modifier.fullBleed(EdgePadding).animateItem(),
                chips = {
                    FilterChipRow(
                        items = DeviceMusicView.entries,
                        selected = view,
                        key = { it.name },
                        label = { stringResource(it.label) },
                        onSelect = {
                            if (it != view) selection.clear()
                            view = it
                        },
                    )
                },
                listGap = listGap,
            ) {
                if (kind == null || groupOrder == null) {
                    ListControls(SongSort.entries, order, { songSortLabel(it) }, onOrder, layout, onLayout)
                } else {
                    val groupBy = groupOrder.order
                    if (groupBy != null && shownLayout != null) {
                        ListControls(GroupSort.entries, groupBy, { groupSortLabel(kind, it) }, groupOrder.onOrder, shownLayout, onShownLayout)
                    }
                }
            }
        }
        if (kind != null) {
            gridItemsIndexed(groups, key = { _, group -> "${group.kind}:${group.key}" }, contentType = { _, _ -> CONTENT_TYPE_GROUP }) { index, group ->
                if (isGrid) {
                    GroupGridItem(group, onClick = { onOpenGroup(group) }, modifier = Modifier.animateItem())
                } else {
                    Box(Modifier.fillMaxWidth().animateItem(), contentAlignment = Alignment.TopCenter) {
                        GroupRow(
                            group = group,
                            shape = segmentedShape(index, groups.size),
                            onClick = { onOpenGroup(group) },
                            modifier = Modifier.widthIn(max = ListMaxWidth),
                        )
                    }
                }
            }
            return@LazyVerticalGrid
        }
        gridItemsIndexed(sorted, key = { _, song -> song.id }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, song ->
            val checked = song.id in selection.ids
            val toggle = { selection.toggle(song.id) }
            val click = if (selection.active) toggle else ({ onPlayMusic(sorted, index) })
            val longClick = if (selection.active) toggle else ({ onLongClick(song) })
            if (isGrid) {
                SongGridItem(
                    song = song,
                    isCurrent = song.uri == currentMusicUri,
                    checked = checked,
                    onClick = click,
                    onLongClick = longClick,
                    modifier = Modifier.animateItem(),
                )
            } else {
                Box(Modifier.fillMaxWidth().animateItem(), contentAlignment = Alignment.TopCenter) {
                    SongRow(
                        song = song,
                        shape = segmentedShape(index, sorted.size),
                        artShape = coverShape(song.id),
                        isCurrent = song.uri == currentMusicUri,
                        checked = checked,
                        onClick = click,
                        onLongClick = longClick,
                        modifier = Modifier.widthIn(max = ListMaxWidth),
                    )
                }
            }
        }
    }
}

/** What an album, artist, or folder of the device's music is called, or says it isn't known. */
@Composable
internal fun groupTitle(group: DeviceGroup): String = group.name ?: stringResource(
    when (group.kind) {
        DeviceGroupKind.ALBUM -> R.string.unknown_album
        DeviceGroupKind.ARTIST -> R.string.unknown_artist
        DeviceGroupKind.FOLDER -> R.string.unknown_folder
    },
)

/**
 * The line below a group's title: an album's artist, as an album shows on a shelf, and how many
 * songs an artist or a folder has.
 */
@Composable
private fun groupSubtitle(group: DeviceGroup): String = when (group.kind) {
    DeviceGroupKind.ALBUM -> group.mainArtist ?: stringResource(R.string.unknown_artist)
    else -> pluralStringResource(R.plurals.song_count, group.songs.size, group.songs.size)
}

/** A group's picture: one of its songs' covers, or nothing for a folder, which shows its icon. */
private val DeviceGroup.picture: Any?
    get() = if (kind == DeviceGroupKind.FOLDER) null else coverSong.thumbnail

private val DeviceGroupKind.icon: ImageVector
    get() = when (this) {
        DeviceGroupKind.ALBUM -> Icons.Outlined.Album
        DeviceGroupKind.ARTIST -> Icons.Outlined.Person
        DeviceGroupKind.FOLDER -> Icons.Outlined.Folder
    }

/**
 * An album, artist, or folder in a grid, as YouTube Music's show in one: an album's cover, an
 * artist's picture in the artist's own shape, a folder's icon.
 */
@Composable
private fun GroupGridItem(group: DeviceGroup, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val title = groupTitle(group)
    val subtitle = groupSubtitle(group)
    when (group.kind) {
        DeviceGroupKind.ARTIST -> ArtistGridItem(
            name = title,
            subtitle = subtitle,
            picture = group.picture,
            shape = avatarShape(title),
            onClick = onClick,
            modifier = modifier,
        )
        DeviceGroupKind.ALBUM, DeviceGroupKind.FOLDER -> CollectionGridItem(
            thumbnailUrl = group.picture,
            title = title,
            subtitle = subtitle,
            menu = null,
            onClick = onClick,
            modifier = modifier,
            icon = if (group.kind == DeviceGroupKind.FOLDER) group.kind.icon else null,
        )
    }
}

/**
 * An album, artist, or folder as a row of a segmented group, as music results are in Search: the
 * 52 dp picture in the songs' shapes beside it, an artist's in the artist's own.
 */
@Composable
private fun GroupRow(group: DeviceGroup, shape: Shape, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val title = groupTitle(group)
    MusicResultRow(
        title = title,
        subtitle = groupSubtitle(group),
        thumbnailUrl = group.picture,
        coverShape = if (group.kind == DeviceGroupKind.ARTIST) avatarShape(title) else coverShape(group.key.hashCode().toLong()),
        icon = group.kind.icon,
        shape = shape,
        onClick = onClick,
        modifier = modifier,
    )
}

/**
 * A song in a grid: a square cover filling the cell's width, with the title and artist below, as an
 * album in a grid shows its own, its corners rounding further while pressed. While it plays, its
 * cover dims under the now-playing marker.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SongGridItem(song: LocalSong, isCurrent: Boolean, checked: Boolean, onClick: () -> Unit, onLongClick: () -> Unit, modifier: Modifier = Modifier) {
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val corner by animateDpAsState(
        if (pressed) PressedCoverCorner else CoverCorner,
        MaterialTheme.motionScheme.fastSpatialSpec(),
        label = "corner",
    )
    val shape = RoundedCornerShape(corner)
    Column(
        modifier
            .clip(RoundedCornerShape(CoverCorner))
            .semantics { selected = checked }
            .currentTrackSemantics(isCurrent)
            .combinedClickable(
                interactionSource = interactions,
                indication = ripple(),
                onClick = onClick,
                onLongClick = onLongClick,
            ),
    ) {
        Box(contentAlignment = Alignment.Center) {
            SongCover(song, shape, Modifier.fillMaxWidth().aspectRatio(1f))
            if (checked) {
                SelectionOverlay(Modifier.clip(shape))
            } else if (isCurrent) {
                Box(
                    Modifier.matchParentSize().clip(shape).background(ImageScrim),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Filled.GraphicEq, contentDescription = null, tint = OnImage)
                }
            }
        }
        ItemText(song.title, song.artist ?: stringResource(R.string.unknown_artist))
    }
}

/** The album cover next to the title, artist and duration. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun SongRow(
    song: LocalSong,
    shape: Shape,
    artShape: Shape,
    isCurrent: Boolean,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    checked: Boolean = false,
) {
    val highlighted = checked || isCurrent
    val container by animateColorAsState(
        musicRowColor(highlighted), MaterialTheme.motionScheme.fastEffectsSpec(), label = "song selection",
    )
    Surface(
        shape = shape,
        color = container,
        contentColor = if (highlighted) MaterialTheme.colorScheme.onSecondaryContainer else MaterialTheme.colorScheme.onSurface,
        modifier = modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .currentTrackSemantics(isCurrent)
                .semantics { if (checked) selected = true }
                .combinedClickable(onClick = onClick, onLongClick = onLongClick)
                .padding(horizontal = CoverRowHorizontalPadding, vertical = CoverRowVerticalPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SongCover(song, artShape, Modifier.size(RowCoverSize))
            Spacer(Modifier.width(RowLeadingGap))
            Column(Modifier.weight(1f)) {
                Text(
                    text = song.title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = song.artist ?: stringResource(R.string.unknown_artist),
                    style = MaterialTheme.typography.bodyMedium,
                    color = musicRowSupportingColor(highlighted),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            val duration = song.durationMs.takeIf { it > 0 }?.let(::formatTime)
            if (checked) {
                Spacer(Modifier.width(ItemGap))
                Icon(Icons.Filled.CheckCircle, contentDescription = null)
            } else {
                TrackRowEnding(isCurrent, duration)
            }
        }
    }
}


/** The song's cover, or a note while it has none, sized by [modifier]. */
@Composable
private fun SongCover(song: LocalSong, shape: Shape, modifier: Modifier) {
    Box(
        modifier = modifier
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
