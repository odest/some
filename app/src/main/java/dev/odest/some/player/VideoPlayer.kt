package dev.odest.some.player

import androidx.activity.compose.BackHandler
import androidx.annotation.OptIn
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitVerticalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.verticalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Forward10
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Replay10
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.TextButton
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconButtonDefaults.IconButtonWidthOption
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.keepScreenOn
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.listen
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.compose.PlayerSurface
import androidx.media3.ui.compose.material3.text.ErrorText
import androidx.media3.ui.compose.modifiers.resizeWithContentScale
import androidx.media3.ui.compose.state.rememberPlayPauseButtonState
import androidx.media3.ui.compose.state.rememberPresentationState
import androidx.media3.ui.compose.state.rememberProgressStateWithTickInterval
import androidx.media3.ui.compose.state.rememberSeekBackButtonState
import androidx.media3.ui.compose.state.rememberSeekForwardButtonState
import dev.odest.some.R
import dev.odest.some.ui.components.AdaptiveSheet
import dev.odest.some.ui.components.onImageIconButtonColors
import dev.odest.some.ui.theme.SomeTheme
import dev.odest.some.youtube.Chapter
import dev.odest.some.youtube.SkipSegment
import dev.odest.some.youtube.Storyboard
import kotlinx.coroutines.delay
import java.util.Locale
import kotlin.math.roundToInt
import kotlin.time.Duration.Companion.seconds

/** How long the controls stay on screen without interaction while the video plays. */
private val ControlsAutoHideDelay = 3.seconds

/**
 * Size of the loading indicator shown while the player loads or buffers, and while the video
 * itself loads, so the two look the same.
 */
internal val LoadingIndicatorSize = 72.dp

/** Gap between the status bar and the 2x indicator shown while the video is held down. */
private val IndicatorTopPadding = 16.dp

/** Gap between the notice of a skipped segment and the screen's edges. */
private val SkipNoticeEdgePadding = 16.dp

/** Gap between that notice and the middle of the seek bar's track, while the controls show. */
private val SkipNoticeAboveTrackGap = 16.dp

/** The least room between that notice and the chapter name beside it, or it goes above the name. */
private val SkipNoticeBesideChapterGap = 8.dp

/** Gap between the bottom edge and the control that unlocks a locked player. */
private val UnlockBottomPadding = 24.dp

/** Gap between the screen's side and the indicator of a double tap seek. */
private val SeekIndicatorSidePadding = 48.dp

/** How far a swipe on a side of the video goes to take its brightness or volume from none to full. */
private val SwipeAdjustRange = 300.dp

/** How far two fingers spread apart, or pinch together, to fill the screen with the video or fit it back. */
private const val PINCH_SWITCH_ZOOM = 1.1f

/** How long the notice of a pinch's switch between filling and fitting stays on screen. */
private val ZoomNoticeDuration = 2.seconds

/** Which sheet is open: the options, a track selection, an action's own panel, or the chapter list. */
internal enum class TrackSheet { OPTIONS, SPEED, QUALITY, AUDIO, TEXT, ACTION, CHAPTERS }

/**
 * Video surface with subtitles and Material 3 Expressive playback controls, usable anywhere
 * a video is shown.
 *
 * A loading indicator replaces the play button while the player loads or buffers, and stays
 * on screen when the controls are hidden. Tapping the video toggles the controls. Double tapping
 * its left or right half seeks back or forward, and holding it down plays it at 2x, except for
 * live streams. Swiping its left third up or down changes the screen's brightness, and its right
 * third the volume; a swipe in the middle is left to whatever holds the player, such as the sheet
 * it collapses into. Spreading two fingers apart fills the screen with the video, cropping its
 * edges, and pinching them together fits it back. While the video plays, the controls hide on their
 * own after a few seconds without interaction, but never while the user is seeking or picking
 * a track. The options can lock the player: then the controls and every gesture are off, the
 * screen keeps its orientation, and a tap or back shows, at the bottom, a lock to slide to
 * unlock it. The screen stays on while the video plays. Everything uses the dark color scheme,
 * because it sits on top of video.
 *
 * @param title Shown in the top bar, typically the video's name.
 * @param onBack Called by the back button in the top bar.
 * @param isLive Whether a live stream is playing. Live streams have no speed button.
 * @param storyboard Frames to preview the seek bar with while it is dragged, if the video has any.
 * @param chapters The video's chapters. They divide the seek bar, and the one playing is named
 *   above it, opening the chapter list.
 * @param skipSegments The parts the player skips, marked on the seek bar.
 * @param skipNotice The segment just skipped, shown with a button that calls [onUndoSkip], until
 *   [onSkipNoticeTimeout] asks to hide it.
 * @param playbackSpeed The speed picked in the speed sheet, marked as selected there.
 * @param onPlaybackSpeedChange Called with the speed picked in the speed sheet.
 * @param actions What the options offer to do with the video besides its settings, such as
 *   downloading it. The top bar has one button for the options, which lists the settings the
 *   video has, each opening its own sheet, and then these.
 */
