package dev.odest.some.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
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
import dev.odest.some.music.LikedSong
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLocalSong
import dev.odest.some.music.toTrack
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeroCoverCorner
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.PrimaryActionHeight
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.TrackRow
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.library.KeptSelection
import dev.odest.some.ui.library.KeptSongSelectionToolbar
import dev.odest.some.ui.library.ListRemoval
import dev.odest.some.ui.library.MediaFile
import dev.odest.some.ui.library.action
import dev.odest.some.ui.library.deleteAction
import dev.odest.some.ui.library.rememberKeptSelection
import dev.odest.some.ui.library.rememberMediaFilesDelete
import dev.odest.some.ui.library.SongRow
import dev.odest.some.ui.library.LocalSongMenu
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.library.LocalSong
import dev.odest.some.music.toLikedSong
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material3.MaterialShapes
import dev.odest.some.ui.music.TrackMenu
import dev.odest.some.youtube.MusicTrack
import android.content.Context
import androidx.compose.material.icons.automirrored.filled.QueueMusic
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.graphics.vector.ImageVector
import dev.odest.some.library.MusicPlaylists
import dev.odest.some.ui.library.PlaylistOptionsButton
import dev.odest.some.ui.library.musicCover
import androidx.compose.ui.platform.LocalConfiguration
import dev.odest.some.library.ListOrder
import dev.odest.some.library.OrderedList
import dev.odest.some.library.SongSort
import dev.odest.some.library.sortKeptSongs
import dev.odest.some.ui.library.SortButton
import dev.odest.some.ui.library.rememberListOrder
import dev.odest.some.ui.library.songSortLabel
import androidx.compose.foundation.background
import androidx.compose.material.icons.outlined.Album
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.Person
import androidx.compose.ui.graphics.Shape
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.library.DeviceGroupKind
import dev.odest.some.library.groupSongs
import dev.odest.some.ui.components.avatarShape
import dev.odest.some.ui.library.LibraryViewModel
import dev.odest.some.ui.library.groupTitle

/**
 * Forgets a song whose file was deleted, which can't be played any more: it leaves the liked songs
 * and every playlist.
 */
internal fun forgetDeletedSong(context: Context, song: LikedSong) = forgetDeletedSongs(context, listOf(song))

/** Forgets songs whose files were deleted, as [forgetDeletedSong] does one. */
internal fun forgetDeletedSongs(context: Context, songs: List<LikedSong>) {
    if (songs.isEmpty()) return
    LikedSongs(context).set(songs, false)
    MusicPlaylists(context).removeEverywhere(songs.map { it.id })
}

private val CoverSize = 248.dp

/**
 * The liked songs, as an album's page shows its songs: the heart cover and the title, play all and
 * shuffle, and the songs, the latest liked first unless another order was chosen. YouTube Music
 * songs and the device's own share the list.
 *
 * @param currentMusicUri The song playing, to mark its row.
 * @param onPlay Plays the liked songs in the order given, from the one at the index.
 */
@Composable
internal fun LikedSongsScreen(
    bottomPadding: Dp,
    currentMusicUri: String?,
    onBack: () -> Unit,
    onPlay: (List<LikedSong>, Int) -> Unit,
    isOnTop: Boolean = true,
) {
    val context = LocalContext.current
    val likedSongs = remember(context) { LikedSongs(context) }
    val liked by likedSongs.items.collectAsStateWithLifecycle(initialValue = null)
    SongListPage(
        title = stringResource(R.string.library_liked_songs),
        cover = { IconCover(Icons.Filled.Favorite, it) },
        songs = liked,
        orderedList = OrderedList.LIKED_SONGS,
        defaultOrder = ListOrder(SongSort.RECENT),
        emptyIcon = Icons.Outlined.FavoriteBorder,
        emptyMessage = stringResource(R.string.library_liked_empty),
        bottomPadding = bottomPadding,
        currentMusicUri = currentMusicUri,
        isOnTop = isOnTop,
        onBack = onBack,
        onPlay = onPlay,
        selection = rememberKeptSelection(OrderedList.LIKED_SONGS),
        removal = ListRemoval(R.string.music_unlike) { songs -> likedSongs.set(songs, false) },
        showLike = false,
    )
}

