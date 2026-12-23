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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.statusBars
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.BottomSheetScaffold
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetScaffoldState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalDensity
import dev.odest.some.ui.components.ListMaxWidth
import kotlinx.coroutines.launch
import androidx.window.core.layout.WindowSizeClass
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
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
import androidx.compose.material3.IconButton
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
import dev.odest.some.ui.components.EdgePadding

/** The widest the cover grows, so it stays reasonable on tablets. */
private val MaxCoverSize = 500.dp
private val ArtworkBlur = 16.dp
private val SourceTitlePadding = 8.dp
private val SourceTargetHeight = 48.dp
private val SourceArrowSize = 16.dp
private val SourceArrowGap = 4.dp
private val LikeTitleGap = 4.dp
/** The sides of the player whose cover sits beside the controls, which the queue's arrow lines up with. */
internal val PlayerSideBySideEdge = 16.dp
private val TopBarHorizontalPadding = 12.dp
private val TopBarVerticalPadding = 8.dp
/** Above and below the cover and the controls side by side. */
private val SideBySideVerticalPadding = 16.dp
/** Between the title and artist and the like beside them. */
private val TitleLikeGap = 8.dp
/** Between the cover and the controls side by side. */
internal val PlayerSideBySideGap = 32.dp
/** Around the cover above the controls, and between the details, the seek bar, and the controls. */
private val PlayerSectionGap = 16.dp
/** Below the controls, above the queue's arrow. */
private val ControlsBottomGap = 8.dp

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
 * the seek bar and the transport controls. Swiping the cover skips. The queue rises from an arrow
 * at the bottom, by a tap or a swipe up, and a swipe down or back lowers it again without closing
 * the player. In landscape the cover sits beside the controls, without the top bar, which the
 * short window has no room for; back closes the player.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)
@Composable
fun MusicPlayer(
    player: Player,
    nowPlaying: NowPlayingState,
    source: MusicCollection?,
    onOpenSource: (MusicCollection) -> Unit,
    onCollapse: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var showMenu by rememberSaveable { mutableStateOf(false) }
    val cover = nowPlaying.mediaItem?.cover
    val scope = rememberCoroutineScope()
    val scaffoldState = rememberBottomSheetScaffoldState()
    val queueSheet = scaffoldState.bottomSheetState
    val queueOpen = queueSheet.targetValue == SheetValue.Expanded
    val toggleQueue: () -> Unit = {
        scope.launch { if (queueOpen) queueSheet.partialExpand() else queueSheet.expand() }
    }
    // Back lowers the queue first; the player closes on the next.
    BackHandler(enabled = queueOpen) { scope.launch { queueSheet.partialExpand() } }
    val density = LocalDensity.current
    // The arrow stays clear of the gesture bar; the sheet reaches under it.
    val peekHeight = UpNextHandleHeight + WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding()
    val statusBarHeight = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val sheetBackground = BottomSheetDefaults.ContainerColor

    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
        MusicArtworkBackdrop(cover)

        BoxWithConstraints(Modifier.fillMaxSize()) {
        // Side by side only when the window is too short to stack a cover over the controls,
        // as on a phone held sideways: a compact height, below 480 dp. A square window, such
        // as an unfolded foldable, has room to stack them.
        val sideBySide = maxHeight < WindowSizeClass.HEIGHT_DP_MEDIUM_LOWER_BOUND.dp
        // Up, the sheet stops below the status bar.
        val sheetHeight = maxHeight - statusBarHeight
        // Where the sheet's top is while it is down, and how far it rises from there.
        val downOffset = with(density) { (maxHeight - peekHeight).toPx() }
        val travel = with(density) { (sheetHeight - peekHeight).toPx() }
        BottomSheetScaffold(
            scaffoldState = scaffoldState,
            sheetPeekHeight = peekHeight,
            sheetContainerColor = Color.Transparent,
            sheetContentColor = MaterialTheme.colorScheme.onSurface,
            sheetTonalElevation = 0.dp,
            sheetShadowElevation = 0.dp,
            sheetDragHandle = null,
            // As wide as the other sheets and the rows; its arrow stays centred either way.
            sheetMaxWidth = ListMaxWidth,
            containerColor = Color.Transparent,
            contentColor = MaterialTheme.colorScheme.onSurface,
            sheetContent = {
                UpNextSheet(
                    player = player,
                    nowPlaying = nowPlaying,
                    height = sheetHeight,
                    background = sheetBackground,
                    expansion = {
                        // Unknown until the sheet is first laid out.
                        val offset = runCatching { queueSheet.requireOffset() }.getOrNull()
                        if (offset == null || travel <= 0f) 0f else ((downOffset - offset) / travel).coerceIn(0f, 1f)
                    },
                    isOpening = queueOpen,
                    onToggle = toggleQueue,
                )
            },
        ) {
        // Clear of the arrow the queue rises from. The sheet takes touches across its whole width,
        // so nothing of the player sits beside the arrow either.
        Box(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                .padding(bottom = peekHeight),
        ) {
            Column(Modifier.fillMaxSize()) {
                if (sideBySide) {
                    // A phone held sideways barely has the height for the controls, so there is no
                    // top bar: the cover and the controls take it all, centred beside each other.
                    Row(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = PlayerSideBySideEdge, vertical = SideBySideVerticalPadding),
                        horizontalArrangement = Arrangement.spacedBy(PlayerSideBySideGap),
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
                        ) {
                            Details(player, nowPlaying, sideBySide = true)
                        }
                    }
                } else {
                    TopBar(
                        sourceTitle = source?.title,
                        onOpenSource = { source?.let(onOpenSource) },
                        onCollapse = onCollapse,
                        onOpenMenu = { showMenu = true },
                        modifier = Modifier.padding(horizontal = TopBarHorizontalPadding, vertical = TopBarVerticalPadding),
                    )
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .padding(horizontal = EdgePadding),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        // The cover takes the room the details leave, as large a square as fits,
                        // so on short screens it shrinks instead of pushing the controls off.
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth()
                                .padding(vertical = PlayerSectionGap),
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
                            Details(player, nowPlaying, sideBySide = false)
                        }
                        Spacer(Modifier.height(ControlsBottomGap))
                    }
                }
            }
        }
        }
        }
    }

    if (showMenu) {
        PlayerMenu(item = nowPlaying.mediaItem, onDismiss = { showMenu = false })
    }
}

