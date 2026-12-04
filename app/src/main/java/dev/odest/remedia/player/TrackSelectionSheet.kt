package dev.odest.remedia.player

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.media3.common.C
import androidx.media3.common.Format
import dev.odest.remedia.R
import java.util.Locale

/**
 * Bottom sheet listing [options] as radio choices.
 *
 * @param onSelectOff When not null, an "Off" choice is shown first and calls this when picked.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrackSelectionSheet(
    title: String,
    options: List<TrackOption>,
    onSelect: (TrackOption) -> Unit,
    onDismiss: () -> Unit,
    onSelectOff: (() -> Unit)? = null,
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        )
        LazyColumn(contentPadding = PaddingValues(bottom = 16.dp)) {
            if (onSelectOff != null) {
                item {
                    TrackRow(
                        label = stringResource(R.string.player_track_off),
                        selected = options.none { it.isSelected },
                        onClick = {
                            onSelectOff()
                            onDismiss()
                        },
                    )
                }
            }
            itemsIndexed(options) { position, option ->
                TrackRow(
                    label = trackLabel(option.format, position),
                    selected = option.isSelected,
                    onClick = {
                        onSelect(option)
                        onDismiss()
                    },
                )
            }
        }
    }
}

/** Bottom sheet listing [qualities] as radio choices, after an "Auto" choice. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QualitySelectionSheet(
    qualities: List<VideoQuality>,
    isAuto: Boolean,
    onSelect: (VideoQuality) -> Unit,
    onSelectAuto: () -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Text(
            text = stringResource(R.string.player_quality),
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        )
        LazyColumn(contentPadding = PaddingValues(bottom = 16.dp)) {
            item {
                TrackRow(
                    label = stringResource(R.string.player_quality_auto),
                    selected = isAuto,
                    onClick = {
                        onSelectAuto()
                        onDismiss()
                    },
                )
            }
            items(qualities) { quality ->
                TrackRow(
                    label = qualityLabel(quality),
                    selected = !isAuto && quality.option.isSelected,
                    onClick = {
                        onSelect(quality)
                        onDismiss()
                    },
                )
            }
        }
    }
}

/** "720p", or "1080p60" above 30 frames per second. */
@Composable
private fun qualityLabel(quality: VideoQuality): String =
    if (quality.frameRate > 30) {
        stringResource(R.string.player_quality_resolution_fps, quality.resolution, quality.frameRate)
    } else {
        stringResource(R.string.player_quality_resolution, quality.resolution)
    }

@Composable
private fun TrackRow(label: String, selected: Boolean, onClick: () -> Unit) {
    ListItem(
        selected = selected,
        onClick = onClick,
        leadingContent = { RadioButton(selected = selected, onClick = null) },
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 2.dp),
    ) {
        Text(label)
    }
}

/** A readable name for a track: its label and language, plus the channel layout for audio. */
@Composable
private fun trackLabel(format: Format, position: Int): String {
    val language = format.language
        ?.takeIf { it != C.LANGUAGE_UNDETERMINED }
        ?.let { Locale.forLanguageTag(it).displayName }
        ?.takeIf { it.isNotBlank() }
    val channels = when (format.channelCount) {
        1 -> stringResource(R.string.player_audio_mono)
        2 -> stringResource(R.string.player_audio_stereo)
        6 -> stringResource(R.string.player_audio_surround_5_1)
        8 -> stringResource(R.string.player_audio_surround_7_1)
        else -> null
    }
    val name = listOfNotNull(format.label, language).distinct().joinToString(" · ")
        .ifEmpty { stringResource(R.string.player_track_number, position + 1) }
    return listOfNotNull(name, channels).joinToString(" · ")
}
