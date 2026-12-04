package dev.odest.remedia.ui.library

import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import android.text.format.Formatter
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.LibraryMusic
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.net.toUri
import androidx.graphics.shapes.RoundedPolygon
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.library.LocalMedia
import dev.odest.remedia.library.LocalSong
import dev.odest.remedia.library.LocalVideo
import dev.odest.remedia.player.formatTime
import dev.odest.remedia.ui.components.EmptyState
import dev.odest.remedia.ui.components.segmentedShape
import kotlin.math.roundToInt

/** The kinds of media the Library tab shows, in switcher order. */
private enum class LibrarySection(val label: Int, val icon: ImageVector) {
    MUSIC(R.string.library_music, Icons.Outlined.LibraryMusic),
    VIDEOS(R.string.library_videos, Icons.Outlined.VideoLibrary),
}

/**
 * The Library tab: the videos and music on the device, each behind its own read permission.
 * The lists reload whenever the screen resumes, so new files and newly granted access show up.
 *
 * @param titleCollapsedFraction How far the title bar has scrolled away, from 0 to 1.
 * @param onOpenVideo Called when a video is tapped.
 * @param onPlayMusic Called when a song is tapped, with the whole list and the tapped song's index.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LibraryScreen(
    contentPadding: PaddingValues,
    titleCollapsedFraction: () -> Float,
    onOpenVideo: (Uri) -> Unit,
    onPlayMusic: (songs: List<LocalSong>, index: Int) -> Unit,
    viewModel: LibraryViewModel = viewModel(),
) {
    val context = LocalContext.current
    var section by rememberSaveable { mutableIntStateOf(LibrarySection.MUSIC.ordinal) }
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
    Box(
        Modifier
            .fillMaxSize()
            .padding(
                start = contentPadding.calculateStartPadding(layoutDirection),
                top = contentPadding.calculateTopPadding(),
                end = contentPadding.calculateEndPadding(layoutDirection),
            )
            .consumeWindowInsets(contentPadding),
    ) {
        val fill = Modifier
            .fillMaxSize()
            .padding(top = SwitcherAreaHeight, bottom = bottomPadding)
        when (LibrarySection.entries[section]) {
            LibrarySection.VIDEOS -> if (!videoGranted) {
                PermissionRequest(
                    permission = LocalMedia.videoPermission,
                    message = stringResource(R.string.library_video_permission),
                    onGranted = {
                        videoGranted = true
                        viewModel.refresh(videos = true, music = false)
                    },
                    modifier = fill,
                )
            } else {
                val videos by viewModel.videos.collectAsStateWithLifecycle()
                when {
                    videos == null -> Loading(fill)
                    videos!!.isEmpty() -> LibraryEmpty(
                        icon = Icons.Outlined.VideoLibrary,
                        shape = MaterialShapes.Clover4Leaf,
                        message = stringResource(R.string.library_no_videos),
                        modifier = fill,
                    )
                    else -> VideoGrid(videos!!, bottomPadding, onOpenVideo)
                }
            }
            LibrarySection.MUSIC -> if (!musicGranted) {
                PermissionRequest(
                    permission = LocalMedia.musicPermission,
                    message = stringResource(R.string.library_music_permission),
                    onGranted = {
                        musicGranted = true
                        viewModel.refresh(videos = false, music = true)
                    },
                    modifier = fill,
                )
            } else {
                val music by viewModel.music.collectAsStateWithLifecycle()
                when {
                    music == null -> Loading(fill)
                    music!!.isEmpty() -> LibraryEmpty(
                        icon = Icons.Outlined.LibraryMusic,
                        shape = MaterialShapes.Cookie9Sided,
                        message = stringResource(R.string.library_no_music),
                        modifier = fill,
                    )
                    else -> MusicList(music!!, bottomPadding, onPlayMusic)
                }
            }
        }

        SectionSwitcher(
            selected = LibrarySection.entries[section],
            onSelect = { section = it.ordinal },
            modifier = Modifier
                .align(Alignment.TopCenter)
                // Under the title it sits right below the bar. As the title scrolls away it moves
                // down to 16dp below the status bar, as far as it is from the sides. Read during
                // layout, so scrolling doesn't recompose it.
                .offset { IntOffset(0, (SwitcherEdgeMargin.toPx() * titleCollapsedFraction()).roundToInt()) }
                .fillMaxWidth()
                .padding(horizontal = SwitcherEdgeMargin),
        )
    }
}

/**
 * The gap between the switcher and the list, matching the room the app bar leaves under its title
 * so the switcher sits halfway between the two.
 */
private val SwitcherGap = 20.dp

/** The switcher's distance from the sides, and from the top once the title has scrolled away. */
private val SwitcherEdgeMargin = 16.dp

/** The room the floating section switcher takes at the top, which the lists start below. */
private val SwitcherAreaHeight = FloatingToolbarDefaults.ContainerSize + SwitcherGap

