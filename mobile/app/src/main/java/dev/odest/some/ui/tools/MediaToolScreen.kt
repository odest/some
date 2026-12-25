package dev.odest.some.ui.tools

import android.text.format.Formatter
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fitInside
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.VolumeOff
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.ContentCut
import androidx.compose.material.icons.outlined.EditNote
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.MusicVideo
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DividerDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.keepScreenOn
import androidx.compose.ui.layout.WindowInsetsRulers
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import androidx.graphics.shapes.RoundedPolygon
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.window.core.layout.WindowSizeClass
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.download.Downloads
import dev.odest.some.media.MediaTool
import dev.odest.some.media.NewMedia
import dev.odest.some.player.formatTime
import dev.odest.some.ui.components.ContainerCorner
import dev.odest.some.ui.components.EdgePadding
import dev.odest.some.ui.components.HeaderHeight
import dev.odest.some.ui.components.IconButtonEdgeInset
import dev.odest.some.ui.components.ItemGap
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.SheetButtonHeight
import dev.odest.some.ui.components.isGranted
import dev.odest.some.youtube.SavedKind
import kotlin.math.roundToInt

/** From this width on, what is chosen of a file is beside its preview rather than under it. */
private val TwoPanesMinWidth = 520.dp

/** The pane with what is chosen, which takes a share of the width between these. */
private val PaneMinWidth = 280.dp
private val PaneMaxWidth = 400.dp
private const val PANE_SHARE = 0.4f

/** The preview is at least this high, and on a page one below the other at most this much of it. */
private val PreviewMinHeight = 120.dp
private const val PREVIEW_SHARE = 0.36f

/** What is left for the preview on a page too low for [PreviewMinHeight]. */
private val LowPreviewMinHeight = 72.dp

private val SignSize = 40.dp

@get:StringRes
internal val MediaTool.title: Int
    get() = when (this) {
        MediaTool.CUT -> R.string.media_cut
        MediaTool.SOUND -> R.string.media_sound
        MediaTool.SILENT -> R.string.media_silent
        MediaTool.DETAILS -> R.string.media_details
    }

@get:StringRes
internal val MediaTool.summary: Int
    get() = when (this) {
        MediaTool.CUT -> R.string.media_cut_summary
        MediaTool.SOUND -> R.string.media_sound_summary
        MediaTool.SILENT -> R.string.media_silent_summary
        MediaTool.DETAILS -> R.string.media_details_summary
    }

internal val MediaTool.icon: ImageVector
    get() = when (this) {
        MediaTool.CUT -> Icons.Outlined.ContentCut
        MediaTool.SOUND -> Icons.Outlined.MusicVideo
        MediaTool.SILENT -> Icons.AutoMirrored.Outlined.VolumeOff
        MediaTool.DETAILS -> Icons.Outlined.EditNote
    }

/** The shape behind the tool's icon on its card. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
internal val MediaTool.shape: RoundedPolygon
    get() = when (this) {
        MediaTool.CUT -> MaterialShapes.Clover4Leaf
        MediaTool.SOUND -> MaterialShapes.Cookie12Sided
        MediaTool.SILENT -> MaterialShapes.Pentagon
        MediaTool.DETAILS -> MaterialShapes.Gem
    }

/**
 * A [tool] that makes a new file of one of the user's songs or videos. First the file is chosen, then
 * it shows with what can be chosen of it. It opens over the Tools tab.
 *
 * @param onPlay Called to play the new file.
 * @param onOpenLibrary Called to show the side of the library that the new file is on.
 */
@Composable
internal fun MediaToolScreen(
    tool: MediaTool,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onPlay: (NewMedia) -> Unit,
    onOpenLibrary: (SavedKind) -> Unit,
    viewModel: MediaToolViewModel = viewModel(),
) {
    val context = LocalContext.current
    val activity = LocalActivity.current
    val opened by viewModel.job.collectAsStateWithLifecycle()
    // That of another tool is closed in a moment.
    val job = opened?.takeIf { it.tool == tool }
    val opening by viewModel.opening.collectAsStateWithLifecycle()
    DisposableEffect(viewModel, tool) {
        viewModel.show(tool)
        onDispose { viewModel.hide(comesBack = activity?.isChangingConfigurations == true) }
    }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { viewModel.pausePreview() }
    LaunchedEffect(viewModel) {
        viewModel.troubles.collect { Toast.makeText(context, it.text, Toast.LENGTH_SHORT).show() }
    }
    // From a file back to where it was chosen, but a file that is being written is left to that.
    val back = { if (job == null || job.progress != null) onBack() else viewModel.close() }
    BackHandler(onBack = back)
    val places = rememberSaveableStateHolder()

    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        ToolHeader(stringResource(tool.title), back)
        if (job == null) {
            places.SaveableStateProvider(tool) {
                MediaChooser(tool, opening, bottomPadding, onOpen = { viewModel.open(tool, it) })
            }
        } else {
            Editor(job, viewModel, bottomPadding, onPlay, onOpenLibrary)
        }
    }
}

