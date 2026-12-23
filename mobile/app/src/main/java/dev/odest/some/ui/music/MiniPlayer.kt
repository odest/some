package dev.odest.some.ui.music

import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.state.rememberPlayPauseButtonState
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.music.cover
import dev.odest.some.music.coverSeed
import dev.odest.some.ui.components.coverShape

/**
 * The compact music player, as the content of the floating toolbar above the navigation bar:
 * cover, title and artist, and play/pause ringed by a wavy progress circle. Tapping it opens the
 * full player and swiping the text skips. Dragging it up is handled by the caller through
 * [modifier], which also sets its width.
 */
@androidx.annotation.OptIn(UnstableApi::class)
@Composable
fun MiniPlayer(
    player: Player,
    nowPlaying: NowPlayingState,
    onExpand: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val playPause = rememberPlayPauseButtonState(player)
    val progress = rememberProgressStateWithTickInterval(player, tickIntervalMs = 500)

    Row(
        modifier = modifier
            .clickable(onClick = onExpand)
            .padding(MiniPlayerPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Cover(
            model = nowPlaying.mediaItem?.cover,
            modifier = Modifier
                .size(MiniPlayerContentHeight)
                // The song's own shape, as in the lists.
                .clip(coverShape(nowPlaying.mediaItem?.coverSeed ?: 0L)),
        )
        Column(
            Modifier
                .weight(1f)
                .padding(horizontal = MiniPlayerTextPadding)
                .swipeToSkip(player),
        ) {
            Text(
                text = nowPlaying.metadata.title?.toString().orEmpty(),
                style = MaterialTheme.typography.titleSmall,
                maxLines = 1,
                modifier = Modifier.basicMarquee(),
            )
            Text(
                text = nowPlaying.metadata.artist?.toString() ?: stringResource(R.string.music_unknown_artist),
                style = MaterialTheme.typography.bodyMedium,
                // Quieter than the title, in the toolbar's own content color.
                color = LocalContentColor.current.copy(alpha = MINI_PLAYER_SUPPORTING_ALPHA),
                maxLines = 1,
                modifier = Modifier.basicMarquee(),
            )
        }
        MiniPlayPauseButton(
            showPlay = playPause.showPlay,
            enabled = playPause.isEnabled,
            onClick = playPause::onClick,
            progress = { progress.fraction() },
        )
    }
}

/** The padding around a mini player's content inside the toolbar. */
internal val MiniPlayerPadding = 8.dp

/** The height of a mini player's content, so the toolbar keeps its standard height. */
internal val MiniPlayerContentHeight = 48.dp

/** Between a mini player's text and the cover and button beside it. */
internal val MiniPlayerTextPadding = 12.dp

/**
 * The line under a mini player's title, quieter than the title in the vibrant toolbar's content
 * colour, which has no variant to use instead.
 */
internal const val MINI_PLAYER_SUPPORTING_ALPHA = 0.8f

/** The play/pause button inside its progress ring, clear of it, and its icon. */
private val MiniPlayButtonSize = 36.dp
private val MiniPlayIconSize = 20.dp

/**
 * A mini player's play/pause button, ringed by a wavy circle showing [progress] that waves while
 * it plays. Without [progress], as for live streams, there is no ring.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun MiniPlayPauseButton(
    showPlay: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
    progress: (() -> Float)?,
) {
    Box(Modifier.size(MiniPlayerContentHeight), contentAlignment = Alignment.Center) {
        if (progress != null) {
            CircularWavyProgressIndicator(
                progress = progress,
                // The default track nearly matches the vibrant toolbar; this follows its content.
                trackColor = LocalContentColor.current.copy(alpha = 0.3f),
                amplitude = { if (showPlay) 0f else 1f },
                modifier = Modifier.fillMaxSize(),
            )
        }
        FilledIconButton(
            onClick = onClick,
            enabled = enabled,
            shapes = IconButtonDefaults.shapes(),
            // Inside the ring, clear of it.
            modifier = Modifier.size(MiniPlayButtonSize),
        ) {
            Icon(
                imageVector = if (showPlay) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                contentDescription = stringResource(if (showPlay) R.string.player_play else R.string.player_pause),
                modifier = Modifier.size(MiniPlayIconSize),
            )
        }
    }
}

/** A song cover with a note icon behind it, which shows when there is no cover. */
@Composable
internal fun Cover(model: Any?, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier.background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Outlined.MusicNote,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        AsyncImage(
            model = model,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}

@androidx.annotation.OptIn(UnstableApi::class)
internal fun androidx.media3.ui.compose.state.ProgressStateWithTickInterval.fraction(): Float =
    if (durationMs > 0) (currentPositionMs.toFloat() / durationMs).coerceIn(0f, 1f) else 0f
