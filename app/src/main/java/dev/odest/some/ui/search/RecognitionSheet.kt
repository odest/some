package dev.odest.some.ui.search

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.GraphicEq
import androidx.compose.material.icons.outlined.Mic
import androidx.compose.material.icons.outlined.MicOff
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.MusicOff
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Button
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.recognition.RecognizedSong
import dev.odest.some.ui.components.EmptyState
import dev.odest.some.ui.components.PermissionRequest
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.components.rememberDownloadRequest
import dev.odest.some.youtube.MusicTrack
import kotlinx.coroutines.launch

/** The picture, or the shape standing in for it, at the top of every state. */
private val StageSize = 128.dp
private val StageIconSize = 56.dp

/** The loading indicator is drawn smaller than the stage; its own shapes fill their box. */
private val IdentifyingSize = 96.dp

/** Between the stage and the title, and between the message and what is below it. */
private val StageGap = 24.dp
private val TitleMessageGap = 8.dp

/** The text of a state keeps off the sides; the song's choices are 16 dp from them, as in the menus. */
private val TextSideMargin = 24.dp
private val ChoicesSideMargin = 16.dp

/**
 * Tall enough for the song with a two-line name and all three choices, the tallest state, so the
 * sheet doesn't resize as the states change.
 */
private val StateMinHeight = 432.dp
private val SheetBottomPadding = 24.dp

private const val LISTENING_PULSE_MILLIS = 900
private const val LISTENING_TURN_MILLIS = 12_000
private const val LISTENING_PULSE_LOW = 0.88f

/** What the sheet shows: asking for the microphone, or how identifying the song goes. */
private sealed interface SheetContent {
    data object Permission : SheetContent
    data class Recognition(val state: RecognitionState) : SheetContent
}

/**
 * The panel that listens for the song playing around the phone and says which it is, opened from
 * the button beside the search bar: listening, then the song with what to do with it, or that
 * none was found.
 *
 * It asks for the microphone as it opens, and listens only while it is open and the app is in
 * view; leaving the app stops the listening, and coming back starts it again.
 *
 * @param onPlay Called with the song found, as YouTube Music has it, when "Play" is chosen.
 * @param onSearch Called with the song's name and artist when "Search for it" is chosen.
 */
@SuppressLint("MissingPermission") // Listening starts only once the permission is granted.
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun RecognitionSheet(
    onPlay: (MusicTrack) -> Unit,
    onSearch: (String) -> Unit,
    onDismiss: () -> Unit,
    viewModel: RecognitionViewModel = viewModel(),
) {
    val context = LocalContext.current
    // Opens to its full height at once: on a short screen it would otherwise stop halfway,
    // cutting the song and its choices off.
    val sheetState = rememberBottomSheetState(
        initialValue = SheetValue.Hidden,
        enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
    )
    val scope = rememberCoroutineScope()
    val state by viewModel.state.collectAsStateWithLifecycle()

    // Slides the sheet away before it leaves, instead of cutting it off.
    val close = {
        scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
    }
    val requestDownload = rememberDownloadRequest(onFinished = { close() })

    var granted by remember { mutableStateOf(context.canRecordAudio()) }
    val permission = rememberLauncherForActivityResult(RequestPermission()) { granted = it }
    // Tapping the button is asking to listen, so the permission is asked for right away.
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

    val haptics = LocalHapticFeedback.current
    val found = state is RecognitionState.Found
    LaunchedEffect(found) {
        if (found) haptics.performHapticFeedback(HapticFeedbackType.Confirm)
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = StateMinHeight)
                .padding(bottom = SheetBottomPadding),
            contentAlignment = Alignment.Center,
        ) {
            val content = if (granted) SheetContent.Recognition(state) else SheetContent.Permission
            AnimatedContent(
                targetState = content,
                // A song's match coming in changes the choices, not the whole state.
                contentKey = { if (it is SheetContent.Recognition) it.state::class else it::class },
                label = "recognition",
            ) { shown ->
                when (shown) {
                    SheetContent.Permission -> PermissionRequest(
                        permission = Manifest.permission.RECORD_AUDIO,
                        icon = Icons.Outlined.Mic,
                        title = stringResource(R.string.recognition_permission_title),
                        message = stringResource(R.string.recognition_permission_message),
                        onGranted = { granted = true },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    is SheetContent.Recognition -> RecognitionContent(
                        state = shown.state,
                        onRetry = viewModel::retry,
                        onPlay = { track ->
                            onPlay(track)
                            close()
                        },
                        onDownload = { track -> requestDownload { Downloads.downloadSong(context, track) } },
                        onSearch = { song ->
                            onSearch(RecognitionViewModel.searchText(song))
                            close()
                        },
                    )
                }
            }
        }
    }
}

private fun Context.canRecordAudio() =
    ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

