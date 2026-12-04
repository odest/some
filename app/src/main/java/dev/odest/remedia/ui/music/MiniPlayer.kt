package dev.odest.remedia.ui.music

import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.state.rememberNextButtonState
import androidx.media3.ui.compose.state.rememberPlayPauseButtonState
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.music.thumbnail

/**
 * The compact player above the navigation bar: cover, title and artist, play/pause and next,
 * with a wavy progress line. Tapping it opens the full player and swiping the text skips.
 * Dragging it up is handled by the caller through [modifier].
 */
@androidx.annotation.OptIn(UnstableApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun MiniPlayer(
    player: Player,
    nowPlaying: NowPlayingState,
    onExpand: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val playPause = rememberPlayPauseButtonState(player)
    val next = rememberNextButtonState(player)
    val progress = rememberProgressStateWithTickInterval(player, tickIntervalMs = 500)
    val isPlaying = !playPause.showPlay

    Surface(
        onClick = onExpand,
        shape = MaterialTheme.shapes.extraLarge,
        color = MaterialTheme.colorScheme.surfaceContainerHighest,
        // Lifts it off the list scrolling underneath.
        shadowElevation = 6.dp,
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        Column {
            Row(
                modifier = Modifier.padding(start = 10.dp, end = 6.dp, top = 10.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Cover(
                    model = nowPlaying.mediaItem?.thumbnail,
                    modifier = Modifier
                        .size(48.dp)
                        .clip(MaterialShapes.Cookie4Sided.toShape()),
                )
                Column(
                    Modifier
                        .weight(1f)
                        .padding(horizontal = 12.dp)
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
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        modifier = Modifier.basicMarquee(),
                    )
                }
                FilledIconButton(
                    onClick = playPause::onClick,
                    enabled = playPause.isEnabled,
                    shapes = IconButtonDefaults.shapes(),
                ) {
                    Icon(
                        imageVector = if (playPause.showPlay) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                        contentDescription = stringResource(
                            if (playPause.showPlay) R.string.player_play else R.string.player_pause,
                        ),
                    )
                }
                IconButton(onClick = next::onClick, enabled = next.isEnabled, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.Filled.SkipNext, contentDescription = stringResource(R.string.music_next))
                }
            }
            LinearWavyProgressIndicator(
                progress = { progress.fraction() },
                amplitude = { if (isPlaying) 1f else 0f },
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, bottom = 10.dp),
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
