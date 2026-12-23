package dev.odest.some.player

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Audiotrack
import androidx.compose.material.icons.outlined.HighQuality
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material.icons.outlined.Subtitles
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import dev.odest.some.ui.components.AdaptiveSheet
import androidx.compose.material3.ListItemShapes
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import dev.odest.some.R

/**
 * Something the player's options offer to do with the video, such as downloading or sharing it,
 * given by whoever knows where the video comes from.
 *
 * @param panel The choices of a panel of its own, titled [label], which opens in the options'
 *   place instead of [onClick]; given a function that closes it.
 */
class PlayerAction(
    val icon: ImageVector,
    @param:StringRes val label: Int,
    val panel: (@Composable (close: () -> Unit) -> Unit)? = null,
    val onClick: () -> Unit = {},
)

/** Space below the last row of the options. */
private val OptionsBottomPadding = 16.dp

/** The groups' distance from the panel's sides, as in the menus of the lists. */
private val OptionsHorizontalPadding = 16.dp

/** Between the settings and the actions, as between groups. */
private val GroupGap = 24.dp

/** One setting in the options: what it is, its value now, and the panel it opens. */
private class PlayerSetting(val icon: ImageVector, val label: Int, val value: String, val sheet: TrackSheet)

/**
 * The player's options, for the panel its top bar's button opens: first its settings, each with
 * its value now, opening that setting's own panel through [onOpenSheet]; then [actions], each
 * kind as its own segmented group, as in the menus of the lists. Only the
 * settings the video has are listed, as the buttons they replace were shown. Whoever shows the
 * list closes the panel on either callback.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun PlayerOptionsList(
    trackSelection: TrackSelectionState,
    showSpeed: Boolean,
    playbackSpeed: Float,
    actions: List<PlayerAction>,
    onOpenSheet: (TrackSheet) -> Unit,
    onAction: (PlayerAction) -> Unit,
) {
    val settings = playerSettings(trackSelection, showSpeed, playbackSpeed)
    LazyColumn(
        contentPadding = PaddingValues(
            start = OptionsHorizontalPadding,
            end = OptionsHorizontalPadding,
            bottom = OptionsBottomPadding,
        ),
        verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
    ) {
        itemsIndexed(settings, key = { _, setting -> setting.sheet }) { index, setting ->
            OptionRow(
                icon = setting.icon,
                label = stringResource(setting.label),
                value = setting.value,
                shape = ListItemDefaults.segmentedShapes(index, settings.size),
                onClick = { onOpenSheet(setting.sheet) },
            )
        }
        itemsIndexed(actions, key = { _, action -> action.label }) { index, action ->
            OptionRow(
                icon = action.icon,
                label = stringResource(action.label),
                value = null,
                shape = ListItemDefaults.segmentedShapes(index, actions.size),
                onClick = { onAction(action) },
                // The list's gap is already between them.
                modifier = if (index == 0 && settings.isNotEmpty()) {
                    Modifier.padding(top = GroupGap - ListItemDefaults.SegmentedGap)
                } else {
                    Modifier
                },
            )
        }
    }
}

/**
 * The options panel and the panels of its settings, shared by the video and Shorts players:
 * [openSheet] says which is open, and [onOpenSheetChange] opens another or, with null, closes
 * them. A setting picked in the options opens its panel once the options have slid away, and so
 * does an action with a panel of its own. [TrackSheet.CHAPTERS] is the video player's own.
 *
 * They draw over the box they are placed in, which should fill the screen.
 */