/** One state of identifying the song. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun RecognitionContent(
    state: RecognitionState,
    onRetry: () -> Unit,
    onPlay: (MusicTrack) -> Unit,
    onDownload: (MusicTrack) -> Unit,
    onSearch: (RecognizedSong) -> Unit,
) {
    val retry = @Composable { Button(onClick = onRetry) { Text(stringResource(R.string.retry)) } }
    when (state) {
        // Idle only until listening starts, a moment after the sheet opens.
        RecognitionState.Idle, RecognitionState.Listening -> StateLayout(
            title = stringResource(R.string.recognition_listening),
            message = stringResource(R.string.recognition_listening_message),
            stage = { ListeningStage() },
        )
        RecognitionState.Identifying -> StateLayout(
            title = stringResource(R.string.recognition_identifying),
            message = stringResource(R.string.recognition_identifying_message),
            stage = { ContainedLoadingIndicator(Modifier.size(IdentifyingSize)) },
        )
        is RecognitionState.Found -> StateLayout(
            title = state.song.title,
            message = state.song.artist,
            stage = { SongStage(state.song) },
            choices = {
                SongChoices(
                    match = state.match,
                    onPlay = onPlay,
                    onDownload = onDownload,
                    onSearch = { onSearch(state.song) },
                )
            },
        )
        RecognitionState.NotFound -> EmptyState(
            icon = Icons.Outlined.MusicOff,
            shape = MaterialShapes.SoftBurst,
            title = stringResource(R.string.recognition_not_found),
            message = stringResource(R.string.recognition_not_found_message),
            action = retry,
        )
        RecognitionState.MicrophoneFailed -> EmptyState(
            icon = Icons.Outlined.MicOff,
            shape = MaterialShapes.SoftBurst,
            title = stringResource(R.string.recognition_microphone_error),
            message = stringResource(R.string.recognition_microphone_error_message),
            action = retry,
        )
        RecognitionState.Failed -> EmptyState(
            icon = Icons.Outlined.ErrorOutline,
            shape = MaterialShapes.SoftBurst,
            title = stringResource(R.string.recognition_error),
            message = stringResource(R.string.load_error_message),
            action = retry,
        )
    }
}

/**
 * A [stage] over a title and message, and the [choices] below them if there are any. The spacing
 * is that of [EmptyState], so the states line up as they change.
 */
@Composable
private fun StateLayout(
    title: String,
    message: String,
    stage: @Composable () -> Unit,
    choices: (@Composable () -> Unit)? = null,
) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(StageSize), contentAlignment = Alignment.Center) { stage() }
        Spacer(Modifier.height(StageGap))
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.onSurface,
            textAlign = TextAlign.Center,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier
                .padding(horizontal = TextSideMargin)
                // Read out as it changes, from listening to the song found.
                .semantics { liveRegion = LiveRegionMode.Polite },
        )
        Spacer(Modifier.height(TitleMessageGap))
        Text(
            text = message,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = TextSideMargin),
        )
        if (choices != null) {
            Spacer(Modifier.height(StageGap))
            choices()
        }
    }
}

/** A Material shape that breathes and slowly turns while the microphone listens. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ListeningStage() {
    val transition = rememberInfiniteTransition(label = "listening")
    val pulse by transition.animateFloat(
        initialValue = LISTENING_PULSE_LOW,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(LISTENING_PULSE_MILLIS, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "pulse",
    )
    val turn by transition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(LISTENING_TURN_MILLIS, easing = LinearEasing)),
        label = "turn",
    )
    Box(contentAlignment = Alignment.Center) {
        Box(
            modifier = Modifier
                .size(StageSize)
                .graphicsLayer {
                    scaleX = pulse
                    scaleY = pulse
                    rotationZ = turn
                }
                .clip(MaterialShapes.Cookie9Sided.toShape())
                .background(MaterialTheme.colorScheme.primaryContainer),
        )
        Icon(
            imageVector = Icons.Outlined.GraphicEq,
            contentDescription = null,
            modifier = Modifier.size(StageIconSize),
            tint = MaterialTheme.colorScheme.onPrimaryContainer,
        )
    }
}

/** The song's cover, in a song's shape as in the lists, over a note until the picture loads. */
@Composable
private fun SongStage(song: RecognizedSong) {
    Box(
        modifier = Modifier
            .size(StageSize)
            .clip(coverShape(song.title.hashCode().toLong()))
            .background(MaterialTheme.colorScheme.secondaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = Icons.Outlined.MusicNote,
            contentDescription = null,
            modifier = Modifier.size(StageIconSize),
            tint = MaterialTheme.colorScheme.onSecondaryContainer,
        )
        AsyncImage(
            model = song.coverUrl,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}

/** One of [SongChoices]. */
private class SongChoice(val icon: ImageVector, val label: Int, val enabled: Boolean, val onClick: () -> Unit)

/**
 * What can be done with the song found, as one segmented group like the other menus. Playing and
 * downloading need the song on YouTube Music: they wait while it is looked up, and are left out
 * if it isn't there, where searching for it may still find it.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SongChoices(
    match: MusicMatch,
    onPlay: (MusicTrack) -> Unit,
    onDownload: (MusicTrack) -> Unit,
    onSearch: () -> Unit,
) {
    val track = (match as? MusicMatch.Found)?.track
    val choices = buildList {
        if (match != MusicMatch.Missing) {
            add(SongChoice(Icons.Outlined.PlayArrow, R.string.recognition_play, track != null) { track?.let(onPlay) })
            add(SongChoice(Icons.Outlined.MusicNote, R.string.track_download_music, track != null) { track?.let(onDownload) })
        }
        add(SongChoice(Icons.Outlined.Search, R.string.recognition_search, enabled = true, onClick = onSearch))
    }
    Column(
        verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = ChoicesSideMargin),
    ) {
        choices.forEachIndexed { index, choice ->
            SegmentedListItem(
                onClick = choice.onClick,
                enabled = choice.enabled,
                shapes = ListItemDefaults.segmentedShapes(index, choices.size),
                colors = ListItemDefaults.segmentedColors(),
                leadingContent = { Icon(choice.icon, contentDescription = null) },
            ) {
                Text(stringResource(choice.label))
            }
        }
    }
}
