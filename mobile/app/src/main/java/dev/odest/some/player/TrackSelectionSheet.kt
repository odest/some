package dev.odest.some.player

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ListItem
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.media3.common.C
import androidx.media3.common.Format
import dev.odest.some.R
import java.text.NumberFormat
import java.util.Locale

/** Space below the last choice of a list. */
private val ListBottomPadding = 16.dp

/**
 * [options] as radio choices, for a panel. Picking one calls [onDone] after it.
 *
 * @param onSelectOff When not null, an "Off" choice is shown first and calls this when picked.
 */
@Composable
fun TrackSelectionList(
    options: List<TrackOption>,
    onSelect: (TrackOption) -> Unit,
    onDone: () -> Unit,
    onSelectOff: (() -> Unit)? = null,
) {
    val labels = trackLabels(options)
    LazyColumn(contentPadding = PaddingValues(bottom = ListBottomPadding)) {
        if (onSelectOff != null) {
            item {
                TrackRow(
                    label = stringResource(R.string.player_track_off),
                    selected = options.none { it.isSelected },
                    onClick = {
                        onSelectOff()
                        onDone()
                    },
                )
            }
        }
        itemsIndexed(options) { position, option ->
            TrackRow(
                label = labels[position],
                selected = option.isSelected,
                onClick = {
                    onSelect(option)
                    onDone()
                },
            )
        }
    }
}

/**
 * [qualities] as radio choices after an "Auto" choice, for a panel. Picking one calls [onDone]
 * after it.
 *
 * @param picked The one picked now, or null for Auto.
 */
@Composable
fun QualitySelectionList(
    qualities: List<VideoQuality>,
    picked: VideoQuality?,
    onSelect: (VideoQuality) -> Unit,
    onSelectAuto: () -> Unit,
    onDone: () -> Unit,
) {
    LazyColumn(contentPadding = PaddingValues(bottom = ListBottomPadding)) {
        item {
            TrackRow(
                label = stringResource(R.string.player_quality_auto),
                selected = picked == null,
                onClick = {
                    onSelectAuto()
                    onDone()
                },
            )
        }
        items(qualities) { quality ->
            TrackRow(
                label = qualityLabel(quality),
                selected = quality == picked,
                onClick = {
                    onSelect(quality)
                    onDone()
                },
            )
        }
    }
}

/** The playback speeds offered, in the order shown. */
internal val PlaybackSpeeds = listOf(0.25f, 0.5f, 1f, 1.25f, 1.5f, 2f, 3f)

/** The playback speeds as radio choices, for a panel. Picking one calls [onDone] after it. */
@Composable
fun SpeedSelectionList(
    speed: Float,
    onSelect: (Float) -> Unit,
    onDone: () -> Unit,
) {
    LazyColumn(contentPadding = PaddingValues(bottom = ListBottomPadding)) {
        items(PlaybackSpeeds) { option ->
            TrackRow(
                label = speedLabel(option),
                selected = option == speed,
                onClick = {
                    onSelect(option)
                    onDone()
                },
            )
        }
    }
}

/** "Normal" for 1x, otherwise the speed in the current locale's number format, such as "1.5x". */
@Composable
internal fun speedLabel(speed: Float): String =
    if (speed == 1f) {
        stringResource(R.string.player_speed_normal)
    } else {
        val number = NumberFormat.getNumberInstance(LocalConfiguration.current.locales[0]).apply {
            maximumFractionDigits = 2
        }.format(speed)
        stringResource(R.string.player_speed_value, number)
    }

/** "720p", or "1080p60" above [STANDARD_FRAME_RATE]. */
@Composable
internal fun qualityLabel(quality: VideoQuality): String {
    val name = if (quality.frameRate > 0) {
        stringResource(R.string.player_quality_resolution_fps, quality.resolution, quality.frameRate)
    } else {
        stringResource(R.string.player_quality_resolution, quality.resolution)
    }
    return qualityName(name, quality.resolution)
}

/** The quality [name] of a picture with [lines], with what else it goes by: "2160p60 (4K)". */
internal fun qualityName(name: String, lines: Int): String = when (lines) {
    2160 -> "$name (4K)"
    1440 -> "$name (2K)"
    else -> name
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

/** How YouTube ends the name of a video's own audio track, as in "American English - original". */
private const val YOUTUBE_ORIGINAL_SUFFIX = " - original"

/** Short names for [options], as [soundLabels] gives them. */
@Composable
internal fun trackLabels(options: List<TrackOption>): List<String> = soundLabels(options.map { it.format })

/**
 * Short names for [formats]: the language in the app's language, such as "Russian", with the
 * video's original audio marked. The names YouTube gives its tracks, such as
 * "Русский - dubbed-auto", are left out. Only where two names would read the same is more
 * added: first the region, then the track's own name and its channel layout.
 */
@Composable
internal fun soundLabels(formats: List<Format>): List<String> {
    val locale = LocalConfiguration.current.locales[0]
    val original = stringResource(R.string.player_audio_original)
    val details = formats.mapIndexed { position, format ->
        val language = format.language
            ?.takeIf { it != C.LANGUAGE_UNDETERMINED }
            ?.let(Locale::forLanguageTag)
        val isOriginal = format.label?.endsWith(YOUTUBE_ORIGINAL_SUFFIX) == true
        val channels = when (format.channelCount) {
            1 -> stringResource(R.string.player_audio_mono)
            2 -> stringResource(R.string.player_audio_stereo)
            6 -> stringResource(R.string.player_audio_surround_5_1)
            8 -> stringResource(R.string.player_audio_surround_7_1)
            else -> null
        }
        val fallback = format.label ?: stringResource(R.string.player_track_number, position + 1)
        TrackDetails(
            language = language?.getDisplayLanguage(locale)?.capitalized(locale)?.ifBlank { null } ?: fallback,
            languageAndRegion = language?.getDisplayName(locale)?.capitalized(locale)?.ifBlank { null } ?: fallback,
            extra = listOfNotNull(format.label?.takeIf { language != null && !isOriginal }, channels),
            original = original.takeIf { isOriginal },
        )
    }
    // From shortest to longest; each option takes the first that no other option shares.
    val levels = listOf(
        details.map { listOfNotNull(it.language, it.original).joinToString(" · ") },
        details.map { listOfNotNull(it.languageAndRegion, it.original).joinToString(" · ") },
        details.map { (listOfNotNull(it.languageAndRegion, it.original) + it.extra).joinToString(" · ") },
    )
    return details.indices.map { position ->
        val names = levels.firstOrNull { names -> names.count { it == names[position] } == 1 } ?: levels.last()
        names[position]
    }
}

/** The parts a track's name is made of; see [soundLabels]. */
private class TrackDetails(
    val language: String,
    val languageAndRegion: String,
    val extra: List<String>,
    val original: String?,
)

private fun String.capitalized(locale: Locale) = replaceFirstChar { it.titlecase(locale) }