@OptIn(UnstableApi::class)
@kotlin.OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VideoPlayer(
    player: Player,
    title: String?,
    onBack: () -> Unit,
    isLive: Boolean,
    storyboard: Storyboard?,
    chapters: List<Chapter>,
    skipSegments: List<SkipSegment>,
    skipNotice: SkipNotice?,
    onUndoSkip: () -> Unit,
    onSkipNoticeTimeout: (id: Int) -> Unit,
    playbackSpeed: Float,
    onPlaybackSpeedChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    actions: List<PlayerAction> = emptyList(),
) {
    val presentationState = rememberPresentationState(player)
    val playPauseState = rememberPlayPauseButtonState(player)
    val trackSelectionState = rememberTrackSelectionState(player)
    val isBuffering by produceState(player.playbackState == Player.STATE_BUFFERING, player) {
        player.listen { events ->
            if (events.contains(Player.EVENT_PLAYBACK_STATE_CHANGED)) {
                value = playbackState == Player.STATE_BUFFERING
            }
        }
    }

    val holdToSpeedUp = rememberHoldToSpeedUpState(player)
    val doubleTapSeek = rememberDoubleTapSeekState(player)
    val swipeAdjust = rememberSwipeAdjustState()
    // Whether the video fills the screen, cropped, instead of fitting in it.
    var fill by rememberSaveable { mutableStateOf(value = false) }
    var showZoomNotice by remember { mutableStateOf(value = false) }
    // Bumped on every switch, so a second one in a row shows its notice for the whole time too.
    var zoomSwitches by remember { mutableIntStateOf(0) }
    LaunchedEffect(zoomSwitches) {
        if (showZoomNotice) {
            delay(ZoomNoticeDuration)
            showZoomNotice = false
        }
    }

    var controlsVisible by rememberSaveable { mutableStateOf(value = true) }
    var openSheet by rememberSaveable { mutableStateOf<TrackSheet?>(null) }
    var isSeeking by remember { mutableStateOf(value = false) }
    // Where the player's bottom edge and the seek bar's track are in the window, for the skip
    // notice to sit just above the track.
    var playerBottomPx by remember { mutableFloatStateOf(0f) }
    var seekBarCenterPx by remember { mutableFloatStateOf(0f) }
    // Where the chapter name and the skip notice are in the window, to keep them apart.
    var chapterNameBounds by remember { mutableStateOf(Rect.Zero) }
    var skipNoticeBounds by remember { mutableStateOf(Rect.Zero) }
    // Bumped on every control interaction to restart the auto-hide countdown.
    var interactions by remember { mutableIntStateOf(0) }

    val isPlaying = !playPauseState.showPlay
    LaunchedEffect(controlsVisible, isPlaying, isSeeking, openSheet, interactions) {
        if (controlsVisible && isPlaying && !isSeeking && openSheet == null) {
            delay(ControlsAutoHideDelay)
            controlsVisible = false
        }
    }

    // While locked, touches only show and hide the control that unlocks the player, and the
    // screen keeps its orientation.
    var locked by rememberSaveable { mutableStateOf(value = false) }
    var unlockVisible by remember { mutableStateOf(value = false) }
    var touchingUnlock by remember { mutableStateOf(value = false) }
    // Hidden on its own after a while, paused or not, unless the lock is being slid.
    LaunchedEffect(locked, unlockVisible, touchingUnlock) {
        if (locked && unlockVisible && !touchingUnlock) {
            delay(ControlsAutoHideDelay)
            unlockVisible = false
        }
    }
    if (locked) {
        LockOrientation()
        // Back shows how to unlock instead of leaving the player.
        BackHandler { unlockVisible = true }
    }
    val lockAction = remember {
        PlayerAction(icon = Icons.Outlined.Lock, label = R.string.player_lock) {
            locked = true
            controlsVisible = false
            // Shown at first, so it is clear how to unlock.
            unlockVisible = true
        }
    }
    val optionsActions = actions + lockAction

    SomeTheme(darkTheme = true) {
        Box(
            modifier = modifier
                .background(Color.Black)
                .clipToBounds()
                .onGloballyPositioned { playerBottomPx = it.positionInWindow().y + it.size.height }
                .then(if (isPlaying) Modifier.keepScreenOn() else Modifier)
                // Outermost, so it takes a locked player's drags after the control that unlocks
                // it, and before the sheet holding the player can move.
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        if (!locked) return@awaitEachGesture
                        // Past the touch slop only, so a tap's small movements still make a tap.
                        var dragging = false
                        do {
                            val event = awaitPointerEvent()
                            if (!dragging) {
                                dragging = event.changes.any {
                                    (it.position - down.position).getDistance() > viewConfiguration.touchSlop
                                }
                            }
                            if (dragging) event.changes.forEach { if (it.positionChanged()) it.consume() }
                        } while (event.changes.any { it.pressed })
                    }
                }
                .pointerInput(player, isLive) {
                    // Set by a press that already seeked, so the tap it ends in does nothing more.
                    var pressSeeked = false
                    detectTapGestures(
                        onPress = { offset ->
                            if (!locked && doubleTapSeek.isActive) {
                                doubleTapSeek.seek(forward = offset.x > size.width / 2)
                                pressSeeked = true
                            }
                            try {
                                tryAwaitRelease()
                            } finally {
                                holdToSpeedUp.stop()
                            }
                        },
                        onTap = {
                            when {
                                locked -> unlockVisible = !unlockVisible
                                !pressSeeked -> controlsVisible = !controlsVisible
                            }
                            pressSeeked = false
                        },
                        onDoubleTap = { offset ->
                            when {
                                locked -> unlockVisible = !unlockVisible
                                !pressSeeked -> doubleTapSeek.seek(forward = offset.x > size.width / 2)
                            }
                            pressSeeked = false
                        },
                        onLongPress = {
                            if (!locked && !isLive && holdToSpeedUp.start()) controlsVisible = false
                        },
                    )
                }
                .pointerInput(swipeAdjust) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val setting = when {
                            locked -> return@awaitEachGesture
                            down.position.x < size.width / 3f -> SwipeSetting.BRIGHTNESS
                            down.position.x > size.width * 2f / 3f -> SwipeSetting.VOLUME
                            else -> return@awaitEachGesture
                        }
                        // Consumed once it starts, so the sheet holding the player doesn't move too.
                        // Two fingers are a pinch, not a swipe.
                        val drag = awaitVerticalTouchSlopOrCancellation(down.id) { change, _ ->
                            val oneFinger = currentEvent.changes.count { it.pressed } == 1
                            if (oneFinger && !holdToSpeedUp.isActive && swipeAdjust.start(setting)) {
                                change.consume()
                                controlsVisible = false
                            }
                        }
                        if (drag == null || swipeAdjust.setting == null) return@awaitEachGesture
                        val rangePx = SwipeAdjustRange.toPx()
                        try {
                            // Kept within the player, so a finger that goes past its edge and
                            // comes back doesn't count the way back as a swipe the other way.
                            val height = size.height.toFloat()
                            verticalDrag(drag.id) { change ->
                                val y = change.position.y.coerceIn(0f, height)
                                val previousY = change.previousPosition.y.coerceIn(0f, height)
                                swipeAdjust.adjust((previousY - y) / rangePx)
                                change.consume()
                            }
                        } finally {
                            swipeAdjust.stop()
                        }
                    }
                }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        var zoom = 1f
                        var switched = false
                        do {
                            val event = awaitPointerEvent()
                            if (!locked && event.changes.count { it.pressed } >= 2) {
                                zoom *= event.calculateZoom()
                                // Once per pinch, however far the fingers go on.
                                if (!switched && (zoom > PINCH_SWITCH_ZOOM || zoom < 1f / PINCH_SWITCH_ZOOM)) {
                                    fill = zoom > 1f
                                    switched = true
                                    showZoomNotice = true
                                    zoomSwitches++
                                }
                                // So neither a tap, a swipe, nor the sheet holding the player take it.
                                event.changes.forEach { if (it.positionChanged()) it.consume() }
                            }
                        } while (event.changes.any { it.pressed })
                    }
                },
        ) {
            val videoArea = Modifier.resizeWithContentScale(
                if (fill) ContentScale.Crop else ContentScale.Fit,
                presentationState.videoSizeDp,
            )

            // PlayerSurface must stay in composition so the player can attach to it.
            PlayerSurface(player = player, modifier = videoArea)
            if (presentationState.coverSurface) {
                Box(Modifier.fillMaxSize().background(Color.Black))
            }
            // While the video is cropped, the subtitles stay on the screen instead of on the video.
            Subtitles(player = player, modifier = if (fill) Modifier.fillMaxSize() else videoArea.fillMaxSize())

            AnimatedVisibility(
                visible = controlsVisible && !locked,
                modifier = Modifier.fillMaxSize(),
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Controls(
                    player = player,
                    title = title,
                    onBack = onBack,
                    isBuffering = isBuffering,
                    storyboard = storyboard,
                    chapters = chapters,
                    skipSegments = skipSegments,
                    showOptionsButton = hasPlayerOptions(trackSelectionState, showSpeed = !isLive, optionsActions),
                    onOpenSheet = { openSheet = it },
                    onSeekingChange = { isSeeking = it },
                    onInteraction = { interactions++ },
                    onSeekBarCenterChange = { seekBarCenterPx = it },
                    onChapterNameBoundsChange = { chapterNameBounds = it },
                )
            }

            AnimatedVisibility(
                visible = locked && unlockVisible,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
                    .padding(bottom = UnlockBottomPadding),
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                SwipeToUnlock(
                    onUnlock = {
                        locked = false
                        unlockVisible = false
                        touchingUnlock = false
                        controlsVisible = true
                    },
                    onTouchingChange = { touchingUnlock = it },
                )
            }

            // Near the bottom edge, or just above the seek bar's track while the controls show. If
            // the chapter name beside it would run into it, as on an upright screen, it goes above
            // the chapter name instead.
            val density = LocalDensity.current
            val bottomInset = with(density) { WindowInsets.safeDrawing.getBottom(this).toDp() }
            val trackFromBottomPx = playerBottomPx - seekBarCenterPx
            val besideGapPx = with(density) { SkipNoticeBesideChapterGap.toPx() }
            val meetsChapterName = chapters.isNotEmpty() &&
                chapterNameBounds != Rect.Zero && skipNoticeBounds != Rect.Zero &&
                chapterNameBounds.left < skipNoticeBounds.right + besideGapPx &&
                skipNoticeBounds.left < chapterNameBounds.right + besideGapPx
            val noticeBottom by animateDpAsState(
                targetValue = when {
                    !controlsVisible || seekBarCenterPx <= 0f || trackFromBottomPx <= 0f ->
                        bottomInset + SkipNoticeEdgePadding
                    meetsChapterName -> with(density) { (playerBottomPx - chapterNameBounds.top).toDp() }
                    else -> with(density) { trackFromBottomPx.toDp() } + SkipNoticeAboveTrackGap
                },
                animationSpec = MaterialTheme.motionScheme.defaultSpatialSpec(),
            )
            SkipNoticePill(
                notice = skipNotice,
                onUndo = onUndoSkip,
                onTimeout = onSkipNoticeTimeout,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))
                    .padding(end = SkipNoticeEdgePadding, bottom = noticeBottom)
                    .onGloballyPositioned { skipNoticeBounds = it.boundsInWindow() },
            )

            if (holdToSpeedUp.isActive) {
                SpeedUpIndicator(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                        .padding(top = IndicatorTopPadding),
                )
            }
            if (showZoomNotice) {
                ZoomIndicator(
                    fill = fill,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                        .padding(top = IndicatorTopPadding),
                )
            }
            swipeAdjust.setting?.let { setting ->
                SwipeAdjustIndicator(
                    setting = setting,
                    level = swipeAdjust.level,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                        .padding(top = IndicatorTopPadding),
                )
            }
            doubleTapSeek.forward?.let { forward ->
                SeekIndicator(
                    forward = forward,
                    seconds = doubleTapSeek.seconds,
                    modifier = Modifier
                        .align(if (forward) Alignment.CenterEnd else Alignment.CenterStart)
                        .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
                        .padding(horizontal = SeekIndicatorSidePadding),
                )
            }

            if (isBuffering) {
                ContainedLoadingIndicator(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(LoadingIndicatorSize),
                )
            }

            ErrorText(
                player = player,
                color = Color.White,
                modifier = Modifier
                    .align(Alignment.Center)
                    .offset(y = (-120).dp)
                    .padding(horizontal = 32.dp),
            )

            PlayerSheets(
                openSheet = openSheet,
                onOpenSheetChange = { openSheet = it },
                trackSelection = trackSelectionState,
                showSpeed = !isLive,
                playbackSpeed = playbackSpeed,
                onPlaybackSpeedChange = onPlaybackSpeedChange,
                actions = optionsActions,
            )
            AdaptiveSheet(
                visible = openSheet == TrackSheet.CHAPTERS,
                title = stringResource(R.string.player_chapters),
                onDismiss = { openSheet = null },
            ) { close ->
                ChapterList(player = player, chapters = chapters, onDone = close)
            }
        }
    }
}

