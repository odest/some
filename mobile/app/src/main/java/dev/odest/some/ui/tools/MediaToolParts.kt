package dev.odest.some.ui.tools

import android.text.InputType
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.selectAll
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.ContentCut
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.PlatformTextInputMethodRequest
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.media3.common.Format
import androidx.media3.ui.compose.PlayerSurface
import androidx.media3.ui.compose.SURFACE_TYPE_TEXTURE_VIEW
import androidx.media3.ui.compose.modifiers.resizeWithContentScale
import androidx.media3.ui.compose.state.rememberPresentationState
import dev.odest.some.R
import dev.odest.some.core.MediaSound
import dev.odest.some.media.MediaPreview
import dev.odest.some.media.MediaTool
import dev.odest.some.media.NUDGE
import dev.odest.some.media.OpenMedia
import dev.odest.some.media.exactTime
import dev.odest.some.media.readTime
import dev.odest.some.player.soundLabels
import dev.odest.some.ui.components.CardCoverCorner
import dev.odest.some.ui.components.CardPadding
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.CoverCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SupportingGap
import dev.odest.some.ui.components.coverShape
import dev.odest.some.ui.music.Cover
import kotlinx.coroutines.flow.collectLatest

private val TimelineHeight = 64.dp
private val PlayButtonHeight = 56.dp
private val CardGap = 12.dp

/** The card with the timeline, so what is left of the page can go to the preview. */
internal val TimelineCardHeight = EdgePadding * 2 + PlayButtonHeight + CardGap + TimelineHeight

/** The same card with everything in one row. */
internal val LowTimelineCardHeight = CardGap * 2 + TimelineHeight

private val SongCoverSize = 72.dp

/** On a stage this high, a song's cover is over its title rather than beside it. */
private val SongStageMinHeight = 220.dp

/** What the title and the artist need of a stage, with the room around them. */
private val SongStageText = 108.dp
private val SongStageCoverMax = 280.dp
private val EndCardPadding = 12.dp

/** How far the handles of a selection reach below a field, and a little more. */
private val SelectionHandleHeight = 32.dp

/** The video, [height] high at most, or the song in a line. */
@Composable
internal fun PreviewLine(job: MediaJob, viewModel: MediaToolViewModel, height: Dp, modifier: Modifier = Modifier) {
    if (job.media.isVideo) {
        BoxWithConstraints(modifier.fillMaxWidth()) {
            val edges = CardPadding * 2
            Video(viewModel, Modifier.fillMaxWidth().height(((maxWidth - edges) * 9 / 16 + edges).coerceAtMost(height)))
        }
    } else {
        Surface(shape = RoundedCornerShape(ContainerCorner), color = MaterialTheme.colorScheme.surfaceContainer, modifier = modifier) {
            SongLine(job.media, Modifier.fillMaxWidth().padding(EdgePadding))
        }
    }
}

/** The video or the song in all the room there is. */
@Composable
internal fun PreviewStage(job: MediaJob, viewModel: MediaToolViewModel, modifier: Modifier = Modifier) {
    if (job.media.isVideo) return Video(viewModel, modifier.fillMaxWidth())
    Surface(shape = RoundedCornerShape(ContainerCorner), color = MaterialTheme.colorScheme.surfaceContainer, modifier = modifier.fillMaxWidth()) {
        BoxWithConstraints(contentAlignment = Alignment.Center) {
            val coverSize = (maxHeight - SongStageText).coerceIn(SongCoverSize, SongStageCoverMax)
            if (maxHeight < SongStageMinHeight) {
                SongLine(job.media, Modifier.fillMaxWidth().padding(CardGap))
            } else {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(SupportingGap),
                    modifier = Modifier.padding(EdgePadding),
                ) {
                    SongCover(job.media, Modifier.size(coverSize))
                    Spacer(Modifier.height(ItemGap))
                    SongWords(job.media, TextAlign.Center)
                }
            }
        }
    }
}

