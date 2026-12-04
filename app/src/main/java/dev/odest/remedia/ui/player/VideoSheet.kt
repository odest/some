package dev.odest.remedia.ui.player

import android.content.pm.ActivityInfo
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.PlayerSurface
import androidx.media3.ui.compose.SURFACE_TYPE_TEXTURE_VIEW
import androidx.media3.ui.compose.modifiers.resizeWithContentScale
import androidx.media3.ui.compose.state.rememberPlayPauseButtonState
import androidx.media3.ui.compose.state.rememberPresentationState
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import dev.odest.remedia.R
import dev.odest.remedia.player.OpenVideo
import dev.odest.remedia.player.VideoPlayer
import dev.odest.remedia.ui.music.fraction
import dev.odest.remedia.ui.theme.RemediaTheme

/**
 * The open video full screen. While [expanded], the system bars hide and the screen turns with
 * the device. Until the video is ready it shows a loading indicator or the error.
 *
 * @param onCollapse Called by the back button; the video keeps playing in the mini player.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VideoSheet(
    player: Player,
    video: OpenVideo,
    expanded: Boolean,
    onCollapse: () -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (expanded) {
        HideSystemBars()
        RotateWithSensor()
    }

    when (video.status) {
        OpenVideo.Status.READY -> VideoPlayer(
            player = player,
            title = video.title,
            onBack = onCollapse,
            modifier = modifier.fillMaxSize(),
        )
        OpenVideo.Status.LOADING -> PlayerPlaceholder(onCollapse, modifier) {
            LoadingIndicator()
        }
        OpenVideo.Status.ERROR -> PlayerPlaceholder(onCollapse, modifier) {
            Column(
                modifier = Modifier.padding(horizontal = 32.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = stringResource(R.string.video_load_error),
                    color = Color.White,
                    style = MaterialTheme.typography.bodyLarge,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(16.dp))
                Button(onClick = onRetry) {
                    Text(stringResource(R.string.retry))
                }
            }
        }
    }
}

/** A black screen with a back button, shown in place of the player until the video is ready. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PlayerPlaceholder(onBack: () -> Unit, modifier: Modifier, content: @Composable () -> Unit) {
    RemediaTheme(darkTheme = true) {
        Box(
            modifier = modifier
                .fillMaxSize()
                .background(Color.Black),
            contentAlignment = Alignment.Center,
        ) {
            content()
            FilledTonalIconButton(
                onClick = onBack,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                    .padding(8.dp),
            ) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
            }
        }
    }
}

/**
 * The compact video player above the navigation bar: the picture, the title, play/pause and
 * close, with a wavy progress line for files. Tapping it opens the full player.
 *
 * @param showVideo Whether to draw the picture here. A player draws on one surface at a time, so
 * this is false while the full player is on screen.
 */
@androidx.annotation.OptIn(UnstableApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VideoMiniPlayer(
    player: Player,
    video: OpenVideo,
    showVideo: Boolean,
    onExpand: () -> Unit,
    onClose: () -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val playPause = rememberPlayPauseButtonState(player)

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
                modifier = Modifier.padding(start = 10.dp, end = 6.dp, top = 10.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .width(96.dp)
                        .aspectRatio(16f / 9f)
                        .clip(MaterialTheme.shapes.medium)
                        .background(Color.Black),
                    contentAlignment = Alignment.Center,
                ) {
                    when {
                        video.status == OpenVideo.Status.LOADING -> LoadingIndicator(Modifier.size(32.dp))
                        video.status == OpenVideo.Status.READY && showVideo -> {
                            val presentation = rememberPresentationState(player)
                            // A texture view, unlike the default surface view, is clipped to the rounded corners.
                            PlayerSurface(
                                player = player,
                                surfaceType = SURFACE_TYPE_TEXTURE_VIEW,
                                modifier = Modifier.resizeWithContentScale(ContentScale.Fit, presentation.videoSizeDp),
                            )
                        }
                    }
                }
                Column(
                    Modifier
                        .weight(1f)
                        .padding(horizontal = 12.dp),
                ) {
                    Text(
                        text = video.title.orEmpty(),
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        modifier = Modifier.basicMarquee(),
                    )
                    when {
                        video.status == OpenVideo.Status.ERROR -> Text(
                            text = stringResource(R.string.video_load_error),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.error,
                            maxLines = 1,
                        )
                        video.isLive -> Text(
                            text = stringResource(R.string.player_live),
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                }
                if (video.status == OpenVideo.Status.ERROR) {
                    IconButton(onClick = onRetry, shapes = IconButtonDefaults.shapes()) {
                        Icon(Icons.Filled.Refresh, contentDescription = stringResource(R.string.retry))
                    }
                } else {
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
                }
                IconButton(onClick = onClose, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.player_close))
                }
            }
            // Live streams have no end to measure progress against.
            if (!video.isLive && video.status == OpenVideo.Status.READY) {
                val progress = rememberProgressStateWithTickInterval(player, tickIntervalMs = 500)
                LinearWavyProgressIndicator(
                    progress = { progress.fraction() },
                    amplitude = { if (playPause.showPlay) 0f else 1f },
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 16.dp, bottom = 10.dp),
                )
            }
        }
    }
}

/** Hides the status and navigation bars while in composition; a swipe from the edge shows them briefly. */
@Composable
internal fun HideSystemBars() {
    val window = LocalActivity.current?.window
    val view = LocalView.current
    DisposableEffect(window, view) {
        val controller = window?.let { WindowCompat.getInsetsController(it, view) }
        controller?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        controller?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { controller?.show(WindowInsetsCompat.Type.systemBars()) }
    }
}

/**
 * Turns the screen with the device while in composition, even when the system's auto-rotate
 * is off.
 */
@Composable
internal fun RotateWithSensor() {
    val activity = LocalActivity.current ?: return
    DisposableEffect(activity) {
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR
        onDispose {
            // A rotation recreates the activity; keep the setting so the new instance doesn't turn
            // back before it applies it again. The rest of the app follows the system setting.
            if (!activity.isChangingConfigurations) {
                activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
    }
}
