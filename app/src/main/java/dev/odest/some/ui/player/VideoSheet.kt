package dev.odest.some.ui.player

import android.content.pm.ActivityInfo
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.SmartDisplay
import androidx.compose.material3.Button
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import dev.odest.some.ui.components.onImageIconButtonColors
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.material3.LocalContentColor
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
import dev.odest.some.R
import dev.odest.some.player.LoadingIndicatorSize
import dev.odest.some.player.OpenVideo
import dev.odest.some.player.SkipNotice
import dev.odest.some.player.VideoPlayer
import dev.odest.some.player.VideoSource
import dev.odest.some.player.toKeptVideo
import androidx.compose.runtime.remember
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.music.MiniPlayPauseButton
import dev.odest.some.ui.music.MiniPlayerContentHeight
import dev.odest.some.ui.music.MiniPlayerPadding
import dev.odest.some.ui.music.MiniPlayerTextPadding
import dev.odest.some.ui.music.MINI_PLAYER_SUPPORTING_ALPHA
import dev.odest.some.ui.music.fraction
import dev.odest.some.ui.theme.SomeTheme

/**
 * The open video full screen. While [expanded], the system bars hide and the screen turns with
 * the device. Until the video is ready it shows a loading indicator or the error.
 *
 * @param onCollapse Called by the back button; the video keeps playing in the mini player.
 * @param skipNotice The segment just skipped, offered for [onUndoSkip].
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VideoSheet(
    player: Player,
    video: OpenVideo,
    expanded: Boolean,
    onCollapse: () -> Unit,
    onRetry: () -> Unit,
    skipNotice: SkipNotice?,
    onUndoSkip: () -> Unit,
    onSkipNoticeTimeout: (id: Int) -> Unit,
    playbackSpeed: Float,
    onPlaybackSpeedChange: (Float) -> Unit,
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
            isLive = video.isLive,
            storyboard = video.storyboard,
            chapters = video.chapters,
            skipSegments = video.skipSegments,
            skipNotice = skipNotice,
            onUndoSkip = onUndoSkip,
            onSkipNoticeTimeout = onSkipNoticeTimeout,
            playbackSpeed = playbackSpeed,
            onPlaybackSpeedChange = onPlaybackSpeedChange,
            modifier = modifier.fillMaxSize(),
            // A file on the device can only be liked.
            actions = run {
                val kept = remember(video.source, video.title, video.channelName) {
                    video.source.toKeptVideo(video.title, video.channelName)
                }
                when (val source = video.source) {
                    is VideoSource.YouTube -> rememberVideoActions(source.url, video.title ?: source.title, video.isLive, kept)
                    is VideoSource.Local -> listOfNotNull(rememberLikeAction(kept), kept?.let(::playlistAction))
                }
            },
        )
        // The same indicator as while the player buffers, which takes its place once it is ready.
        OpenVideo.Status.LOADING -> PlayerPlaceholder(onCollapse, modifier) {
            ContainedLoadingIndicator(Modifier.size(LoadingIndicatorSize))
        }
        OpenVideo.Status.ERROR -> PlayerPlaceholder(onCollapse, modifier) {
            VideoLoadError(onRetry)
        }
    }
}

/**
 * A video that couldn't be loaded, on a player's black screen, with a retry button. Used by the
 * video and Shorts players, which draw in the dark theme.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun VideoLoadError(onRetry: () -> Unit, modifier: Modifier = Modifier) {
    EmptyState(
        icon = Icons.Outlined.SmartDisplay,
        shape = MaterialShapes.Sunny,
        title = stringResource(R.string.video_load_error),
        message = stringResource(R.string.video_load_error_message),
        modifier = modifier,
        action = {
            Button(onClick = onRetry) {
                Text(stringResource(R.string.retry))
            }
        },
    )
}

/** The buttons over a full-screen player, such as back and options, from its corners. */
internal val PlayerChromeInset = 8.dp