@Composable
private fun SongLine(media: OpenMedia, modifier: Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(RowLeadingGap), verticalAlignment = Alignment.CenterVertically) {
        SongCover(media, Modifier.size(SongCoverSize))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(SupportingGap)) { SongWords(media, TextAlign.Start) }
    }
}

@Composable
private fun SongCover(media: OpenMedia, modifier: Modifier) =
    Cover(media.cover, modifier.clip(coverShape(media.uri.hashCode().toLong())))

/** What the song is called, by itself or else by its file, over whose it is. */
@Composable
private fun SongWords(media: OpenMedia, align: TextAlign) {
    Text(
        text = media.title ?: media.stem,
        style = MaterialTheme.typography.titleMedium,
        textAlign = align,
        maxLines = 2,
        overflow = TextOverflow.Ellipsis,
    )
    media.artist?.let {
        Text(
            text = it,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = align,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** The card with the video, which a tap plays or pauses. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Video(viewModel: MediaToolViewModel, modifier: Modifier) {
    val preview = viewModel.preview
    val label = stringResource(if (preview?.playing == true) R.string.player_pause else R.string.player_play)
    val background = MaterialTheme.colorScheme.surfaceContainer
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier.clip(RoundedCornerShape(ContainerCorner)).background(background).padding(CardPadding),
    ) {
        if (preview == null) return@Box LoadingIndicator()
        val presentation = rememberPresentationState(preview.player)
        // A texture view, unlike the default surface view, is clipped to the rounded corners.
        PlayerSurface(
            player = preview.player,
            surfaceType = SURFACE_TYPE_TEXTURE_VIEW,
            modifier = Modifier
                .resizeWithContentScale(ContentScale.Fit, presentation.videoSizeDp)
                .clip(RoundedCornerShape(CardCoverCorner))
                .clickable(enabled = !preview.failed, onClickLabel = label, onClick = viewModel::togglePreview),
        )
        // The surface has to be there before the first picture is.
        if (presentation.coverSurface) Box(Modifier.fillMaxSize().background(background))
        when {
            preview.failed -> Icon(Icons.Outlined.ErrorOutline, contentDescription = null, tint = MaterialTheme.colorScheme.error)
            presentation.coverSurface -> LoadingIndicator()
        }
    }
}

/**
 * What plays the open file, how far that is and how much is kept, over the timeline.
 *
 * @param low Whether all of it is in one row, for a page that has too little height, or a timeline
 *   that needs no width because nothing is cut.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun TimelineCard(job: MediaJob, viewModel: MediaToolViewModel, low: Boolean) {
    val preview = viewModel.preview
    val at = { preview?.at ?: job.span.from }
    val cuts = job.tool == MediaTool.CUT
    val timeline = @Composable { modifier: Modifier ->
        MediaTimeline(
            job = job,
            cuts = cuts,
            at = at,
            onSeek = viewModel::seek,
            onMove = viewModel::moveTo,
            onGrab = viewModel::grab,
            onDrag = viewModel::dragTo,
            onLetGo = viewModel::letGo,
            modifier = modifier.height(TimelineHeight),
        )
    }
    Surface(shape = RoundedCornerShape(ContainerCorner), color = MaterialTheme.colorScheme.surfaceContainer) {
        if (low) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(CardGap),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth().padding(CardGap),
            ) {
                PlayButton(preview, viewModel::togglePreview, IconButtonDefaults.IconButtonWidthOption.Uniform)
                timeline(Modifier.weight(1f))
                Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(SupportingGap)) {
                    Place(at, length = null)
                    if (cuts) Kept(job.span.seconds) else Time(exactTime(job.media.seconds))
                }
            }
        } else {
            Column(Modifier.fillMaxWidth().padding(EdgePadding), verticalArrangement = Arrangement.spacedBy(CardGap)) {
                Row(horizontalArrangement = Arrangement.spacedBy(CardGap), verticalAlignment = Alignment.CenterVertically) {
                    PlayButton(preview, viewModel::togglePreview)
                    Place(at, job.media.seconds, Modifier.weight(1f))
                    if (cuts) Kept(job.span.seconds)
                }
                timeline(Modifier)
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun PlayButton(
    preview: MediaPreview?,
    onClick: () -> Unit,
    width: IconButtonDefaults.IconButtonWidthOption = IconButtonDefaults.IconButtonWidthOption.Wide,
) {
    val playing = preview?.playing == true
    FilledIconButton(
        onClick = onClick,
        enabled = preview?.failed == false,
        shapes = IconButtonDefaults.shapes(),
        modifier = Modifier.size(IconButtonDefaults.mediumContainerSize(width)),
    ) {
        Icon(
            imageVector = if (playing) Icons.Filled.Pause else Icons.Filled.PlayArrow,
            contentDescription = stringResource(if (playing) R.string.player_pause else R.string.player_play),
            modifier = Modifier.size(IconButtonDefaults.mediumIconSize),
        )
    }
}

/** Where it plays, and with [length], of how long a file. */
@Composable
private fun Place(at: () -> Double, length: Double?, modifier: Modifier = Modifier) {
    val current by rememberUpdatedState(at)
    val time by remember { derivedStateOf { exactTime(current()) } }
    Time(if (length == null) time else "$time / ${exactTime(length)}", modifier)
}

@Composable
private fun Time(text: String, modifier: Modifier = Modifier) =
    Text(text, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = modifier)

/** How long the part is that is kept. */
@Composable
private fun Kept(seconds: Double) {
    Row(horizontalArrangement = Arrangement.spacedBy(SupportingGap), verticalAlignment = Alignment.CenterVertically) {
        Icon(
            imageVector = Icons.Outlined.ContentCut,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(ButtonDefaults.IconSize),
        )
        Text(exactTime(seconds), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
    }
}

/** Where the part starts and where it ends, side by side. */
@Composable
internal fun PartEnds(job: MediaJob, viewModel: MediaToolViewModel) {
    val enabled = job.progress == null
    Row(horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
        End(
            name = stringResource(R.string.media_start),
            second = job.span.from,
            earlier = stringResource(R.string.media_start_earlier),
            later = stringResource(R.string.media_start_later),
            here = stringResource(R.string.media_start_here),
            enabled = enabled,
            onTime = { viewModel.moveTo(Grip.START, it) },
            onNudge = { viewModel.nudge(Grip.START, it) },
            onHere = { viewModel.cutHere(Grip.START) },
            modifier = Modifier.weight(1f),
        )
        End(
            name = stringResource(R.string.media_end),
            second = job.span.until,
            earlier = stringResource(R.string.media_end_earlier),
            later = stringResource(R.string.media_end_later),
            here = stringResource(R.string.media_end_here),
            enabled = enabled,
            onTime = { viewModel.moveTo(Grip.END, it) },
            onNudge = { viewModel.nudge(Grip.END, it) },
            onHere = { viewModel.cutHere(Grip.END) },
            modifier = Modifier.weight(1f),
        )
    }
}

/** An end of the part: its time, to type it, what moves it a little, and what puts it where it plays. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun End(
    name: String,
    second: Double,
    earlier: String,
    later: String,
    here: String,
    enabled: Boolean,
    onTime: (Double) -> Unit,
    onNudge: (Double) -> Unit,
    onHere: () -> Unit,
    modifier: Modifier,
) {
    Surface(shape = RoundedCornerShape(ContainerCorner), color = MaterialTheme.colorScheme.surfaceContainer, modifier = modifier) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(ItemGap),
            modifier = Modifier.padding(EndCardPadding),
        ) {
            Text(name, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
            TimeField(name, second, enabled, onTime)
            Row(horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
                NudgeButton(Icons.Outlined.Remove, earlier, enabled, Modifier.weight(1f)) { onNudge(-NUDGE) }
                NudgeButton(Icons.Outlined.Add, later, enabled, Modifier.weight(1f)) { onNudge(NUDGE) }
            }
            FilledTonalButton(
                onClick = onHere,
                enabled = enabled,
                shapes = ButtonDefaults.shapes(),
                contentPadding = ButtonDefaults.SmallContentPadding,
                modifier = Modifier.fillMaxWidth().heightIn(min = HeaderHeight),
            ) {
                Text(here, textAlign = TextAlign.Center)
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun NudgeButton(icon: ImageVector, label: String, enabled: Boolean, modifier: Modifier, onClick: () -> Unit) {
    FilledTonalIconButton(
        onClick = onClick,
        enabled = enabled,
        shapes = IconButtonDefaults.shapes(),
        modifier = modifier.height(HeaderHeight),
    ) {
        Icon(icon, contentDescription = label)
    }
}

/** A time that can be typed. It counts once the keyboard is done, and what is no time is taken back. */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun TimeField(name: String, second: Double, enabled: Boolean, onTime: (Double) -> Unit) {
    val text = rememberTextFieldState(exactTime(second))
    val interactions = remember { MutableInteractionSource() }
    val focused by interactions.collectIsFocusedAsState()
    val focus = LocalFocusManager.current
    LaunchedEffect(second, focused) {
        // Typing takes the place of the old time.
        if (focused) text.edit { selectAll() } else text.setTextAndPlaceCursorAtEnd(exactTime(second))
    }
    var typing by remember { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(CoverCorner)
    val outline = if (focused) Modifier.border(2.dp, colors.primary, shape) else Modifier
    TimeKeyboard {
        BasicTextField(
            state = text,
            enabled = enabled,
            textStyle = MaterialTheme.typography.titleLarge.copy(color = colors.onSurface, textAlign = TextAlign.Center),
            cursorBrush = SolidColor(colors.primary),
            lineLimits = TextFieldLineLimits.SingleLine,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            onKeyboardAction = { focus.clearFocus() },
            interactionSource = interactions,
            decorator = { field -> Box(contentAlignment = Alignment.Center) { field() } },
            modifier = Modifier
                .fillMaxWidth()
                .keptAboveKeyboard(focused)
                .heightIn(min = HeaderHeight)
                .clip(shape)
                .background(colors.surfaceContainerHighest)
                .then(outline)
                .onFocusChanged { state ->
                    if (typing && !state.isFocused) {
                        val typed = text.text.toString()
                        if (typed != exactTime(second)) readTime(typed)?.let(onTime)
                    }
                    typing = state.isFocused
                }
                .semantics { contentDescription = name },
        )
    }
}

/** Scrolls a field that is [focused] above the keyboard, and the handles of its selection with it. */
@Composable
internal fun Modifier.keptAboveKeyboard(focused: Boolean): Modifier {
    val view = remember { BringIntoViewRequester() }
    var size by remember { mutableStateOf(IntSize.Zero) }
    val keyboard = WindowInsets.ime
    val density = LocalDensity.current
    LaunchedEffect(focused) {
        if (!focused) return@LaunchedEffect
        val low = with(density) { SelectionHandleHeight.toPx() }
        snapshotFlow { keyboard.getBottom(density) }
            .collectLatest { view.bringIntoView(Rect(0f, 0f, size.width.toFloat(), size.height + low)) }
    }
    return bringIntoViewRequester(view).onSizeChanged { size = it }
}

/** Gives the fields in [content] a keyboard for times, whose colon the ones for numbers lack. */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun TimeKeyboard(content: @Composable () -> Unit) {
    InterceptPlatformTextInput(
        interceptor = { request, next ->
            next.startInputMethod(
                PlatformTextInputMethodRequest { attributes ->
                    request.createInputConnection(attributes).also {
                        attributes.inputType = InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_TIME
                    }
                },
            )
        },
        content = content,
    )
}

/** What the sounds of a file are called: their languages in the app's own, and more where two would read the same. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
@Composable
internal fun soundNames(sounds: List<MediaSound>): List<String> = soundLabels(
    remember(sounds) {
        sounds.map { Format.Builder().setLanguage(it.language).setLabel(it.name).setChannelCount(it.channels).build() }
    },
)