/**
 * A music playlist made in the app, as the liked songs' page shows them: its cover, play all and
 * shuffle, and the songs, the first added first unless another order was chosen. A song's menu
 * takes it out. Its options
 * rename or delete it; once it is deleted, the page closes.
 */
@Composable
internal fun MusicPlaylistScreen(
    id: String,
    bottomPadding: Dp,
    currentMusicUri: String?,
    onBack: () -> Unit,
    onPlay: (List<LikedSong>, Int) -> Unit,
    isOnTop: Boolean = true,
) {
    val context = LocalContext.current
    val store = remember(context) { MusicPlaylists(context) }
    val playlists by store.playlists.collectAsStateWithLifecycle(initialValue = null)
    val playlist = playlists?.firstOrNull { it.id == id }
    val gone = playlists != null && playlist == null
    LaunchedEffect(gone) { if (gone) onBack() }
    if (playlist == null) return
    SongListPage(
        title = playlist.name,
        cover = { modifier ->
            val model = playlist.musicCover()
            if (model == null) IconCover(Icons.AutoMirrored.Filled.QueueMusic, modifier) else CoverImage(model, modifier)
        },
        songs = playlist.items,
        orderedList = OrderedList.SONG_PLAYLIST,
        defaultOrder = ListOrder(SongSort.RECENT, reversed = true),
        emptyIcon = Icons.AutoMirrored.Filled.QueueMusic,
        emptyMessage = stringResource(R.string.playlist_empty),
        bottomPadding = bottomPadding,
        currentMusicUri = currentMusicUri,
        isOnTop = isOnTop,
        onBack = onBack,
        onPlay = onPlay,
        selection = rememberKeptSelection(id),
        removal = ListRemoval(R.string.playlist_remove) { songs -> store.set(id, songs, false) },
        onRemove = { song -> store.set(id, song, false) },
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
 * An album, artist, or folder of the music on the device, as a playlist's page shows its songs:
 * its cover, play all and shuffle, and the songs. It reads the songs from the Library's own list,
 * so it follows files added or deleted, and closes once none of its songs is left.
 */
@Composable
internal fun DeviceGroupScreen(
    kind: DeviceGroupKind,
    id: String,
    bottomPadding: Dp,
    currentMusicUri: String?,
    onBack: () -> Unit,
    onPlay: (List<LikedSong>, Int) -> Unit,
    isOnTop: Boolean = true,
) {
    val viewModel: LibraryViewModel = viewModel()
    val music by viewModel.music.collectAsStateWithLifecycle()
    // Opened again after the app was away, before the Library has read the device.
    LaunchedEffect(Unit) { if (viewModel.music.value == null) viewModel.refresh(videos = false, music = true) }
    val group = remember(music, kind, id) { music?.let { songs -> groupSongs(songs, kind).firstOrNull { it.key == id } } }
    val gone = music != null && group == null
    LaunchedEffect(gone) { if (gone) onBack() }
    if (group == null) return
    val songs = remember(group) { group.songs.mapNotNull { it.toLikedSong() } }
    val title = groupTitle(group)
    SongListPage(
        title = title,
        cover = { modifier ->
            if (kind == DeviceGroupKind.FOLDER) {
                IconCover(Icons.Outlined.Folder, modifier)
            } else {
                // The note or the person stays behind a cover that doesn't load.
                Box(modifier.background(MaterialTheme.colorScheme.secondaryContainer), contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = if (kind == DeviceGroupKind.ARTIST) Icons.Outlined.Person else Icons.Outlined.Album,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSecondaryContainer,
                    )
                    CoverImage(group.coverSong.thumbnail, Modifier.fillMaxSize())
                }
            }
        },
        coverShape = if (kind == DeviceGroupKind.ARTIST) avatarShape(title) else RoundedCornerShape(HeroCoverCorner),
        songs = songs,
        orderedList = OrderedList.DEVICE_GROUP_SONGS,
        selection = rememberKeptSelection(group.key),
        defaultOrder = ListOrder(SongSort.TITLE),
        emptyIcon = Icons.Outlined.LibraryMusic,
        emptyMessage = stringResource(R.string.library_no_music),
        bottomPadding = bottomPadding,
        currentMusicUri = currentMusicUri,
        isOnTop = isOnTop,
        onBack = onBack,
        onPlay = onPlay,
        // The songs come from the Library's list, which reads the device again without the file.
        onDeleted = { viewModel.refresh(videos = false, music = true) },
    )
}

/**
 * A page of songs kept in the app, as an album's page shows its songs: the [cover] and [title],
 * play all and shuffle, and the songs in the order chosen for [orderedList], which play all
 * follows. YouTube Music songs and the device's own share the list. While there are none, it says
 * what will show there.
 *
 * @param songs The songs, oldest first, or null until they have been read.
 * @param removal Takes selected songs out of the list, or null on a page of the device's songs,
 *   whose selected files are deleted instead.
 * @param showLike Whether the selection can be liked, which the liked songs' page leaves to [removal].
 * @param onRemove Takes a song out of the list from its menu, or null where the menu can't.
 * @param onDeleted Called once a song's file is gone, for a page whose [songs] don't follow it on their own.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SongListPage(
    title: String,
    cover: @Composable (Modifier) -> Unit,
    songs: List<LikedSong>?,
    coverShape: Shape = RoundedCornerShape(HeroCoverCorner),
    orderedList: OrderedList,
    defaultOrder: ListOrder<SongSort>,
    emptyIcon: ImageVector,
    emptyMessage: String,
    bottomPadding: Dp,
    currentMusicUri: String?,
    isOnTop: Boolean,
    onBack: () -> Unit,
    onPlay: (List<LikedSong>, Int) -> Unit,
    selection: KeptSelection,
    removal: ListRemoval<LikedSong>? = null,
    showLike: Boolean = true,
    onRemove: ((LikedSong) -> Unit)? = null,
    onDeleted: () -> Unit = {},
    toolbarAction: @Composable () -> Unit = {},
) {
    val context = LocalContext.current
    val selecting = selection.active
    BackHandler(enabled = isOnTop) {
        if (selection.active) selection.clear() else onBack()
    }
    var menuTrack by remember { mutableStateOf<MusicTrack?>(null) }
    var menuSong by remember { mutableStateOf<LocalSong?>(null) }
    // The song as the list keeps it, for taking it out from either menu.
    var menuItem by remember { mutableStateOf<LikedSong?>(null) }
    val removeMenuItem = onRemove?.let { remove -> { menuItem?.let(remove); Unit } }
    // Asked here rather than in the menu or the toolbar, which close while the system asks. A
    // deleted song can't be played any more, so it leaves the liked songs and the playlists.
    var deletingSongs by remember { mutableStateOf(emptyList<LocalSong>()) }
    val deleteSongFiles = rememberMediaFilesDelete(onDeleted = { uris ->
        forgetDeletedSongs(context, deletingSongs.filter { it.uri in uris }.mapNotNull { it.toLikedSong() })
        onDeleted()
    })
    val deleteSongs = { songs: List<LocalSong> ->
        deletingSongs = songs
        deleteSongFiles(songs.map { MediaFile(it.uri, it.title) })
    }
    // Shown once the order has been read too, so the list doesn't jump from one order to another.
    val orderState = rememberListOrder(orderedList, SongSort.entries, defaultOrder)
    val order = orderState.order
    val locales = LocalConfiguration.current.locales
    val ordered = remember(songs, order, locales) {
        if (songs == null || order == null) null
        else sortKeptSongs(songs, order, LikedSong::title, LikedSong::artist, LikedSong::durationMs)
    }
    val shown = ordered.orEmpty()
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
                        // With the gap between the rows, 24 dp above the songs.
                        Modifier.widthIn(max = ListMaxWidth).fillMaxWidth().padding(bottom = GroupGap - SegmentGap),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        cover(Modifier.size(CoverSize).clip(coverShape))
                        Text(
                            title,
                            style = MaterialTheme.typography.headlineLargeEmphasized,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(top = GroupGap),
                        )
                        // How many songs, below the title as on an album's page.
                        if (shown.isNotEmpty()) {
                            Text(
                                pluralStringResource(R.plurals.collection_count, shown.size, shown.size),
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
                                onClick = { onPlay(shown, 0) },
                                enabled = !selecting && shown.isNotEmpty(),
                                shapes = ButtonDefaults.shapes(),
                                modifier = Modifier.weight(1f).height(PrimaryActionHeight),
                            ) {
                                Icon(Icons.Filled.PlayArrow, null)
                                Spacer(Modifier.width(ItemGap))
                                Text(stringResource(R.string.home_music_play_all), style = MaterialTheme.typography.titleMedium)
                            }
                            FilledTonalIconButton(
                                onClick = { onPlay(shown.shuffled(), 0) },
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
                itemsIndexed(shown, key = { _, song -> song.id }) { index, song ->
                    val shape = segmentedShape(index, shown.size)
                    val rowModifier = Modifier.widthIn(max = ListMaxWidth)
                    val isCurrent = song.id == currentMusicUri
                    val checked = song.id in selection.ids
                    val toggle: () -> Unit = { selection.toggle(song.id) }
                    val track = song.toTrack()
                    if (track != null) {
                        TrackRow(
                            track = track,
                            shape = shape,
                            onClick = if (selecting) toggle else ({ onPlay(shown, index) }),
                            onLongClick = if (selecting) toggle else ({
                                menuItem = song
                                menuTrack = track
                            }),
                            modifier = rowModifier,
                            isCurrent = isCurrent,
                            checked = checked,
                        )
                    } else {
                        song.toLocalSong()?.let { local ->
                            SongRow(
                                checked = checked,
                                song = local,
                                shape = shape,
                                artShape = coverShape(local.id),
                                isCurrent = isCurrent,
                                onClick = if (selecting) toggle else ({ onPlay(shown, index) }),
                                onLongClick = if (selecting) toggle else ({
                                    menuItem = song
                                    menuSong = local
                                }),
                                modifier = rowModifier,
                            )
                        }
                    }
                }
            }
            if (selecting) {
                Box(Modifier.align(Alignment.TopCenter).padding(EdgePadding)) {
                    // In the order shown, which the queue keeps.
                    KeptSongSelectionToolbar(
                        selection = selection,
                        songs = ordered,
                        primary = { selected ->
                            removal?.action(selected)
                                ?: deleteAction { deleteSongs(selected.mapNotNull { it.toLocalSong() }) }
                        },
                        destructive = removal == null,
                        showLike = showLike,
                    )
                }
            } else CollectionToolbar(onBack) {
                // Icon buttons side by side, their touch targets meeting.
                Row {
                    // Only once there is something to order.
                    if (order != null && shown.size > 1) {
                        SortButton(SongSort.entries, order, { songSortLabel(it) }, orderState.onOrder)
                    }
                    toolbarAction()
                }
            }
            val selectMenuItem = { menuItem?.let { selection.toggle(it.id) }; Unit }
            menuTrack?.let {
                TrackMenu(it, onDismiss = { menuTrack = null }, onRemoveFromPlaylist = removeMenuItem, onSelect = selectMenuItem)
            }
            menuSong?.let { song ->
                LocalSongMenu(
                    song = song,
                    onDelete = { deleteSongs(listOf(song)) },
                    onSelect = selectMenuItem,
                    onDismiss = { menuSong = null },
                    onRemoveFromPlaylist = removeMenuItem,
                )
            }
        }
    }
}
