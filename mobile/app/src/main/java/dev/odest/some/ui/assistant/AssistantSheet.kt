package dev.odest.some.ui.assistant

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Mic
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.download.VideoToDownload
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.rememberPanelSheetState
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.sin

// The sheet's content sits 16 dp from the sides and the bottom, and its first row 8 dp below the
// grab handle.
private val TopGap = 8.dp
private val BottomPadding = 16.dp

/** The shape, alone in the middle, then what it is doing, then what was said. */
private val ShapeSize = 128.dp
private val ShapeToLabelGap = 32.dp
private val LabelToTextGap = 8.dp
private val TextHorizontalPadding = 16.dp
private val TextToButtonGap = 24.dp

/** How long the answer stays up once the assistant has said it. */
private const val TextHoldMillis = 3_000L

/** The icon on the shape, as a share of the shape's size. */
private const val IconShare = 0.375f

/**
 * The words keep room for two lines; past six, the newest stay at the bottom and the oldest fade
 * out at the top.
 */
private val TranscriptMinHeight = 72.dp
private val TranscriptMaxHeight = 216.dp
private val TranscriptFade = 72.dp

/** Past these many words, the type steps down. */
private const val MediumTypeWords = 8
private const val SmallTypeWords = 16

/** Each word fades and rises into place. */
private val WordGap = 8.dp
private val WordRise = 8.dp

/** Connecting or failed: a slow turn and a gentle breath. */
private const val WaitTurnMillis = 16_000
private const val WaitBreathMillis = 2_400
private const val WaitBreathScale = 0.06f

/** Listening: the shape grows with the voice and turns faster as it gets louder. */
private const val ListenGrowth = 0.22f
private const val ListenTurnBase = 25f
private const val ListenTurnPerLevel = 140f

/** Once the connection has ended: still, faded and turning slowly. */
private const val IdleTurn = 14f
private const val IdleShapeAlpha = 0.7f
private const val IdleIconAlpha = 0.55f

/**
 * The assistant, in a sheet: it connects as it opens and talks while it is open and the app is in
 * view; closing it ends the conversation. Asks for the microphone first if it can't use it yet.
 *
 * @param onPlay plays the song the assistant found, from YouTube Music or the phone, or the video
 * it found on YouTube, as the sheet closes.
 * @param onQueue adds the song the assistant asked to queue, and says whether there was a queue to
 * add it to; with nothing playing there is none, and nothing starts over the conversation.
 * @param onControl does what the assistant asked to the music or the open video, and says how it went.
 */
