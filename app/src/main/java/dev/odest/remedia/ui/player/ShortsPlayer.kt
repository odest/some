package dev.odest.remedia.ui.player

import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconButtonDefaults.IconButtonWidthOption
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.keepScreenOn
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.media3.common.Player
import androidx.media3.common.listen
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.PlayerSurface
import androidx.media3.ui.compose.modifiers.resizeWithContentScale
import androidx.media3.ui.compose.state.rememberPlayPauseButtonState
import androidx.media3.ui.compose.state.rememberPresentationState
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import coil3.compose.AsyncImage
import dev.odest.remedia.R
import dev.odest.remedia.player.OpenVideo
import dev.odest.remedia.player.ShortsSession
import dev.odest.remedia.player.ShortsViewModel
import dev.odest.remedia.ui.theme.RemediaTheme
import dev.odest.remedia.youtube.YouTubeVideo

/**
 * The Shorts of [session] full screen, one per page: swiping up goes to the next, down to the one
 * before. The Short a swipe settles on plays and loops; tapping it pauses or plays it. While it
 * plays only the video shows; the back button, details and progress come back when it pauses,
 * loads or fails.
 *
 * @param onClose Called by the back button and the system back.
 */
@Composable
fun ShortsPlayer(viewModel: ShortsViewModel, session: ShortsSession, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    LightSystemBarIcons()

    val current by viewModel.current.collectAsStateWithLifecycle()
    val shorts = session.shorts
    val pagerState = rememberPagerState(initialPage = session.startIndex) { shorts.size }
    LaunchedEffect(pagerState, viewModel) {
        snapshotFlow { pagerState.settledPage }.collect(viewModel::select)
    }

    val ready = current?.status == OpenVideo.Status.READY
    val showChrome = !rememberIsPlaying(if (ready) viewModel.player else null)

    RemediaTheme(darkTheme = true) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black),
        ) {
            VerticalPager(
                state = pagerState,
                key = { shorts[it].url },
                modifier = Modifier.fillMaxSize(),
            ) { page ->
                val status = current?.takeIf { it.index == page }?.status
                ShortPage(
                    short = shorts[page],
                    // Only the Short on screen holds the player; the others show their thumbnail.
                    player = if (status == OpenVideo.Status.READY) viewModel.player else null,
                    status = status,
                    // Neighbours seen mid-swipe keep their details; only the playing Short hides them.
                    showDetails = status == null || showChrome,
                    onRetry = viewModel::retry,
                )
            }
            AnimatedVisibility(
                visible = showChrome,
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                    .padding(8.dp),
            ) {
                FilledTonalIconButton(onClick = onClose, shapes = IconButtonDefaults.shapes()) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
                }
            }
        }
    }
}

/**
 * One Short: its thumbnail until the video shows, the title and channel at the bottom over a
 * scrim, and while it plays, a thin progress bar along the bottom edge.
 *
 * @param player The player, while this Short is the one playing.
 * @param status How loading this Short goes, while it is the one on screen.
 * @param showDetails Whether the title, channel and progress bar show.
 */
