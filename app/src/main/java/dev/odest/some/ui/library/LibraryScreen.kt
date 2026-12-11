package dev.odest.some.ui.library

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
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material.icons.outlined.VideoLibrary
import androidx.compose.material3.Button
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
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
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.net.toUri
import androidx.graphics.shapes.RoundedPolygon
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.library.LocalMedia
import dev.odest.some.library.LocalSong
import dev.odest.some.library.LocalVideo
import dev.odest.some.player.formatTime
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.PagerSection
import dev.odest.some.ui.components.SectionPager
import dev.odest.some.ui.components.SectionSwitcherAreaHeight
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.TrackRowEnding
import dev.odest.some.ui.components.currentTrackSemantics
import dev.odest.some.ui.components.musicRowColor
import dev.odest.some.ui.components.musicRowSupportingColor
import dev.odest.some.ui.components.segmentedShape

/** The kinds of media the Library tab shows, in switcher order. */
private enum class LibrarySection(override val label: Int, override val icon: ImageVector) : PagerSection {
    MUSIC(R.string.library_music, Icons.Outlined.MusicNote),
    VIDEOS(R.string.library_videos, Icons.Outlined.SmartDisplay),
}

/**
 * The Library tab: the videos and music on the device, each behind its own read permission, side
 * by side in a [SectionPager]. The lists reload whenever the screen resumes, so new files and newly
 * granted access show up.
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
    viewModel: LibraryViewModel = viewModel(),
    currentMusicUri: Uri? = null,
) {
    val context = LocalContext.current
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
    val fill = Modifier
        .fillMaxSize()
        .padding(top = SectionSwitcherAreaHeight, bottom = bottomPadding)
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
            LibrarySection.VIDEOS -> if (!videoGranted) {
                PermissionRequest(
                    permission = LocalMedia.videoPermission,
                    icon = Icons.Outlined.VideoLibrary,
                    title = stringResource(R.string.library_video_permission_title),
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
                    icon = Icons.Outlined.LibraryMusic,
                    title = stringResource(R.string.library_music_permission_title),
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
                        shape = MaterialShapes.Clover4Leaf,
                        message = stringResource(R.string.library_no_music),
                        modifier = fill,
                    )
                    else -> MusicList(music!!, bottomPadding, currentMusicUri, onPlayMusic)
                }
            }
        }
    }
}

private fun android.content.Context.isGranted(permission: String) =
    ContextCompat.checkSelfPermission(this, permission) == PackageManager.PERMISSION_GRANTED

/**
 * Explains why access is needed, with a button that asks for it. Once the system stops showing
 * the dialog (after the user denies it repeatedly), the button opens the app's settings instead.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PermissionRequest(
    permission: String,
    icon: ImageVector,
    title: String,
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

    EmptyState(
        icon = icon,
        shape = MaterialShapes.Clover4Leaf,
        title = title,
        message = message,
        modifier = modifier,
        action = {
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
        },
    )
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
    // Resolved once here rather than in every cell, and again when the language changes.
    val context = LocalContext.current
    val locales = LocalConfiguration.current.locales
    val formatSize: (Long) -> String = remember(context, locales) { { bytes -> Formatter.formatShortFileSize(context, bytes) } }

    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = 160.dp),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SectionSwitcherAreaHeight, bottom = 16.dp + bottomPadding),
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

/**
 * Songs as one segmented group: rounded ends, tight corners between the rows. Each cover is cut to
 * the song's own Material shape.
 */
@Composable
private fun MusicList(
    music: List<LocalSong>,
    bottomPadding: Dp,
    currentMusicUri: Uri?,
    onPlayMusic: (List<LocalSong>, Int) -> Unit,
) {
    LazyColumn(
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = SectionSwitcherAreaHeight, bottom = 16.dp + bottomPadding),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        itemsIndexed(music, key = { _, song -> song.id }, contentType = { _, _ -> CONTENT_TYPE_SONG }) { index, song ->
            SongRow(
                song = song,
                shape = segmentedShape(index, music.size),
                artShape = coverShape(song.id),
                isCurrent = song.uri == currentMusicUri,
                onClick = { onPlayMusic(music, index) },
            )
        }
    }
}

/** The album cover next to the title, artist and duration. */
@Composable
private fun SongRow(song: LocalSong, shape: Shape, artShape: Shape, isCurrent: Boolean, onClick: () -> Unit) {
    Surface(
        onClick = onClick,
        shape = shape,
        color = musicRowColor(isCurrent),
        modifier = Modifier.fillMaxWidth().currentTrackSemantics(isCurrent),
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
