package dev.odest.some.ui.music

import android.os.Build
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.window.core.layout.WindowSizeClass
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.QueueMusic
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material.icons.filled.RepeatOne
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconToggleButton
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
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.util.ExperimentalApi
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.material3.indicator.ProgressSlider
import androidx.media3.ui.compose.state.rememberNextButtonState
import androidx.media3.ui.compose.state.rememberPlayPauseButtonState
import androidx.media3.ui.compose.state.rememberPreviousButtonState
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import androidx.media3.ui.compose.state.rememberRepeatButtonState
import androidx.media3.ui.compose.state.rememberShuffleButtonState
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.ui.components.rememberLike
import dev.odest.some.youtube.MusicCollection
import dev.odest.some.music.cover
import dev.odest.some.music.toLikedSong
import androidx.media3.common.MediaItem
import dev.odest.some.music.artistLinks
import dev.odest.some.ui.components.ArtistLinks
import dev.odest.some.player.formatTime

/** The widest the cover grows, so it stays reasonable on tablets. */
private val MaxCoverSize = 500.dp
private val ArtworkBlur = 16.dp
private val SourceTitlePadding = 8.dp
private val SourceTargetHeight = 48.dp
private val SourceArrowSize = 16.dp
private val SourceArrowGap = 4.dp
private val LikeTitleGap = 4.dp

@Composable
internal fun MusicArtworkBackdrop(cover: Any?, baseColor: Color = MaterialTheme.colorScheme.surface) {
    // Blur needs Android 12; older versions keep the plain surface.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        AsyncImage(
            model = cover,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer { alpha = 0.5f }
                .blur(ArtworkBlur),
        )
    }
    Box(
        Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    0f to baseColor.copy(alpha = 0.3f),
                    1f to baseColor,
                ),
            ),
    )
}

/**
 * The full-screen music player: a large cover over a blurred copy of it, the title and artist,
 * the seek bar and the transport controls. Swiping the cover skips, and the queue opens in a
 * sheet. In landscape the cover sits beside the controls.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun MusicPlayer(
    player: Player,
    nowPlaying: NowPlayingState,
    source: MusicCollection?,
    onOpenSource: (MusicCollection) -> Unit,
    onCollapse: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var showQueue by rememberSaveable { mutableStateOf(false) }
    val cover = nowPlaying.mediaItem?.cover

    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
        MusicArtworkBackdrop(cover)

        BoxWithConstraints(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing),
        ) {
            // Side by side only when the window is too short to stack a cover over the controls,
            // as on a phone held sideways: a compact height, below 480 dp. A square window, such
            // as an unfolded foldable, has room to stack them.
            val sideBySide = maxHeight < WindowSizeClass.HEIGHT_DP_MEDIUM_LOWER_BOUND.dp
            Column(Modifier.fillMaxSize()) {
                TopBar(
                    sourceTitle = source?.title,
                    onOpenSource = { source?.let(onOpenSource) },
                    onCollapse = onCollapse,
                    onOpenQueue = { showQueue = true },
                )
                if (sideBySide) {
                    Row(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.spacedBy(32.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // The cover and the controls share the width; the cover is as large a
                        // square as fits its half, so it never crowds the controls out.
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight(),
                            contentAlignment = Alignment.Center,
                        ) {
                            PlayerCover(
                                player = player,
                                model = cover,
                                modifier = Modifier
                                    .widthIn(max = MaxCoverSize)
                                    .aspectRatio(1f, matchHeightConstraintsFirst = true),
                            )
                        }
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .widthIn(max = MaxCoverSize),
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Details(player, nowPlaying)
                        }
                    }
                } else {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 16.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        // The cover takes the room the details leave, as large a square as fits,
                        // so on short screens it shrinks instead of pushing the controls off.
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth()
                                .padding(vertical = 16.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            PlayerCover(
                                player = player,
                                model = cover,
                                modifier = Modifier
                                    .widthIn(max = MaxCoverSize)
                                    .aspectRatio(1f),
                            )
                        }
                        Column(
                            Modifier
                                .widthIn(max = MaxCoverSize)
                                .fillMaxWidth(),
                        ) {
                            Details(player, nowPlaying)
                        }
                        Spacer(Modifier.height(24.dp))
                    }
                }
            }
        }
    }

    if (showQueue) {
        QueueSheet(player = player, nowPlaying = nowPlaying, onDismiss = { showQueue = false })
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TopBar(
    sourceTitle: String?,
    onOpenSource: () -> Unit,
    onCollapse: () -> Unit,
    onOpenQueue: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FilledTonalIconButton(onClick = onCollapse, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Filled.KeyboardArrowDown, contentDescription = stringResource(R.string.music_collapse))
        }
        if (sourceTitle.isNullOrBlank()) {
            Spacer(Modifier.weight(1f))
        } else {
            Column(
                modifier = Modifier.weight(1f).padding(horizontal = SourceTitlePadding)
                    .clip(MaterialTheme.shapes.large)
                    .clickable(role = Role.Button, onClickLabel = stringResource(R.string.music_open_source), onClick = onOpenSource)
                    .heightIn(min = SourceTargetHeight),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    text = stringResource(R.string.music_playing_from),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(SourceArrowGap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = sourceTitle,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, Modifier.size(SourceArrowSize))
                }
            }
        }
        FilledTonalIconButton(onClick = onOpenQueue, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.AutoMirrored.Filled.QueueMusic, contentDescription = stringResource(R.string.music_up_next))
        }
    }
}

/** The cover, which shrinks a little while paused. Swiping it skips. */
@Composable
private fun PlayerCover(player: Player, model: Any?, modifier: Modifier = Modifier) {
    val playPause = rememberPlayPauseButtonState(player)
    val scale by animateFloatAsState(
        targetValue = if (playPause.showPlay) 0.88f else 1f,
        animationSpec = MaterialTheme.motionScheme.defaultSpatialSpec(),
        label = "coverScale",
    )
    Cover(
        model = model,
        modifier = modifier
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(MaterialTheme.shapes.extraLarge)
            .swipeToSkip(player),
    )
}

