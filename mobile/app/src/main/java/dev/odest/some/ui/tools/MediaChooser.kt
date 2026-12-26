package dev.odest.some.ui.tools

import android.net.Uri
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ContainedLoadingIndicator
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.library.ListOrder
import dev.odest.some.library.LocalMedia
import dev.odest.some.library.OrderedList
import dev.odest.some.library.SongSort
import dev.odest.some.library.VideoSort
import dev.odest.some.library.sortSongs
import dev.odest.some.library.sortVideos
import dev.odest.some.media.MediaTool
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.GroupGap
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.SectionPager
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.SegmentGap
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.isGranted
import dev.odest.some.ui.components.segmentedShape
import dev.odest.some.ui.home.MediaRow
import dev.odest.some.ui.library.LibraryViewModel
import dev.odest.some.ui.library.ListControls
import dev.odest.some.ui.library.SongRow
import dev.odest.some.ui.library.rememberListOrder
import dev.odest.some.ui.library.songSortLabel
import dev.odest.some.ui.library.videoSortLabel

/** The two kinds of files, for a tool that takes both. */
private enum class FileKind(override val label: Int, override val icon: ImageVector) : PagerSection {
    VIDEOS(R.string.video, Icons.Outlined.SmartDisplay),
    SONGS(R.string.music, Icons.Outlined.MusicNote),
}

private val RowWidth = Modifier.widthIn(max = ListMaxWidth)