@Composable
internal fun BoxScope.PlayerSheets(
    openSheet: TrackSheet?,
    onOpenSheetChange: (TrackSheet?) -> Unit,
    trackSelection: TrackSelectionState,
    showSpeed: Boolean,
    playbackSpeed: Float,
    onPlaybackSpeedChange: (Float) -> Unit,
    actions: List<PlayerAction>,
) {
    // The setting picked in the options, whose panel opens once the options have slid away.
    var nextSheet by rememberSaveable { mutableStateOf<TrackSheet?>(null) }
    // The label of the action whose panel is open, kept while it slides away.
    var panelLabel by rememberSaveable { mutableStateOf<Int?>(null) }
    val panelAction = actions.firstOrNull { it.label == panelLabel && it.panel != null }
    val closeSheet = { onOpenSheetChange(null) }

    // One panel per sheet, so each keeps its content while it slides away.
    AdaptiveSheet(
        visible = openSheet == TrackSheet.OPTIONS,
        title = stringResource(R.string.player_options),
        onDismiss = {
            onOpenSheetChange(nextSheet)
            nextSheet = null
        },
    ) { close ->
        PlayerOptionsList(
            trackSelection = trackSelection,
            showSpeed = showSpeed,
            playbackSpeed = playbackSpeed,
            actions = actions,
            onOpenSheet = { sheet ->
                nextSheet = sheet
                close()
            },
            onAction = { action ->
                if (action.panel != null) {
                    panelLabel = action.label
                    nextSheet = TrackSheet.ACTION
                    close()
                } else {
                    close()
                    action.onClick()
                }
            },
        )
    }
    AdaptiveSheet(
        visible = openSheet == TrackSheet.ACTION && panelAction != null,
        title = panelAction?.let { stringResource(it.label) }.orEmpty(),
        onDismiss = closeSheet,
    ) { close ->
        panelAction?.panel?.invoke(close)
    }
    AdaptiveSheet(
        visible = openSheet == TrackSheet.SPEED,
        title = stringResource(R.string.player_speed),
        onDismiss = closeSheet,
    ) { close ->
        SpeedSelectionList(speed = playbackSpeed, onSelect = onPlaybackSpeedChange, onDone = close)
    }
    AdaptiveSheet(
        visible = openSheet == TrackSheet.QUALITY,
        title = stringResource(R.string.player_quality),
        onDismiss = closeSheet,
    ) { close ->
        QualitySelectionList(
            qualities = trackSelection.videoQualities,
            isAuto = trackSelection.isAutoQuality,
            onSelect = trackSelection::selectQuality,
            onSelectAuto = trackSelection::selectAutoQuality,
            onDone = close,
        )
    }
    AdaptiveSheet(
        visible = openSheet == TrackSheet.AUDIO,
        title = stringResource(R.string.player_audio_tracks),
        onDismiss = closeSheet,
    ) { close ->
        TrackSelectionList(
            options = trackSelection.audioTracks,
            onSelect = trackSelection::select,
            onDone = close,
        )
    }
    AdaptiveSheet(
        visible = openSheet == TrackSheet.TEXT,
        title = stringResource(R.string.player_subtitles),
        onDismiss = closeSheet,
    ) { close ->
        TrackSelectionList(
            options = trackSelection.textTracks,
            onSelect = trackSelection::select,
            onDone = close,
            onSelectOff = trackSelection::disableText,
        )
    }
}

/** Whether the options would list anything, so their button is worth showing. */
internal fun hasPlayerOptions(trackSelection: TrackSelectionState, showSpeed: Boolean, actions: List<PlayerAction>) =
    showSpeed || actions.isNotEmpty() || trackSelection.showsQuality || trackSelection.showsAudio || trackSelection.showsText

private val TrackSelectionState.showsQuality get() = isEnabled && videoQualities.size > 1
private val TrackSelectionState.showsAudio get() = isEnabled && audioTracks.size > 1
private val TrackSelectionState.showsText get() = isEnabled && textTracks.isNotEmpty()

/** The settings the video has, in the order the top bar used to show their buttons. */
@Composable
private fun playerSettings(
    trackSelection: TrackSelectionState,
    showSpeed: Boolean,
    playbackSpeed: Float,
): List<PlayerSetting> {
    val audioLabels = trackLabels(trackSelection.audioTracks)
    val textLabels = trackLabels(trackSelection.textTracks)
    return listOfNotNull(
        if (showSpeed) {
            PlayerSetting(Icons.Outlined.Speed, R.string.player_speed, speedLabel(playbackSpeed), TrackSheet.SPEED)
        } else {
            null
        },
        if (trackSelection.showsQuality) {
            val selected = trackSelection.videoQualities.firstOrNull { it.option.isSelected }
            val value = if (trackSelection.isAutoQuality || selected == null) {
                stringResource(R.string.player_quality_auto)
            } else {
                qualityLabel(selected)
            }
            PlayerSetting(Icons.Outlined.HighQuality, R.string.player_quality, value, TrackSheet.QUALITY)
        } else {
            null
        },
        if (trackSelection.showsAudio) {
            val selected = trackSelection.audioTracks.indexOfFirst { it.isSelected }
            PlayerSetting(
                Icons.Outlined.Audiotrack,
                R.string.player_audio_tracks,
                audioLabels.getOrNull(selected).orEmpty(),
                TrackSheet.AUDIO,
            )
        } else {
            null
        },
        if (trackSelection.showsText) {
            val selected = trackSelection.textTracks.indexOfFirst { it.isSelected }
            PlayerSetting(
                Icons.Outlined.Subtitles,
                R.string.player_subtitles,
                textLabels.getOrNull(selected) ?: stringResource(R.string.player_track_off),
                TrackSheet.TEXT,
            )
        } else {
            null
        },
    )
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun OptionRow(
    icon: ImageVector,
    label: String,
    value: String?,
    shape: ListItemShapes,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    SegmentedListItem(
        onClick = onClick,
        shapes = shape,
        colors = ListItemDefaults.segmentedColors(),
        leadingContent = { Icon(icon, contentDescription = null) },
        supportingContent = value?.takeIf { it.isNotEmpty() }?.let { text ->
            { Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        },
        modifier = modifier,
    ) {
        Text(label)
    }
}