/** The control layer: a dimming scrim with a top bar, center transport buttons and a seek bar. */
@OptIn(UnstableApi::class)
@Composable
private fun Controls(
    player: Player,
    title: String?,
    onBack: () -> Unit,
    isBuffering: Boolean,
    storyboard: Storyboard?,
    chapters: List<Chapter>,
    skipSegments: List<SkipSegment>,
    showOptionsButton: Boolean,
    onOpenSheet: (TrackSheet) -> Unit,
    onSeekingChange: (Boolean) -> Unit,
    onInteraction: () -> Unit,
    onSeekBarCenterChange: (Float) -> Unit,
    onChapterNameBoundsChange: (Rect) -> Unit,
) {
    val playPauseState = rememberPlayPauseButtonState(player)
    val seekBackState = rememberSeekBackButtonState(player)
    val seekForwardState = rememberSeekForwardButtonState(player)
    val progressState = rememberProgressStateWithTickInterval(player, tickIntervalMs = 1_000)

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.5f)),
    ) {
        Row(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                .padding(8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            IconButton(onClick = onBack, shapes = IconButtonDefaults.shapes(), colors = onImageIconButtonColors()) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.player_back))
            }
            Text(
                text = title.orEmpty(),
                style = MaterialTheme.typography.titleMedium,
                color = Color.White,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 8.dp),
            )
            if (showOptionsButton) {
                IconButton(
                    onClick = {
                        onOpenSheet(TrackSheet.OPTIONS)
                        onInteraction()
                    },
                    shapes = IconButtonDefaults.shapes(),
                    colors = onImageIconButtonColors(),
                ) {
                    Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.player_options))
                }
            }
        }

        Row(
            modifier = Modifier.align(Alignment.Center),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            FilledTonalIconButton(
                onClick = {
                    seekBackState.onClick()
                    onInteraction()
                },
                enabled = seekBackState.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(IconButtonDefaults.mediumContainerSize()),
            ) {
                Icon(
                    imageVector = Icons.Filled.Replay10,
                    contentDescription = stringResource(R.string.player_seek_back),
                    modifier = Modifier.size(IconButtonDefaults.mediumIconSize),
                )
            }
            val playPauseSize = Modifier.size(IconButtonDefaults.largeContainerSize(IconButtonWidthOption.Wide))
            if (isBuffering) {
                // The loading indicator drawn by VideoPlayer takes this spot.
                Spacer(playPauseSize)
            } else {
                FilledIconButton(
                    onClick = {
                        playPauseState.onClick()
                        onInteraction()
                    },
                    enabled = playPauseState.isEnabled,
                    shapes = IconButtonDefaults.shapes(),
                    modifier = playPauseSize,
                ) {
                    Icon(
                        imageVector = if (playPauseState.showPlay) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                        contentDescription = stringResource(
                            if (playPauseState.showPlay) R.string.player_play else R.string.player_pause,
                        ),
                        modifier = Modifier.size(IconButtonDefaults.largeIconSize),
                    )
                }
            }
            FilledTonalIconButton(
                onClick = {
                    seekForwardState.onClick()
                    onInteraction()
                },
                enabled = seekForwardState.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(IconButtonDefaults.mediumContainerSize()),
            ) {
                Icon(
                    imageVector = Icons.Filled.Forward10,
                    contentDescription = stringResource(R.string.player_seek_forward),
                    modifier = Modifier.size(IconButtonDefaults.mediumIconSize),
                )
            }
        }

        ProgressRow(
            player = player,
            positionMs = progressState.currentPositionMs,
            durationMs = progressState.durationMs,
            storyboard = storyboard,
            chapters = chapters,
            skipSegments = skipSegments,
            onSeekBarCenterChange = onSeekBarCenterChange,
            onChapterNameBoundsChange = onChapterNameBoundsChange,
            onOpenChapters = {
                onOpenSheet(TrackSheet.CHAPTERS)
                onInteraction()
            },
            onSeekingChange = onSeekingChange,
            onInteraction = onInteraction,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal))
                .padding(horizontal = 16.dp, vertical = 8.dp),
        )
    }
}