@OptIn(UnstableApi::class)
@kotlin.OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ShortPage(
    short: YouTubeVideo,
    player: Player?,
    status: OpenVideo.Status?,
    showDetails: Boolean,
    onRetry: () -> Unit,
) {
    val playPause = player?.let { rememberPlayPauseButtonState(it) }
    val isPlaying = playPause != null && !playPause.showPlay
    Box(
        Modifier
            .fillMaxSize()
            .then(if (isPlaying) Modifier.keepScreenOn() else Modifier)
            .clickable(interactionSource = null, indication = null, enabled = playPause?.isEnabled == true) {
                playPause?.onClick()
            },
    ) {
        val presentation = player?.let { rememberPresentationState(it) }
        if (player != null && presentation != null) {
            // PlayerSurface must stay in composition so the player can attach to it.
            PlayerSurface(
                player = player,
                modifier = Modifier
                    .align(Alignment.Center)
                    .resizeWithContentScale(ContentScale.Fit, presentation.videoSizeDp),
            )
        }
        if (presentation == null || presentation.coverSurface) {
            // YouTube's thumbnail is the vertical frame between black bars; a 9:16 crop cuts them away.
            AsyncImage(
                model = short.thumbnailUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .align(Alignment.Center)
                    .fillMaxWidth()
                    .aspectRatio(9f / 16f),
            )
        }

        AnimatedVisibility(
            visible = showDetails,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.BottomStart)
                .fillMaxWidth(),
        ) {
            Details(short = short, modifier = Modifier.fillMaxWidth())
        }

        val isBuffering = player != null && rememberIsBuffering(player)
        when {
            status == OpenVideo.Status.LOADING || isBuffering -> ContainedLoadingIndicator(
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(72.dp),
            )
            status == OpenVideo.Status.ERROR -> Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
                modifier = Modifier
                    .align(Alignment.Center)
                    .padding(horizontal = 32.dp),
            ) {
                Text(
                    text = stringResource(R.string.video_load_error),
                    style = MaterialTheme.typography.bodyLarge,
                    color = Color.White,
                    textAlign = TextAlign.Center,
                )
                Button(onClick = onRetry) {
                    Text(stringResource(R.string.retry))
                }
            }
            playPause != null && playPause.showPlay -> FilledTonalIconButton(
                onClick = playPause::onClick,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(IconButtonDefaults.largeContainerSize(IconButtonWidthOption.Wide)),
            ) {
                Icon(
                    imageVector = Icons.Filled.PlayArrow,
                    contentDescription = stringResource(R.string.player_play),
                    modifier = Modifier.size(IconButtonDefaults.largeIconSize),
                )
            }
        }

        if (player != null) {
            AnimatedVisibility(
                visible = showDetails,
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)),
            ) {
                Progress(player = player, modifier = Modifier.fillMaxWidth())
            }
        }
    }
}

/** The title and channel over a scrim, above the navigation bar. */
@Composable
private fun Details(short: YouTubeVideo, modifier: Modifier) {
    Column(
        modifier
            .background(Brush.verticalGradient(0f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.7f)))
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal))
            .padding(start = 16.dp, end = 16.dp, top = 48.dp, bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        short.channelName?.let {
            Text(
                text = it,
                style = MaterialTheme.typography.titleSmall,
                color = Color.White,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Text(
            text = short.title,
            style = MaterialTheme.typography.bodyMedium,
            color = Color.White,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** How far the Short has played, as a thin bar. */
@OptIn(UnstableApi::class)
@Composable
private fun Progress(player: Player, modifier: Modifier) {
    val progress = rememberProgressStateWithTickInterval(player, tickIntervalMs = 100)
    LinearProgressIndicator(
        progress = {
            val duration = progress.durationMs
            if (duration > 0) (progress.currentPositionMs.toFloat() / duration).coerceIn(0f, 1f) else 0f
        },
        color = Color.White,
        trackColor = Color.White.copy(alpha = 0.3f),
        drawStopIndicator = {},
        gapSize = 0.dp,
        modifier = modifier,
    )
}

/** Whether [player] is playing; false while it buffers, is paused, or there is none. */
@Composable
private fun rememberIsPlaying(player: Player?): Boolean {
    val isPlaying by produceState(player?.isPlaying == true, player) {
        value = player?.isPlaying == true
        player?.listen { events ->
            if (events.contains(Player.EVENT_IS_PLAYING_CHANGED)) value = isPlaying
        }
    }
    return isPlaying
}

@Composable
private fun rememberIsBuffering(player: Player): Boolean {
    val isBuffering by produceState(player.playbackState == Player.STATE_BUFFERING, player) {
        player.listen { events ->
            if (events.contains(Player.EVENT_PLAYBACK_STATE_CHANGED)) {
                value = playbackState == Player.STATE_BUFFERING
            }
        }
    }
    return isBuffering
}

/** Light status and navigation bar icons while in composition, since the Shorts are on black. */
@Composable
private fun LightSystemBarIcons() {
    val window = LocalActivity.current?.window
    val view = LocalView.current
    DisposableEffect(window, view) {
        val controller = window?.let { WindowCompat.getInsetsController(it, view) }
        val lightStatusBars = controller?.isAppearanceLightStatusBars
        val lightNavigationBars = controller?.isAppearanceLightNavigationBars
        controller?.isAppearanceLightStatusBars = false
        controller?.isAppearanceLightNavigationBars = false
        onDispose {
            lightStatusBars?.let { controller.isAppearanceLightStatusBars = it }
            lightNavigationBars?.let { controller.isAppearanceLightNavigationBars = it }
        }
    }
}