/** Collapse at the start, the options at the end, and what is playing from between them. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TopBar(
    sourceTitle: String?,
    onOpenSource: () -> Unit,
    onCollapse: () -> Unit,
    onOpenMenu: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier = modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = onCollapse, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Filled.KeyboardArrowDown, contentDescription = stringResource(R.string.music_collapse))
        }
        SourceTitle(sourceTitle, onOpenSource, Modifier.weight(1f))
        IconButton(onClick = onOpenMenu, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.player_options))
        }
    }
}

/** "Playing from" and the album or playlist, which a tap opens; empty without one. */
@Composable
private fun SourceTitle(sourceTitle: String?, onOpenSource: () -> Unit, modifier: Modifier) {
        if (sourceTitle.isNullOrBlank()) {
            Spacer(modifier)
        } else {
            Column(
                modifier = modifier.padding(horizontal = SourceTitlePadding)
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
 *
 * @param sideBySide For the player whose cover sits beside the controls: the title and artist
 *   start at the edge with the like beside them, and the transport buttons are a size smaller, so
 *   they fit half the width.
 */
@androidx.annotation.OptIn(UnstableApi::class, ExperimentalApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Details(player: Player, nowPlaying: NowPlayingState, sideBySide: Boolean) {
    if (sideBySide) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { TitleAndArtist(nowPlaying) }
            Spacer(Modifier.width(TitleLikeGap))
            LikeButton(nowPlaying.mediaItem)
        }
    } else {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            LikeButton(nowPlaying.mediaItem)
            Spacer(Modifier.height(LikeTitleGap))
            TitleAndArtist(nowPlaying)
        }
    }
    Spacer(Modifier.height(PlayerSectionGap))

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
    Spacer(Modifier.height(PlayerSectionGap))

    Controls(player, compact = sideBySide)
}

/** The song's title, and its artist, whose names open them. Both scroll when too long. */
@Composable
private fun TitleAndArtist(nowPlaying: NowPlayingState) {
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

/**
 * Shuffle, previous, play/pause, next and repeat.
 *
 * @param compact Previous and next at the standard size and play/pause at the medium one, for
 *   the half width beside the cover.
 */
@androidx.annotation.OptIn(UnstableApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Controls(player: Player, compact: Boolean) {
    val skipContainer = if (compact) IconButtonDefaults.smallContainerSize() else IconButtonDefaults.mediumContainerSize()
    val skipIcon = if (compact) IconButtonDefaults.smallIconSize else IconButtonDefaults.mediumIconSize
    val playContainer = if (compact) IconButtonDefaults.mediumContainerSize() else IconButtonDefaults.largeContainerSize()
    val playIcon = if (compact) IconButtonDefaults.mediumIconSize else IconButtonDefaults.largeIconSize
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
                modifier = Modifier.size(skipContainer),
            ) {
                Icon(
                    imageVector = Icons.Filled.SkipPrevious,
                    contentDescription = stringResource(R.string.music_previous),
                    modifier = Modifier.size(skipIcon),
                )
            }
            FilledIconButton(
                onClick = playPause::onClick,
                enabled = playPause.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(playContainer),
            ) {
                Icon(
                    imageVector = if (playPause.showPlay) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                    contentDescription = stringResource(if (playPause.showPlay) R.string.player_play else R.string.player_pause),
                    modifier = Modifier.size(playIcon),
                )
            }
            FilledTonalIconButton(
                onClick = next::onClick,
                enabled = next.isEnabled,
                shapes = IconButtonDefaults.shapes(),
                modifier = Modifier.size(skipContainer),
            ) {
                Icon(
                    imageVector = Icons.Filled.SkipNext,
                    contentDescription = stringResource(R.string.music_next),
                    modifier = Modifier.size(skipIcon),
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