/** How far behind the live edge playback can be and still count as live. */
private const val LIVE_EDGE_TOLERANCE_MS = 10_000L

/** Gap between the seek bar's row and the storyboard frame above it. */
private val StoryboardPreviewGap = 8.dp

/**
 * The elapsed time, the seek bar, and on the right either the total time or, for live streams,
 * a live button. The button is highlighted at the live edge and jumps back to it when behind.
 * Above them, a video with [chapters] names the one playing, or while dragging the one the thumb
 * is in; tapping it calls [onOpenChapters].
 *
 * While the seek bar is dragged, the elapsed time shows where it points. With a [storyboard],
 * its frame shows above the thumb and the video seeks once the thumb is let go; YouTube streams
 * the video in parts, and seeking on every move waits for a part each time. Without one, as for
 * live streams and local files, the video follows the thumb in ExoPlayer's scrubbing mode, which
 * keeps frequent seeks fast and holds playback until the thumb is let go.
 */
@OptIn(UnstableApi::class)
@Composable
private fun ProgressRow(
    player: Player,
    positionMs: Long,
    durationMs: Long,
    storyboard: Storyboard?,
    chapters: List<Chapter>,
    skipSegments: List<SkipSegment>,
    onSeekBarCenterChange: (Float) -> Unit,
    onChapterNameBoundsChange: (Rect) -> Unit,
    onOpenChapters: () -> Unit,
    onSeekingChange: (Boolean) -> Unit,
    onInteraction: () -> Unit,
    modifier: Modifier = Modifier,
) {
    // Tabular digits keep the slider from shifting as the times tick.
    val timeStyle = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum")
    // Where the dragged thumb points, or null while the seek bar isn't dragged.
    var scrubPositionMs by remember { mutableStateOf<Long?>(null) }
    var scrubFraction by remember { mutableFloatStateOf(0f) }
    // Where the seek bar sits in this row, for placing the storyboard frame over the thumb.
    var sliderLeftPx by remember { mutableFloatStateOf(0f) }
    var sliderWidthPx by remember { mutableIntStateOf(0) }
    DisposableEffect(player) {
        onDispose { player.setScrubbing(false) }
    }
    Box(modifier) {
        Column {
            if (chapters.isNotEmpty()) {
                ChapterButton(
                    title = chapters[chapters.indexAt(scrubPositionMs ?: positionMs)].title,
                    onClick = onOpenChapters,
                    modifier = Modifier.onGloballyPositioned { onChapterNameBoundsChange(it.boundsInWindow()) },
                )
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                // The track runs through the row's middle.
                modifier = Modifier.onGloballyPositioned {
                    onSeekBarCenterChange(it.positionInWindow().y + it.size.height / 2f)
                },
            ) {
                Text(text = formatTime(scrubPositionMs ?: positionMs), style = timeStyle, color = Color.White)
                ChapterProgressSlider(
                    player = player,
                    chapters = chapters,
                    skipSegments = skipSegments,
                    durationMs = durationMs,
                    onValueChange = { fraction ->
                        onSeekingChange(true)
                        if (durationMs > 0) {
                            val target = (fraction * durationMs).toLong()
                            scrubPositionMs = target
                            scrubFraction = fraction
                            if (storyboard == null) {
                                player.setScrubbing(true)
                                player.seekTo(target)
                            }
                        }
                    },
                    onValueChangeFinished = {
                        if (storyboard == null) {
                            // The slider seeks before calling this, still in scrubbing mode, which
                            // may land on a nearby key frame. Seek again outside it to land exactly
                            // where the thumb is.
                            player.setScrubbing(false)
                            scrubPositionMs?.let(player::seekTo)
                        }
                        scrubPositionMs = null
                        onSeekingChange(false)
                        onInteraction()
                    },
                    modifier = Modifier
                        .weight(1f)
                        .padding(horizontal = 12.dp)
                        .onPlaced {
                            sliderLeftPx = it.positionInParent().x
                            sliderWidthPx = it.size.width
                        },
                )
                // Read on every progress tick, which recomposes this row.
                if (player.isCurrentMediaItemLive) {
                    LiveButton(
                        atLiveEdge = player.isAtLiveEdge(),
                        onClick = {
                            player.seekToDefaultPosition()
                            onInteraction()
                        },
                    )
                } else {
                    Text(text = formatTime(durationMs), style = timeStyle, color = Color.White)
                }
            }
        }

        val previewPositionMs = scrubPositionMs
        if (storyboard != null && previewPositionMs != null) {
            StoryboardPreview(
                storyboard = storyboard,
                positionMs = previewPositionMs,
                // Takes no space, so the row stays put; drawn above it, centered on the thumb
                // and kept within the row's edges.
                modifier = Modifier.layout { measurable, constraints ->
                    val preview = measurable.measure(Constraints())
                    layout(0, 0) {
                        val thumbX = sliderLeftPx + scrubFraction * sliderWidthPx
                        val x = (thumbX - preview.width / 2f).roundToInt()
                            .coerceIn(0, (constraints.maxWidth - preview.width).coerceAtLeast(0))
                        preview.place(x, -preview.height - StoryboardPreviewGap.roundToPx())
                    }
                },
            )
        }
    }
}

