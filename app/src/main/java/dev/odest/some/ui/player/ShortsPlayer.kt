package dev.odest.some.ui.player

import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.widthIn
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
import androidx.compose.foundation.pager.PagerDefaults
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.IconButton
import dev.odest.some.ui.components.onImageIconButtonColors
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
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
import dev.odest.some.R
import dev.odest.some.player.OpenVideo
import dev.odest.some.player.toKeptVideo
import androidx.compose.runtime.remember
import dev.odest.some.player.PlayerSheets
import dev.odest.some.player.TrackSheet
import dev.odest.some.player.rememberTrackSelectionState
import dev.odest.some.player.ShortsSession
import dev.odest.some.player.ShortsViewModel
import dev.odest.some.player.SpeedUpIndicator
import dev.odest.some.player.rememberHoldToSpeedUpState
import dev.odest.some.ui.theme.SomeTheme
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.youtube.YouTubeVideo

/** Gap between the status bar and the 2x indicator shown while a Short is held down. */
private val SpeedUpIndicatorTopPadding = 16.dp

/** The loading indicator in the middle of a Short. */
private val ShortLoadingSize = 72.dp

/** The scrim's height above a Short's details, so the text sits on its dark end. */
private val DetailsScrimTop = 48.dp

/** A Short's width to its height. */
private const val ShortAspectRatio = 9f / 16f

/**
 * How far a Short must be dragged, as a fraction of its height, to go to the next one when the
 * finger is let go slowly. The pager's default is half. Some touch screens leave a gap over 40 ms
 * before the finger lifts, where Compose reads the velocity as zero, so every swipe there counts
 * as slow, and half the screen is a long way.
 */
private const val SHORT_SNAP_THRESHOLD = 0.2f

/**
 * The Shorts of [session] full screen, one per page: swiping up goes to the next, down to the one
 * before. The Short a swipe settles on plays and loops; tapping it pauses or plays it, and
 * holding it down plays it at 2x. While it
 * plays only the video shows; the back button, the options button, details and progress come
 * back when it pauses, loads or fails. The options are the video player's: the speed, which stays
 * for the Shorts after, the quality, audio, and subtitles of the Short on screen, and downloading
 * or sharing it.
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
    val flingBehavior = PagerDefaults.flingBehavior(pagerState, snapPositionalThreshold = SHORT_SNAP_THRESHOLD)
    LaunchedEffect(pagerState, viewModel) {
        snapshotFlow { pagerState.settledPage }.collect(viewModel::select)
    }

    val ready = current?.status == OpenVideo.Status.READY
    val showChrome = !rememberIsPlaying(if (ready) viewModel.player else null)
    var openSheet by rememberSaveable { mutableStateOf<TrackSheet?>(null) }
    val playbackSpeed by viewModel.playbackSpeed.collectAsStateWithLifecycle()
    val trackSelection = rememberTrackSelectionState(viewModel.player)
    // Shorts are never live.
    val short = shorts[pagerState.currentPage]
    val actions = rememberVideoActions(short.url, short.title, isLive = false, kept = remember(short) { short.toKeptVideo() })

    SomeTheme(darkTheme = true) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black),
        ) {
            VerticalPager(
                state = pagerState,
                key = { shorts[it].url },
                flingBehavior = flingBehavior,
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
                    .padding(PlayerChromeInset),
            ) {
                IconButton(onClick = onClose, shapes = IconButtonDefaults.shapes(), colors = onImageIconButtonColors()) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
                }
            }
            AnimatedVisibility(
                visible = showChrome,
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                    .padding(PlayerChromeInset),
            ) {
                IconButton(onClick = { openSheet = TrackSheet.OPTIONS }, shapes = IconButtonDefaults.shapes(), colors = onImageIconButtonColors()) {
                    Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.player_options))
                }
            }

            PlayerSheets(
                openSheet = openSheet,
                onOpenSheetChange = { openSheet = it },
                trackSelection = trackSelection,
                showSpeed = true,
                playbackSpeed = playbackSpeed,
                onPlaybackSpeedChange = viewModel::setPlaybackSpeed,
                actions = actions,
            )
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
    val holdToSpeedUp = player?.let { rememberHoldToSpeedUpState(it) }
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .then(if (isPlaying) Modifier.keepScreenOn() else Modifier)
            .pointerInput(playPause, holdToSpeedUp) {
                if (playPause == null || holdToSpeedUp == null) return@pointerInput
                detectTapGestures(
                    onPress = {
                        try {
                            tryAwaitRelease()
                        } finally {
                            holdToSpeedUp.stop()
                        }
                    },
                    onTap = { if (playPause.isEnabled) playPause.onClick() },
                    onLongPress = { holdToSpeedUp.start() },
                )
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
        // The Short's own frame: the whole screen on a phone, and on a wider window a 9:16 column
        // in the middle, so the thumbnail, details and progress stay with the video.
        Box(
            Modifier
                .align(Alignment.Center)
                .fillMaxHeight()
                .widthIn(max = maxHeight * ShortAspectRatio)
                .fillMaxWidth(),
        ) {
            if (presentation == null || presentation.coverSurface) {
                // YouTube's thumbnail is the vertical frame between black bars; a 9:16 crop cuts them away.
                AsyncImage(
                    model = short.thumbnailUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .fillMaxWidth()
                        .aspectRatio(ShortAspectRatio),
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

        val isBuffering = player != null && rememberIsBuffering(player)
        when {
            status == OpenVideo.Status.LOADING || isBuffering -> ContainedLoadingIndicator(
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(ShortLoadingSize),
            )
            status == OpenVideo.Status.ERROR -> VideoLoadError(
                onRetry = onRetry,
                modifier = Modifier.align(Alignment.Center),
            )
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

        if (holdToSpeedUp?.isActive == true) {
            SpeedUpIndicator(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                    .padding(top = SpeedUpIndicatorTopPadding),
            )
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
            .padding(start = EdgePadding, end = EdgePadding, top = DetailsScrimTop, bottom = EdgePadding),
        verticalArrangement = Arrangement.spacedBy(SupportingGap),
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