private fun android.content.Context.isGranted(permission: String) =
    ContextCompat.checkSelfPermission(this, permission) == PackageManager.PERMISSION_GRANTED

/**
 * Connected toggle buttons that switch between music and videos, in a floating toolbar whose
 * container and shadow set it apart from the list scrolling underneath.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SectionSwitcher(
    selected: LibrarySection,
    onSelect: (LibrarySection) -> Unit,
    modifier: Modifier = Modifier,
) {
    HorizontalFloatingToolbar(
        expanded = true,
        colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors(),
        modifier = modifier,
    ) {
        val sections = LibrarySection.entries
        sections.forEachIndexed { index, item ->
            if (index > 0) Spacer(Modifier.width(ButtonGroupDefaults.ConnectedSpaceBetween))
            ToggleButton(
                checked = item == selected,
                onCheckedChange = { onSelect(item) },
                shapes = when (index) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    sections.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
                modifier = Modifier
                    .weight(1f)
                    .semantics { role = Role.RadioButton },
            ) {
                Icon(item.icon, contentDescription = null)
                Spacer(Modifier.size(ToggleButtonDefaults.IconSpacing))
                Text(stringResource(item.label))
            }
        }
    }
}

/**
 * Explains why access is needed, with a button that asks for it. Once the system stops showing
 * the dialog (after the user denies it repeatedly), the button opens the app's settings instead.
 */
@Composable
private fun PermissionRequest(
    permission: String,
    message: String,
    onGranted: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val activity = LocalActivity.current
    var blocked by rememberSaveable(permission) { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(RequestPermission()) { granted ->
        if (granted) {
            onGranted()
        } else if (activity != null && !ActivityCompat.shouldShowRequestPermissionRationale(activity, permission)) {
            blocked = true
        }
    }

    Column(
        modifier = modifier.padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = message,
            style = MaterialTheme.typography.bodyLarge,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(16.dp))
        if (blocked) {
            Button(
                onClick = {
                    context.startActivity(
                        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, "package:${context.packageName}".toUri()),
                    )
                },
            ) {
                Text(stringResource(R.string.library_open_settings))
            }
        } else {
            Button(onClick = { launcher.launch(permission) }) {
                Text(stringResource(R.string.library_allow_access))
            }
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

@Composable
private fun VideoGrid(videos: List<LocalVideo>, bottomPadding: Dp, onOpenVideo: (Uri) -> Unit) {
    // Resolved once here rather than in every cell.
    val context = LocalContext.current
    val formatSize: (Long) -> String = remember(context) { { bytes -> Formatter.formatShortFileSize(context, bytes) } }

    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = 160.dp),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SwitcherAreaHeight, bottom = 16.dp + bottomPadding),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        items(videos, key = LocalVideo::id, contentType = { CONTENT_TYPE_VIDEO }) { video ->
            VideoCell(
                video = video,
                size = formatSize(video.sizeBytes),
                onClick = { onOpenVideo(video.uri) },
            )
        }
    }
}

/** A frame from the video with its duration, above the title and file size. */
@Composable
private fun VideoCell(video: LocalVideo, size: String, onClick: () -> Unit) {
    Column(
        Modifier
            .clip(MaterialTheme.shapes.large)
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .clip(MaterialTheme.shapes.large)
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
            contentAlignment = Alignment.Center,
        ) {
            // Shows until the frame loads, and stays when the video has none.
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
            if (video.durationMs > 0) {
                Surface(
                    color = Color.Black.copy(alpha = 0.7f),
                    contentColor = Color.White,
                    shape = MaterialTheme.shapes.small,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(6.dp),
                ) {
                    Text(
                        text = formatTime(video.durationMs),
                        style = MaterialTheme.typography.labelSmall,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                    )
                }
            }
        }
        Text(
            text = video.title,
            style = MaterialTheme.typography.titleSmall,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 4.dp, end = 4.dp, top = 8.dp),
        )
        Text(
            text = size,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 4.dp, end = 4.dp, bottom = 4.dp),
        )
    }
}

/** Songs as one segmented group: rounded ends, tight corners between the rows. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun MusicList(music: List<LocalSong>, bottomPadding: Dp, onPlayMusic: (List<LocalSong>, Int) -> Unit) {
    // Built once here rather than in every row.
    val artShape = MaterialShapes.Cookie4Sided.toShape()

    LazyColumn(
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SwitcherAreaHeight, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(music, key = { _, song -> song.id }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, song ->
            SongRow(
                song = song,
                shape = segmentedShape(index, music.size),
                artShape = artShape,
                onClick = { onPlayMusic(music, index) },
            )
        }
    }
}

/** The album cover next to the title, artist and duration. */
@Composable
private fun SongRow(song: LocalSong, shape: Shape, artShape: Shape, onClick: () -> Unit) {
    Surface(
        onClick = onClick,
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(52.dp)
                    .clip(artShape)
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
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    text = song.title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = listOfNotNull(song.artist, formatTime(song.durationMs).takeIf { song.durationMs > 0 })
                        .joinToString(" · "),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