@Composable
private fun LiveButton(atLiveEdge: Boolean, onClick: () -> Unit) {
    val contentColor = if (atLiveEdge) Color.White else Color.White.copy(alpha = 0.6f)
    TextButton(
        onClick = onClick,
        colors = ButtonDefaults.textButtonColors(contentColor = contentColor),
    ) {
        Box(
            Modifier
                .size(8.dp)
                .background(
                    color = if (atLiveEdge) MaterialTheme.colorScheme.error else contentColor,
                    shape = CircleShape,
                ),
        )
        Spacer(Modifier.width(6.dp))
        Text(text = stringResource(R.string.player_live), style = MaterialTheme.typography.labelLarge)
    }
}

/** Turns ExoPlayer's scrubbing mode on or off; other players seek as usual. */
@OptIn(UnstableApi::class)
private fun Player.setScrubbing(enabled: Boolean) {
    val exoPlayer = this as? ExoPlayer ?: return
    if (exoPlayer.isScrubbingModeEnabled != enabled) exoPlayer.isScrubbingModeEnabled = enabled
}

/** Whether playback is at the live edge, where seeking to the default position would land. */
private fun Player.isAtLiveEdge(): Boolean {
    val timeline = currentTimeline
    if (timeline.isEmpty) return true
    val window = timeline.getWindow(currentMediaItemIndex, Timeline.Window())
    return currentPosition >= window.defaultPositionMs - LIVE_EDGE_TOLERANCE_MS
}

/** Formats a media time as `m:ss`, or `h:mm:ss` from one hour on. */
internal fun formatTime(timeMs: Long): String {
    if (timeMs == C.TIME_UNSET || timeMs < 0) return "--:--"
    val totalSeconds = timeMs / 1_000
    val hours = totalSeconds / 3_600
    val minutes = totalSeconds % 3_600 / 60
    val seconds = totalSeconds % 60
    return if (hours > 0) {
        String.format(Locale.ROOT, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.ROOT, "%d:%02d", minutes, seconds)
    }
}