/** The loading indicator in the mini player's frame, smaller than the frame's height. */
private val MiniLoadingSize = 32.dp

/** A black screen with a back button, shown in place of the player until the video is ready. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PlayerPlaceholder(onBack: () -> Unit, modifier: Modifier, content: @Composable () -> Unit) {
    SomeTheme(darkTheme = true) {
        Box(
            modifier = modifier
                .fillMaxSize()
                .background(Color.Black),
            contentAlignment = Alignment.Center,
        ) {
            content()
            IconButton(
                onClick = onBack,
                shapes = IconButtonDefaults.shapes(),
                colors = onImageIconButtonColors(),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                    .padding(PlayerChromeInset),
            ) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
            }
        }
    }
}

/**
 * The compact video player, as the content of the floating toolbar above the navigation bar: the
 * picture, the title, and play/pause, ringed by a wavy progress circle for files. Tapping it opens
 * the full player. Dragging it up is handled by the caller through [modifier], which also sets
 * its width.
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
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val playPause = rememberPlayPauseButtonState(player)

    Row(
        modifier = modifier
            .clickable(onClick = onExpand)
            .padding(MiniPlayerPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .height(MiniPlayerContentHeight)
                .aspectRatio(16f / 9f)
                .clip(MaterialTheme.shapes.medium)
                .background(Color.Black),
            contentAlignment = Alignment.Center,
        ) {
            when {
                video.status == OpenVideo.Status.LOADING -> LoadingIndicator(Modifier.size(MiniLoadingSize))
                video.status == OpenVideo.Status.ERROR -> Icon(
                    imageVector = Icons.Outlined.ErrorOutline,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.error,
                )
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
                .padding(horizontal = MiniPlayerTextPadding),
        ) {
            // A shared link that failed to load has no title; the error then stands alone, centered.
            video.title?.takeIf { it.isNotBlank() }?.let { title ->
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    modifier = Modifier.basicMarquee(),
                )
            }
            when {
                video.status == OpenVideo.Status.ERROR -> Text(
                    text = stringResource(R.string.video_load_error),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                    maxLines = 1,
                    modifier = Modifier.basicMarquee(),
                )
                video.isLive || video.channelName != null -> {
                    val live = stringResource(R.string.player_live)
                    val liveColor = MaterialTheme.colorScheme.error
                    Text(
                        // "LIVE · Channel" with LIVE in red, or just one of the two.
                        text = buildAnnotatedString {
                            if (video.isLive) withStyle(SpanStyle(color = liveColor)) { append(live) }
                            if (video.isLive && video.channelName != null) append(" · ")
                            video.channelName?.let { append(it) }
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        // Quieter than the title, in the toolbar's own content color, as in the music mini player.
                        color = LocalContentColor.current.copy(alpha = MINI_PLAYER_SUPPORTING_ALPHA),
                        maxLines = 1,
                        modifier = Modifier.basicMarquee(),
                    )
                }
            }
        }
        when {
            video.status == OpenVideo.Status.ERROR -> IconButton(onClick = onRetry, shapes = IconButtonDefaults.shapes()) {
                Icon(Icons.Filled.Refresh, contentDescription = stringResource(R.string.retry))
            }
            // Live streams have no end to measure progress against.
            video.isLive || video.status != OpenVideo.Status.READY -> MiniPlayPauseButton(
                showPlay = playPause.showPlay,
                enabled = playPause.isEnabled,
                onClick = playPause::onClick,
                progress = null,
            )
            else -> {
                val progress = rememberProgressStateWithTickInterval(player, tickIntervalMs = 500)
                MiniPlayPauseButton(
                    showPlay = playPause.showPlay,
                    enabled = playPause.isEnabled,
                    onClick = playPause::onClick,
                    progress = { progress.fraction() },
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
            // The rest of the app follows the system setting. If the activity is being recreated,
            // keep the setting so the new instance doesn't turn back before it applies it again.
            if (!activity.isChangingConfigurations) {
                activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
    }
}