@SuppressLint("MissingPermission") // Talking starts only once the permission is granted.
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AssistantSheet(
    onDismiss: () -> Unit,
    onPlay: (AssistantEnd) -> Unit,
    onQueue: (AssistantQueue) -> Boolean,
    onControl: (AssistantControl) -> ControlResult,
    viewModel: AssistantViewModel = viewModel(),
) {
    val context = LocalContext.current
    val status by viewModel.status.collectAsStateWithLifecycle()
    val turns by viewModel.turns.collectAsStateWithLifecycle()
    val level = viewModel.level.collectAsStateWithLifecycle()
    val assistantSpeaking by viewModel.assistantSpeaking.collectAsStateWithLifecycle()
    val searching by viewModel.searching.collectAsStateWithLifecycle()
    val finished by viewModel.finished.collectAsStateWithLifecycle()
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    // The assistant ended the conversation: what it found starts, and the sheet slides away
    // instead of being cut off.
    LaunchedEffect(finished) {
        val end = finished ?: return@LaunchedEffect
        if (end.playsSomething) onPlay(end)
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }

    // The downloads the assistant starts, once the permissions they use are settled, as from a menu.
    // It doesn't stop the conversation for a video's quality: that is the one picked in Settings.
    val requestDownload = rememberDownloadRequest(onFinished = {})
    LaunchedEffect(viewModel) {
        viewModel.downloads.collect { download ->
            requestDownload {
                when (download) {
                    is AssistantDownload.Song -> Downloads.downloadSong(context, download.track)
                    is AssistantDownload.SongVideo -> Downloads.downloadVideo(context, VideoToDownload(download.videoId, title = null, isSong = true))
                    is AssistantDownload.Video -> Downloads.downloadVideo(context, VideoToDownload(download.videoId, download.title))
                    is AssistantDownload.VideoAudio -> Downloads.downloadSong(context, download.videoId)
                }
            }
        }
    }

    val queue by rememberUpdatedState(onQueue)
    LaunchedEffect(viewModel) {
        viewModel.queues.collect { request -> request.queued.complete(queue(request)) }
    }
    val control by rememberUpdatedState(onControl)
    LaunchedEffect(viewModel) {
        viewModel.controls.collect { request -> request.result.complete(control(request)) }
    }

    var granted by remember { mutableStateOf(context.canRecordAudio()) }
    val permission = rememberLauncherForActivityResult(RequestPermission()) { granted = it }
    // Opening the assistant is asking to talk, so the permission is asked for right away.
    LaunchedEffect(Unit) {
        if (!granted) permission.launch(Manifest.permission.RECORD_AUDIO)
    }
    // Picks up access granted in the app's settings.
    LifecycleResumeEffect(Unit) {
        granted = context.canRecordAudio()
        onPauseOrDispose { }
    }
    LifecycleStartEffect(granted) {
        if (granted) viewModel.start()
        onStopOrDispose { viewModel.pause() }
    }
    DisposableEffect(viewModel) {
        onDispose { viewModel.reset() }
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = EdgePadding, end = EdgePadding, bottom = BottomPadding),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Spacer(Modifier.height(TopGap))
            if (!granted) {
                PermissionRequest(
                    permission = Manifest.permission.RECORD_AUDIO,
                    icon = Icons.Outlined.Mic,
                    title = stringResource(R.string.assistant_permission_title),
                    message = stringResource(R.string.assistant_permission_message),
                    onGranted = { granted = true },
                    modifier = Modifier.fillMaxWidth(),
                )
            } else {
                Conversation(
                    status = status,
                    turns = turns,
                    level = level,
                    assistantSpeaking = assistantSpeaking,
                    searching = searching,
                    onTalk = viewModel::start,
                )
            }
        }
    }
}

private fun Context.canRecordAudio() =
    ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

/**
 * The shape and what it is doing, with the words of the turn now going on under them. A tap on the
 * shape talks again once the connection has ended.
 */
@SuppressLint("MissingPermission") // Only shown once the permission is granted.
@Composable
private fun Conversation(
    status: AssistantStatus,
    turns: List<AssistantTurn>,
    level: State<Float>,
    assistantSpeaking: Boolean,
    searching: Boolean,
    onTalk: () -> Unit,
) {
    val paused = status == AssistantStatus.Paused
    val failed = status as? AssistantStatus.Failed
    val label = when (status) {
        AssistantStatus.Connecting -> stringResource(R.string.assistant_connecting)
        AssistantStatus.Talking -> stringResource(if (searching) R.string.assistant_searching else R.string.assistant_listening)
        AssistantStatus.Paused -> stringResource(R.string.assistant_paused)
        is AssistantStatus.Failed -> stringResource(
            when (status.reason) {
                AssistantStatus.Reason.KEY -> R.string.assistant_error_key
                AssistantStatus.Reason.CONNECTION -> R.string.assistant_error_connection
                AssistantStatus.Reason.MICROPHONE -> R.string.assistant_error_microphone
            },
        )
    }
    // The answer stays up a while after the assistant has said it, then fades.
    var textShown by remember { mutableStateOf(true) }
    val lastText = turns.lastOrNull()?.text
    LaunchedEffect(lastText, assistantSpeaking) {
        textShown = true
        if (!assistantSpeaking) {
            delay(TextHoldMillis)
            textShown = false
        }
    }
    // While talking, the moving shape says it all, and so does the answer once there is one; the label
    // is there for when there is not.
    val labelShown = status != AssistantStatus.Talking || !textShown || lastText == null || searching
    val talkLabel = stringResource(R.string.assistant_talk)
    val shapeModifier = Modifier
        .size(ShapeSize)
        .then(if (paused) Modifier.clickable(role = Role.Button, onClickLabel = talkLabel, onClick = onTalk) else Modifier)
        .then(
            if (!labelShown) {
                Modifier.semantics {
                    contentDescription = label
                    liveRegion = LiveRegionMode.Polite
                }
            } else {
                Modifier
            },
        )
    when {
        failed != null -> WaitingShape(Icons.Outlined.ErrorOutline, shapeModifier)
        status == AssistantStatus.Connecting -> WaitingShape(Icons.Outlined.Mic, shapeModifier)
        else -> ListeningShape(
            level = { level.value },
            assistantSpeaking = assistantSpeaking,
            idle = paused,
            modifier = shapeModifier,
        )
    }
    Spacer(Modifier.height(ShapeToLabelGap))
    AnimatedVisibility(visible = labelShown) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                color = if (failed != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
            Spacer(Modifier.height(LabelToTextGap))
        }
    }
    val textAlpha by animateFloatAsState(if (textShown && !searching) 1f else 0f, label = "TranscriptAlpha")
    TranscriptText(turns.lastOrNull(), turns.size, Modifier.graphicsLayer { alpha = textAlpha })
    if (failed != null) {
        Spacer(Modifier.height(TextToButtonGap))
        RetryButton(onClick = onTalk)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun RetryButton(onClick: () -> Unit) {
    val height = ButtonDefaults.MediumContainerHeight
    Button(
        onClick = onClick,
        shapes = ButtonDefaults.shapes(),
        contentPadding = ButtonDefaults.contentPaddingFor(height),
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = height),
    ) {
        Text(stringResource(R.string.retry), style = ButtonDefaults.textStyleFor(height))
    }
}