/**
 * Where a file is chosen for [tool]: among the videos and the songs on the device that it can do
 * something with, in the order the library has them, or anywhere else through the system's picker,
 * which needs no access to anything.
 *
 * @param opening Whether what is in a file is being found out.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun MediaChooser(tool: MediaTool, opening: Boolean, bottomPadding: Dp, onOpen: (Uri) -> Unit) {
    Box(Modifier.fillMaxSize()) {
        when {
            tool.takesSongs && tool.takesVideos -> SectionPager(FileKind.entries, Modifier.fillMaxSize()) { index ->
                Files(FileKind.entries[index], tool, SectionSwitcherAreaHeight, bottomPadding, onOpen)
            }
            tool.takesSongs -> Files(FileKind.SONGS, tool, EdgePadding, bottomPadding, onOpen)
            else -> Files(FileKind.VIDEOS, tool, EdgePadding, bottomPadding, onOpen)
        }
        if (opening) ContainedLoadingIndicator(Modifier.align(Alignment.Center))
    }
}

@Composable
private fun Files(kind: FileKind, tool: MediaTool, top: Dp, bottomPadding: Dp, onOpen: (Uri) -> Unit) {
    val context = LocalContext.current
    val library: LibraryViewModel = viewModel()
    val isVideos = kind == FileKind.VIDEOS
    val needed = if (isVideos) LocalMedia.videoPermission else LocalMedia.musicPermission
    var allowed by remember { mutableStateOf(context.isGranted(needed)) }
    LifecycleResumeEffect(library, allowed) {
        allowed = context.isGranted(needed)
        val stop = library.observeMedia(videos = allowed && isVideos, music = allowed && !isVideos)
        onPauseOrDispose { stop() }
    }
    val picker = rememberLauncherForActivityResult(OpenDocument()) { uri -> uri?.let(onOpen) }

    val songs by library.music.collectAsStateWithLifecycle()
    val videos by library.videos.collectAsStateWithLifecycle()
    val songOrder = rememberListOrder(OrderedList.DEVICE_SONGS, SongSort.entries, ListOrder(SongSort.TITLE))
    val videoOrder = rememberListOrder(OrderedList.DEVICE_VIDEOS, VideoSort.entries, ListOrder(VideoSort.RECENT))
    val shownSongs = remember(songs, songOrder.order, tool) {
        songOrder.order?.let { order -> songs?.filter { tool.takes(it.fileName ?: "") }?.let { sortSongs(it, order) } }
    }
    val shownVideos = remember(videos, videoOrder.order, tool) {
        videoOrder.order?.let { order -> videos?.filter { tool.takes(it.fileName ?: "") }?.let { sortVideos(it, order) } }
    }

    val shown = if (isVideos) shownVideos else shownSongs
    LazyColumn(
        // Where it was comes back once there is something to scroll again.
        state = if (shown == null) remember { LazyListState() } else rememberLazyListState(),
        contentPadding = PaddingValues(start = EdgePadding, top = top, end = EdgePadding, bottom = EdgePadding + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(SegmentGap),
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "elsewhere") {
            ElsewhereCard(tool) {
                val kinds = listOfNotNull("video/*".takeIf { tool.takesVideos }, "audio/*".takeIf { tool.takesSongs })
                picker.launch(kinds.toTypedArray())
            }
        }
        if (!allowed) {
            item(key = "permission") {
                PermissionRequest(
                    permission = needed,
                    icon = if (isVideos) Icons.Outlined.VideoLibrary else Icons.Outlined.LibraryMusic,
                    title = stringResource(if (isVideos) R.string.library_video_permission_title else R.string.library_music_permission_title),
                    message = stringResource(if (isVideos) R.string.library_video_permission else R.string.library_music_permission),
                    onGranted = { allowed = true },
                    modifier = RowWidth.fillMaxWidth().padding(vertical = GroupGap * 2),
                )
            }
            return@LazyColumn
        }
        item(key = "header") {
            OnDeviceHeader {
                if (isVideos) {
                    videoOrder.order?.let { ListControls(VideoSort.entries, it, { sort -> videoSortLabel(sort) }, videoOrder.onOrder) }
                } else {
                    songOrder.order?.let { ListControls(SongSort.entries, it, { sort -> songSortLabel(sort) }, songOrder.onOrder) }
                }
            }
        }
        if (isVideos) {
            files(shownVideos, R.string.library_no_videos, Icons.Outlined.VideoLibrary, { it.id }) { video, index, count ->
                Surface(
                    onClick = { onOpen(video.uri) },
                    shape = segmentedShape(index, count),
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    modifier = RowWidth.fillMaxWidth(),
                ) {
                    MediaRow(
                        image = video.thumbnail,
                        title = video.title,
                        details = Formatter.formatShortFileSize(context, video.sizeBytes),
                        duration = video.durationMs.takeIf { it > 0 }?.div(1_000),
                    )
                }
            }
        } else {
            files(shownSongs, R.string.library_no_music, Icons.Outlined.LibraryMusic, { it.id }) { song, index, count ->
                SongRow(
                    song = song,
                    shape = segmentedShape(index, count),
                    artShape = coverShape(song.id),
                    isCurrent = false,
                    onClick = { onOpen(song.uri) },
                    onLongClick = null,
                    modifier = RowWidth,
                )
            }
        }
    }
}

/** The [files], or that there are none, or that they are still being looked for while they are null. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private fun <T> LazyListScope.files(
    files: List<T>?,
    none: Int,
    icon: ImageVector,
    key: (T) -> Long,
    row: @Composable (file: T, index: Int, count: Int) -> Unit,
) {
    when {
        files == null -> item(key = "loading") {
            Box(RowWidth.fillMaxWidth().padding(GroupGap), contentAlignment = Alignment.Center) { LoadingIndicator() }
        }
        files.isEmpty() -> item(key = "none") {
            TransferPanel(title = stringResource(none), message = null, modifier = RowWidth) {
                PanelSign(icon, MaterialShapes.Clover4Leaf)
            }
        }
        else -> itemsIndexed(files, key = { _, file -> key(file) }) { index, file -> row(file, index, files.size) }
    }
}

/** Opens the system's picker, for files that aren't in the library. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ElsewhereCard(tool: MediaTool, onClick: () -> Unit) {
    TransferPanel(
        title = null,
        message = stringResource(tool.kinds),
        modifier = RowWidth,
        action = {
            val height = ButtonDefaults.MediumContainerHeight
            Button(
                onClick = onClick,
                shapes = ButtonDefaults.shapesFor(height),
                contentPadding = ButtonDefaults.contentPaddingFor(height, hasStartIcon = true),
                modifier = Modifier.heightIn(min = height),
            ) {
                Icon(Icons.Outlined.FolderOpen, contentDescription = null, Modifier.size(ButtonDefaults.iconSizeFor(height)))
                Spacer(Modifier.size(ButtonDefaults.iconSpacingFor(height)))
                Text(stringResource(R.string.media_choose), style = ButtonDefaults.textStyleFor(height))
            }
        },
    ) { PanelSign(tool.icon, tool.shape, small = true) }
}

@Composable
private fun OnDeviceHeader(controls: @Composable () -> Unit) {
    Spacer(Modifier.height(GroupGap - SegmentGap * 2))
    Row(
        horizontalArrangement = Arrangement.spacedBy(ItemGap),
        verticalAlignment = Alignment.CenterVertically,
        modifier = RowWidth.fillMaxWidth().heightIn(min = HeaderHeight),
    ) {
        Text(
            text = stringResource(R.string.library_on_device),
            style = MaterialTheme.typography.titleLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        controls()
    }
}