/** The header of a tool's page. In a low window, such as a phone's on its side, a field that is typed in takes its room. */
@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ToolHeader(title: String, onBack: () -> Unit) {
    val isLow = LocalWindowInfo.current.containerDpSize.height < WindowSizeClass.HEIGHT_DP_MEDIUM_LOWER_BOUND.dp
    if (isLow && WindowInsets.isImeVisible) return
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.padding(start = IconButtonEdgeInset, top = EdgePadding, end = EdgePadding).height(HeaderHeight),
    ) {
        IconButton(onClick = onBack, shapes = IconButtonDefaults.shapes()) {
            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.back))
        }
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = ItemGap).semantics { heading() },
        )
    }
}

/**
 * The open file: its preview over the timeline, and what is chosen of it below them, or beside them
 * where there is room for that. What saves it stays in sight.
 */
@Composable
private fun Editor(
    job: MediaJob,
    viewModel: MediaToolViewModel,
    bottomPadding: Dp,
    onPlay: (NewMedia) -> Unit,
    onOpenLibrary: (SavedKind) -> Unit,
) {
    val preview = viewModel.preview
    LaunchedEffect(preview, preview?.playing) {
        while (preview?.playing == true) withFrameNanos { preview.tick() }
    }
    val foot = @Composable { modifier: Modifier -> Foot(job, viewModel, onPlay, onOpenLibrary, modifier) }
    val busy = if (job.progress != null || preview?.playing == true) Modifier.keepScreenOn() else Modifier
    BoxWithConstraints(busy.fillMaxSize()) {
        val page = Modifier.padding(start = EdgePadding, top = ItemGap, end = EdgePadding)
        val end = EdgePadding + bottomPadding
        val cuts = job.tool == MediaTool.CUT
        if (maxWidth < TwoPanesMinWidth) {
            val preview = (maxHeight * PREVIEW_SHARE).coerceAtLeast(PreviewMinHeight)
            Column(page) {
                ScrollingPane(Modifier.weight(1f)) {
                    PreviewLine(job, viewModel, height = preview)
                    TimelineCard(job, viewModel, low = !cuts)
                    Choices(job, viewModel)
                }
                foot(Modifier.padding(top = ItemGap, bottom = end))
            }
        } else {
            val pane = (maxWidth * PANE_SHARE).coerceIn(PaneMinWidth, PaneMaxWidth)
            val room = maxHeight - ItemGap * 2 - end
            val low = !cuts || room - TimelineCardHeight < PreviewMinHeight
            val preview = if (low) (room - LowTimelineCardHeight).coerceAtLeast(LowPreviewMinHeight) else room - TimelineCardHeight
            Row(page.padding(bottom = end), horizontalArrangement = Arrangement.spacedBy(EdgePadding)) {
                ScrollingPane(Modifier.weight(1f).fillMaxHeight()) {
                    PreviewStage(job, viewModel, Modifier.height(preview))
                    TimelineCard(job, viewModel, low)
                }
                Column(Modifier.width(pane).fillMaxHeight()) {
                    ScrollingPane(Modifier.weight(1f)) { Choices(job, viewModel) }
                    foot(Modifier.padding(top = ItemGap))
                }
            }
        }
    }
}

/**
 * What a page is made of, one below the other. While something is typed, it ends above the keyboard.
 *
 * @param shape What it is cut to. As it is, that suits cards. Cut straight, it has a line at its end
 *   while there is more below, since that may be out of sight altogether.
 */
@Composable
internal fun ScrollingPane(
    modifier: Modifier,
    shape: Shape = RoundedCornerShape(ContainerCorner),
    content: @Composable ColumnScope.() -> Unit,
) {
    val scroll = rememberScrollState()
    val line = MaterialTheme.colorScheme.outlineVariant
    Column(
        verticalArrangement = Arrangement.spacedBy(ItemGap),
        modifier = modifier
            .fitInside(WindowInsetsRulers.Ime.current)
            .clip(shape)
            .drawWithContent {
                drawContent()
                if (shape == RectangleShape && scroll.canScrollForward) {
                    val wide = DividerDefaults.Thickness.toPx()
                    drawRect(line, Offset(0f, size.height - wide), Size(size.width, wide))
                }
            }
            .verticalScroll(scroll),
        content = content,
    )
}

/** What can be chosen of the open file, and what there is to know before it is saved. */
@Composable
private fun Choices(job: MediaJob, viewModel: MediaToolViewModel) {
    when (job.tool) {
        MediaTool.CUT -> PartEnds(job, viewModel)
        MediaTool.SOUND -> if (job.media.sounds.size > 1) Sounds(job, viewModel::pickSound)
        else -> Unit
    }
    val hint = when (job.tool) {
        MediaTool.CUT -> if (job.span.starts.isEmpty()) R.string.media_part_hint else R.string.media_start_hint
        MediaTool.SOUND -> R.string.media_sound_hint
        else -> R.string.media_silent_hint
    }
    Text(
        text = stringResource(hint),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = EdgePadding, vertical = ItemGap),
    )
}