/**
 * What the assistant is saying: the words of its latest turn, each rising in as it comes. The
 * user's own words aren't shown: Gemini writes them down only after they finish, with the answer
 * already on its way. Long speech steps the type down, then keeps the newest lines at the bottom
 * and fades the oldest out at the top.
 */
@Composable
private fun TranscriptText(turn: AssistantTurn?, turnId: Int, modifier: Modifier = Modifier) {
    val words = remember(turn?.text) { turn?.text?.split(' ')?.filter { it.isNotBlank() }.orEmpty() }
    val style = when {
        words.size > SmallTypeWords -> MaterialTheme.typography.titleLarge
        words.size > MediumTypeWords -> MaterialTheme.typography.headlineSmall
        else -> MaterialTheme.typography.headlineMedium
    }
    val color = MaterialTheme.colorScheme.onSurface
    var boxHeight by remember { mutableIntStateOf(0) }
    var contentHeight by remember { mutableIntStateOf(0) }
    val overflows = contentHeight > boxHeight
    Box(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = TranscriptMinHeight, max = TranscriptMaxHeight)
            .onSizeChanged { boxHeight = it.height }
            .clipToBounds()
            .fadeTop(overflows, TranscriptFade)
            .padding(horizontal = TextHorizontalPadding),
        contentAlignment = Alignment.BottomCenter,
    ) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(WordGap, Alignment.CenterHorizontally),
            modifier = Modifier
                .fillMaxWidth()
                .wrapContentHeight(Alignment.Bottom, unbounded = true)
                .onSizeChanged { contentHeight = it.height },
        ) {
            words.forEachIndexed { index, word ->
                // A new turn's words are new, while the words a turn already had stay as they are.
                key(turnId, index) {
                    AppearingWord(word, style, color)
                }
            }
        }
    }
}

/** Fades the content out toward the top over [length], when [fade] is set. */
private fun Modifier.fadeTop(fade: Boolean, length: Dp): Modifier = this
    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    .drawWithContent {
        drawContent()
        if (fade) {
            drawRect(
                brush = Brush.verticalGradient(0f to Color.Transparent, (length.toPx() / size.height) to Color.Black),
                blendMode = BlendMode.DstIn,
            )
        }
    }