/**
 * Title and artist, the seek bar with its times, and the transport controls. While the seek bar
 * is dragged, the elapsed time shows where it points; the song seeks once it is let go.
 */
@androidx.annotation.OptIn(UnstableApi::class, ExperimentalApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Details(player: Player, nowPlaying: NowPlayingState) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        LikeButton(nowPlaying.mediaItem)
        Spacer(Modifier.height(LikeTitleGap))
        Text(
            text = nowPlaying.metadata.title?.toString().orEmpty(),
            style = MaterialTheme.typography.headlineSmall,
            maxLines = 1,
            modifier = Modifier.basicMarquee(),
        )
        // From the queued item, which changes at once on a skip, unlike the service's metadata.
        ArtistLinks(nowPlaying.mediaItem?.artistLinks.orEmpty()) { linkModifier ->
            Text(
                text = nowPlaying.metadata.artist?.toString() ?: stringResource(R.string.music_unknown_artist),
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                modifier = linkModifier.basicMarquee(),
            )
        }
    }
    Spacer(Modifier.height(16.dp))

    val progress = rememberProgressStateWithTickInterval(player, tickIntervalMs = 1_000)
    // Where the dragged thumb points, or null while the seek bar isn't dragged.
    var scrubPositionMs by remember { mutableStateOf<Long?>(null) }
    ProgressSlider(
        player = player,
        onValueChange = { fraction ->
            if (progress.durationMs > 0) scrubPositionMs = (fraction * progress.durationMs).toLong()
        },
        onValueChangeFinished = { scrubPositionMs = null },
        modifier = Modifier.fillMaxWidth(),
    )
    // Tabular digits keep the times from shifting as they tick.
    val timeStyle = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum")
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(formatTime(scrubPositionMs ?: progress.currentPositionMs), style = timeStyle, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(formatTime(progress.durationMs), style = timeStyle, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    Spacer(Modifier.height(16.dp))

    Controls(player)
}

/**
 * Likes the song playing, or takes the like back. It waits until the liked songs have been read,
 * and stays off for a file another app shared, which can't be found again later.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun LikeButton(item: MediaItem?) {
    // From the queued item, which changes at once on a skip.
    val like = rememberLike(remember(item) { item?.toLikedSong() })
    IconToggleButton(
        checked = like.isOn,
        onCheckedChange = { like.toggle() },
        enabled = like.enabled,
        shapes = IconButtonDefaults.toggleableShapes(),
    ) {
        Icon(like.icon, contentDescription = stringResource(like.label))
    }
}

/** Shuffle, previous, play/pause, next and repeat. */
@androidx.annotation.OptIn(UnstableApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Controls(player: Player) {
    val shuffle = rememberShuffleButtonState(player)
    val previous = rememberPreviousButtonState(player)
    val playPause = rememberPlayPauseButtonState(player)
    val next = rememberNextButtonState(player)
    val repeat = rememberRepeatButtonState(player)

    // Shuffle and repeat at the edges, and previous, play/pause and next together in the middle,
    // with the standard gap between them. The two sides match, so play/pause stays centered.
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconToggleButton(
            checked = shuffle.shuffleOn,
            onCheckedChange = { shuffle.onClick() },
            enabled = shuffle.isEnabled,
            shapes = IconButtonDefaults.toggleableShapes(),
        ) {
            Icon(Icons.Filled.Shuffle, contentDescription = stringResource(R.string.music_shuffle))
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(TransportGap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FilledTonalIconButton(
                onClick = previous::onClick,
                enabled = previous.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(IconButtonDefaults.mediumContainerSize()),
            ) {
                Icon(
                    imageVector = Icons.Filled.SkipPrevious,
                    contentDescription = stringResource(R.string.music_previous),
                    modifier = Modifier.size(IconButtonDefaults.mediumIconSize),
                )
            }
            FilledIconButton(
                onClick = playPause::onClick,
                enabled = playPause.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(IconButtonDefaults.largeContainerSize()),
            ) {
                Icon(
                    imageVector = if (playPause.showPlay) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                    contentDescription = stringResource(if (playPause.showPlay) R.string.player_play else R.string.player_pause),
                    modifier = Modifier.size(IconButtonDefaults.largeIconSize),
                )
            }
            FilledTonalIconButton(
                onClick = next::onClick,
                enabled = next.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(IconButtonDefaults.mediumContainerSize()),
            ) {
                Icon(
                    imageVector = Icons.Filled.SkipNext,
                    contentDescription = stringResource(R.string.music_next),
                    modifier = Modifier.size(IconButtonDefaults.mediumIconSize),
                )
            }
        }
        IconToggleButton(
            checked = repeat.repeatModeState != Player.REPEAT_MODE_OFF,
            onCheckedChange = { repeat.onClick() },
            enabled = repeat.isEnabled,
            shapes = IconButtonDefaults.toggleableShapes(),
        ) {
            Icon(
                imageVector = if (repeat.repeatModeState == Player.REPEAT_MODE_ONE) Icons.Filled.RepeatOne else Icons.Filled.Repeat,
                contentDescription = stringResource(
                    when (repeat.repeatModeState) {
                        Player.REPEAT_MODE_ONE -> R.string.music_repeat_one
                        Player.REPEAT_MODE_ALL -> R.string.music_repeat_all
                        else -> R.string.music_repeat_off
                    },
                ),
            )
        }
    }
}

/** The gap between previous, play/pause and next. */
private val TransportGap = 8.dp