/** The sounds of a video, one of which is taken. */
@Composable
private fun Sounds(job: MediaJob, onPick: (Int) -> Unit) {
    val names = soundNames(job.media.sounds)
    Surface(shape = RoundedCornerShape(ContainerCorner), color = MaterialTheme.colorScheme.surfaceContainer) {
        Column(Modifier.fillMaxWidth().padding(vertical = ItemGap).selectableGroup()) {
            Text(
                text = stringResource(R.string.media_which_sound),
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(horizontal = EdgePadding, vertical = ItemGap).semantics { heading() },
            )
            names.forEachIndexed { index, name ->
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .selectable(
                            selected = index == job.sound,
                            enabled = job.progress == null,
                            role = Role.RadioButton,
                            onClick = { onPick(index) },
                        )
                        .heightIn(min = HeaderHeight)
                        .padding(horizontal = EdgePadding),
                ) {
                    RadioButton(selected = index == job.sound, onClick = null, enabled = job.progress == null)
                    Text(name, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(start = RowLeadingGap))
                }
            }
        }
    }
}

/** What saves the new file, or how far that is, or where the file is now. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Foot(
    job: MediaJob,
    viewModel: MediaToolViewModel,
    onPlay: (NewMedia) -> Unit,
    onOpenLibrary: (SavedKind) -> Unit,
    modifier: Modifier,
) {
    val context = LocalContext.current
    // Before Android 10, saving into the shared folders needs it.
    val permission = rememberLauncherForActivityResult(RequestPermission()) { if (it) viewModel.make() }
    val save = {
        val needed = Downloads.storagePermission
        if (needed != null && !context.isGranted(needed)) permission.launch(needed) else viewModel.make()
    }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ItemGap)) {
        val made = job.made
        when {
            job.progress != null -> Saving(job.progress, viewModel::stop)
            made != null -> Saved(made, onPlay, onOpenLibrary)
            else -> {
                job.failure?.let { TroubleLine(stringResource(it.text)) }
                SaveButton(
                    text = stringResource(if (job.tool == MediaTool.SOUND) R.string.media_save_sound else R.string.media_save_copy),
                    icon = job.tool.icon,
                    enabled = job.canMake,
                    onClick = save,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun SaveButton(text: String, icon: ImageVector, enabled: Boolean, onClick: () -> Unit) {
    Button(
        onClick = onClick,
        enabled = enabled,
        shapes = ButtonDefaults.shapes(),
        modifier = Modifier.fillMaxWidth().heightIn(min = SheetButtonHeight),
    ) {
        Icon(icon, contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
        Text(text)
    }
}

/** Why something couldn't be saved. */
@Composable
internal fun TroubleLine(text: String) {
    Row(horizontalArrangement = Arrangement.spacedBy(ItemGap), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.Outlined.ErrorOutline, contentDescription = null, tint = MaterialTheme.colorScheme.error)
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Saving(progress: Float, onStop: () -> Unit) {
    val saving = stringResource(R.string.media_saving)
    Row(horizontalArrangement = Arrangement.spacedBy(EdgePadding), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(ItemGap)) {
            Text("$saving ${(progress * 100).roundToInt()}%", style = MaterialTheme.typography.bodyMedium)
            LinearWavyProgressIndicator(
                progress = { progress },
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = saving },
            )
        }
        FilledTonalButton(onClick = onStop, shapes = ButtonDefaults.shapes(), modifier = Modifier.heightIn(min = SheetButtonHeight)) {
            Icon(Icons.Filled.Close, contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
            Spacer(Modifier.width(ButtonDefaults.IconSpacing))
            Text(stringResource(R.string.stop))
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Saved(made: NewMedia, onPlay: (NewMedia) -> Unit, onOpenLibrary: (SavedKind) -> Unit) {
    val context = LocalContext.current
    Row(horizontalArrangement = Arrangement.spacedBy(RowLeadingGap), verticalAlignment = Alignment.CenterVertically) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.size(SignSize).clip(MaterialShapes.Sunny.toShape()).background(MaterialTheme.colorScheme.primaryContainer),
        ) {
            Icon(Icons.Filled.Check, contentDescription = null, tint = MaterialTheme.colorScheme.onPrimaryContainer)
        }
        Column(Modifier.weight(1f)) {
            Text(
                text = stringResource(R.string.media_saved_as, made.name),
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = "${formatTime((made.seconds * 1_000).toLong())} · ${Formatter.formatShortFileSize(context, made.size)}",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(ItemGap)) {
        FilledTonalButton(
            onClick = { onOpenLibrary(if (made.isSong) SavedKind.MUSIC else SavedKind.VIDEO) },
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier.weight(1f).heightIn(min = SheetButtonHeight),
        ) {
            Icon(Icons.Outlined.Folder, contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
            Spacer(Modifier.width(ButtonDefaults.IconSpacing))
            Text(stringResource(R.string.transfer_in_library))
        }
        Button(onClick = { onPlay(made) }, shapes = ButtonDefaults.shapes(), modifier = Modifier.heightIn(min = SheetButtonHeight)) {
            Icon(Icons.Filled.PlayArrow, contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
            Spacer(Modifier.width(ButtonDefaults.IconSpacing))
            Text(stringResource(R.string.player_play))
        }
    }
}