@Composable
private fun AppearingWord(word: String, style: TextStyle, color: Color) {
    val appear = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        appear.animateTo(1f, spring(dampingRatio = Spring.DampingRatioLowBouncy, stiffness = Spring.StiffnessMediumLow))
    }
    Text(
        text = word,
        style = style,
        color = color,
        modifier = Modifier.graphicsLayer {
            val progress = appear.value
            alpha = progress.coerceIn(0f, 1f)
            translationY = WordRise.toPx() * (1f - progress)
        },
    )
}

/** Connecting or failed: a cookie that turns slowly and breathes, with [icon] on it. */
@Composable
private fun WaitingShape(icon: ImageVector, modifier: Modifier = Modifier) {
    val transition = rememberInfiniteTransition(label = "WaitingShape")
    val turn = transition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(WaitTurnMillis, easing = LinearEasing)),
        label = "WaitingShapeTurn",
    )
    val breath = transition.animateFloat(
        initialValue = 1f - WaitBreathScale,
        targetValue = 1f + WaitBreathScale,
        animationSpec = infiniteRepeatable(tween(WaitBreathMillis), RepeatMode.Reverse),
        label = "WaitingShapeBreath",
    )
    CookieWithIcon(icon = icon, iconSize = ShapeSize * IconShare, modifier = modifier) {
        rotationZ = turn.value
        scaleX = breath.value
        scaleY = breath.value
    }
}

/**
 * Connected: the cookie grows with the voice, the user's as it is heard, or made-up bursts while
 * the assistant answers, and turns faster as it gets louder. Once [idle], it fades and barely
 * turns.
 */
@Composable
private fun ListeningShape(
    level: () -> Float,
    assistantSpeaking: Boolean,
    idle: Boolean,
    modifier: Modifier = Modifier,
) {
    val voice = rememberUpdatedState(level)
    val shown = remember { mutableFloatStateOf(0f) }
    val turn = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(assistantSpeaking, idle) {
        var last = 0L
        while (true) {
            withFrameNanos { now ->
                val millis = now / 1_000_000f
                val seconds = if (last == 0L) 0f else (now - last) / 1_000_000_000f
                last = now
                val target = when {
                    idle -> 0f
                    // Syllable-like bursts while the assistant speaks.
                    assistantSpeaking -> 0.3f + (0.7f * abs(sin(millis / 95f) * sin((millis / 57f) + 1.3f)))
                    else -> maxOf(voice.value(), 0.06f + (0.04f * sin(millis / 320f)))
                }
                val current = shown.floatValue
                shown.floatValue = current + ((target - current) * if (target > current) 0.35f else 0.1f)
                val speed = if (idle) IdleTurn else ListenTurnBase + (ListenTurnPerLevel * shown.floatValue)
                turn.floatValue += seconds * speed
            }
        }
    }
    val shapeAlpha by animateFloatAsState(if (idle) IdleShapeAlpha else 1f, label = "ShapeAlpha")
    val iconAlpha by animateFloatAsState(if (idle) IdleIconAlpha else 1f, label = "IconAlpha")
    CookieWithIcon(
        icon = Icons.Outlined.Mic,
        iconSize = ShapeSize * IconShare,
        iconAlpha = { iconAlpha },
        modifier = modifier,
    ) {
        rotationZ = turn.floatValue
        val scale = 1f + (ListenGrowth * shown.floatValue)
        scaleX = scale
        scaleY = scale
        alpha = shapeAlpha
    }
}

/**
 * A primary cookie with an icon on it. [motion] moves the cookie in its layer, so animating it
 * only redraws; the icon stays upright.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun CookieWithIcon(
    icon: ImageVector,
    iconSize: Dp,
    modifier: Modifier = Modifier,
    iconAlpha: () -> Float = { 1f },
    motion: GraphicsLayerScope.() -> Unit,
) {
    val shape = MaterialShapes.Cookie9Sided.toShape()
    Box(modifier, contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .fillMaxSize()
                .graphicsLayer(motion)
                .clip(shape)
                .background(MaterialTheme.colorScheme.primary),
        )
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onPrimary) {
            Icon(
                icon,
                contentDescription = null,
                modifier = Modifier
                    .size(iconSize)
                    .graphicsLayer { alpha = iconAlpha() },
            )
        }
    }
}
