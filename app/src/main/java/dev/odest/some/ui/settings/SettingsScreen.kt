package dev.odest.some.ui.settings

import android.os.Build
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.RequiresApi
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.CleaningServices
import androidx.compose.material.icons.outlined.Contrast
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.FastForward
import androidx.compose.material.icons.outlined.FileUpload
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.HighQuality
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Subscriptions
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.some.R
import dev.odest.some.settings.AppLanguage
import dev.odest.some.settings.DefaultVideoQuality
import dev.odest.some.settings.ThemeMode
import dev.odest.some.settings.nativeName
import dev.odest.some.ui.components.ConfirmDialog
import dev.odest.some.ui.components.ListMaxWidth
import dev.odest.some.ui.components.ScrollToTopOnReselect
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.ui.components.segmentedShape
import java.util.Locale

/** What Takeout's `subscriptions.csv`, or the zip it comes in, can be reported as. */
private val SubscriptionFileTypes = arrayOf(
    "text/csv",
    "text/comma-separated-values",
    "application/zip",
    "application/x-zip-compressed",
)

/** The name the exported subscriptions are offered under, as Takeout names them. */
private const val EXPORT_FILE_NAME = "subscriptions.csv"

/** The sheet or dialog open over the settings. */
private enum class SettingsDialog { LANGUAGE, VIDEO_QUALITY, REMOVE_SUBSCRIPTIONS, CLEAR_SEARCH_HISTORY, ASSISTANT_KEY, TURN_OFF_ASSISTANT }

/**
 * The settings, in groups of segmented list items under section headings. The ones changed most
 * come first and the ones that delete something come last in their group, each asking first.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SettingsScreen(
    contentPadding: PaddingValues,
    viewModel: SettingsViewModel = viewModel(),
) {
    val themeMode by viewModel.themeMode.collectAsStateWithLifecycle()
    val videoQuality by viewModel.videoQuality.collectAsStateWithLifecycle()
    val skipSponsors by viewModel.skipSponsors.collectAsStateWithLifecycle()
    val subscriptionCount by viewModel.subscriptionCount.collectAsStateWithLifecycle()
    val searchHistoryCount by viewModel.searchHistoryCount.collectAsStateWithLifecycle()
    val importState by viewModel.importState.collectAsStateWithLifecycle()
    val importing = importState == ImportState.IMPORTING
    val channels = subscriptionCount ?: 0
    val searches = searchHistoryCount ?: 0

    val context = LocalContext.current
    var dialog by rememberSaveable { mutableStateOf<SettingsDialog?>(null) }
    val assistantOn = viewModel.assistantOn.collectAsStateWithLifecycle().value ?: false
    val keyCheck by viewModel.keyCheck.collectAsStateWithLifecycle()

    val pickFile = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let(viewModel::importSubscriptions)
    }
    val exportFile = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        uri?.let(viewModel::exportSubscriptions)
    }
    LaunchedEffect(viewModel) {
        viewModel.exportResults.collect { exported ->
            val message = if (exported) R.string.settings_subscriptions_exported else R.string.settings_subscriptions_export_failed
            Toast.makeText(context, message, Toast.LENGTH_SHORT).show()
        }
    }

    val scrollState = rememberScrollState()
    ScrollToTopOnReselect(scrollState)
    // The whole window scrolls, even beside the groups, which stay at most ListMaxWidth wide in
    // the middle on a wide window.
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(scrollState)
            .padding(contentPadding)
            .padding(EdgePadding)
            .wrapContentWidth()
            .widthIn(max = ListMaxWidth),
    ) {
        SettingsSection(R.string.settings_section_appearance, isFirst = true) {
            // Before Android 13 the app can't have a language of its own.
            val count = if (AppLanguage.isSupported) 2 else 1
            ThemeItem(
                mode = themeMode,
                onSelect = viewModel::setThemeMode,
                shape = segmentedShape(0, count),
            )
            if (AppLanguage.isSupported) {
                // Read again when the language changes, which doesn't restart the screen.
                val language = remember(LocalConfiguration.current.locales) { AppLanguage.current(context) }
                SettingsItem(
                    icon = Icons.Outlined.Language,
                    title = stringResource(R.string.settings_language),
                    summary = language?.nativeName() ?: stringResource(R.string.settings_language_system),
                    index = 1,
                    count = count,
                    onClick = { dialog = SettingsDialog.LANGUAGE },
                )
            }
        }

        SettingsSection(R.string.settings_section_playback) {
            SettingsItem(
                icon = Icons.Outlined.HighQuality,
                title = stringResource(R.string.settings_video_quality),
                summary = videoQuality?.let { qualityLabel(it) },
                index = 0,
                count = 2,
                onClick = { dialog = SettingsDialog.VIDEO_QUALITY },
            )
            val skipping = skipSponsors ?: true
            SettingsItem(
                icon = Icons.Outlined.FastForward,
                title = stringResource(R.string.settings_sponsorblock),
                summary = stringResource(R.string.settings_sponsorblock_summary),
                index = 1,
                count = 2,
                // The whole row toggles; the switch only shows the state.
                onClick = { viewModel.setSkipSponsors(!skipping) },
                trailing = {
                    Switch(
                        checked = skipping,
                        onCheckedChange = null,
                        thumbContent = if (skipping) {
                            { Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(SwitchDefaults.IconSize)) }
                        } else {
                            null
                        },
                        modifier = Modifier.padding(start = IconGap),
                    )
                },
            )
        }

        SettingsSection(R.string.settings_section_subscriptions) {
            SettingsItem(
                icon = Icons.Outlined.Subscriptions,
                title = stringResource(R.string.settings_import_subscriptions),
                summary = when {
                    importing -> stringResource(R.string.settings_subscriptions_importing)
                    importState == ImportState.FAILED -> stringResource(R.string.settings_subscriptions_failed)
                    subscriptionCount == null -> null
                    channels == 0 -> stringResource(R.string.settings_subscriptions_none)
                    else -> pluralStringResource(R.plurals.settings_subscriptions_count, channels, channels)
                },
                summaryColor = if (!importing && importState == ImportState.FAILED) {
                    MaterialTheme.colorScheme.error
                } else {
                    Color.Unspecified
                },
                index = 0,
                count = 4,
                enabled = !importing,
                onClick = { pickFile.launch(SubscriptionFileTypes) },
                trailing = if (importing) {
                    { LoadingIndicator() }
                } else {
                    null
                },
            )
            SettingsItem(
                icon = Icons.Outlined.FileUpload,
                title = stringResource(R.string.settings_export_subscriptions),
                summary = stringResource(R.string.settings_export_subscriptions_summary),
                index = 1,
                count = 4,
                enabled = channels > 0 && !importing,
                onClick = { exportFile.launch(EXPORT_FILE_NAME) },
            )
            SettingsItem(
                icon = Icons.Outlined.CleaningServices,
                title = stringResource(R.string.settings_clear_feed),
                summary = stringResource(R.string.settings_clear_feed_summary),
                index = 2,
                count = 4,
                enabled = channels > 0 && !importing,
                onClick = {
                    viewModel.clearFeedCache()
                    Toast.makeText(context, R.string.settings_feed_cleared, Toast.LENGTH_SHORT).show()
                },
            )
            SettingsItem(
                icon = Icons.Outlined.Delete,
                title = stringResource(R.string.settings_remove_subscriptions),
                summary = stringResource(R.string.settings_remove_subscriptions_summary),
                index = 3,
                count = 4,
                enabled = channels > 0 && !importing,
                onClick = { dialog = SettingsDialog.REMOVE_SUBSCRIPTIONS },
            )
        }

        SettingsSection(R.string.settings_section_search) {
            SettingsItem(
                icon = Icons.Outlined.History,
                title = stringResource(R.string.settings_clear_search_history),
                summary = when {
                    searchHistoryCount == null -> null
                    searches == 0 -> stringResource(R.string.settings_search_history_none)
                    else -> pluralStringResource(R.plurals.settings_search_history_count, searches, searches)
                },
                index = 0,
                count = 1,
                enabled = searches > 0,
                onClick = { dialog = SettingsDialog.CLEAR_SEARCH_HISTORY },
            )
        }

        SettingsSection(R.string.settings_section_assistant) {
            SettingsItem(
                icon = Icons.Outlined.AutoAwesome,
                title = stringResource(R.string.settings_assistant),
                summary = stringResource(R.string.settings_assistant_summary),
                index = 0,
                count = 1,
                // Turning it on asks for the key first, and the switch turns on once the key works;
                // turning it off asks first, as the key is removed.
                onClick = {
                    dialog = if (assistantOn) SettingsDialog.TURN_OFF_ASSISTANT else SettingsDialog.ASSISTANT_KEY
                },
                trailing = {
                    Switch(
                        checked = assistantOn,
                        onCheckedChange = null,
                        thumbContent = if (assistantOn) {
                            { Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(SwitchDefaults.IconSize)) }
                        } else {
                            null
                        },
                        modifier = Modifier.padding(start = IconGap),
                    )
                },
            )
        }
    }

    val dismiss = { dialog = null }
    when (dialog) {
        SettingsDialog.LANGUAGE -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LanguageSheet(onDismiss = dismiss)
        }
        SettingsDialog.VIDEO_QUALITY -> ChoiceSheet(
            title = stringResource(R.string.settings_video_quality),
            options = DefaultVideoQuality.entries,
            selected = videoQuality,
            label = { qualityLabel(it) },
            onSelect = viewModel::setVideoQuality,
            onDismiss = dismiss,
        )
        SettingsDialog.REMOVE_SUBSCRIPTIONS -> ConfirmDialog(
            icon = Icons.Outlined.Delete,
            title = stringResource(R.string.settings_remove_subscriptions_title),
            message = pluralStringResource(R.plurals.settings_remove_subscriptions_message, channels, channels),
            confirmLabel = stringResource(R.string.settings_remove),
            onConfirm = viewModel::removeSubscriptions,
            onDismiss = dismiss,
        )
        SettingsDialog.CLEAR_SEARCH_HISTORY -> ConfirmDialog(
            icon = Icons.Outlined.History,
            title = stringResource(R.string.settings_clear_search_history_title),
            message = stringResource(R.string.settings_clear_search_history_message),
            confirmLabel = stringResource(R.string.settings_clear),
            onConfirm = viewModel::clearSearchHistory,
            onDismiss = dismiss,
        )
        SettingsDialog.ASSISTANT_KEY -> AssistantKeySheet(
            keyCheck = keyCheck,
            onTurnOn = viewModel::turnOnAssistant,
            onKeyEdited = {
                // Only an error goes away; a check under way can't be, as the field is read-only.
                if (keyCheck != KeyCheckState.CHECKING && keyCheck != KeyCheckState.SAVED) viewModel.resetKeyCheck()
            },
            onDismiss = {
                // Closing the sheet gives up on a check under way.
                viewModel.resetKeyCheck()
                dismiss()
            },
        )
        SettingsDialog.TURN_OFF_ASSISTANT -> ConfirmDialog(
            icon = Icons.Outlined.AutoAwesome,
            title = stringResource(R.string.settings_assistant_off_title),
            message = stringResource(R.string.settings_assistant_off_message),
            confirmLabel = stringResource(R.string.settings_assistant_turn_off),
            onConfirm = viewModel::turnOffAssistant,
            onDismiss = dismiss,
        )
        null -> Unit
    }
}

// The page's spacing, the same as the Music page's shelves: 16 dp from the screen's edges, 24 dp
// between groups, 2 dp between the rows of a group, and 48 dp tall headers.
private val EdgePadding = 16.dp
private val GroupGap = 24.dp
private val RowGap = 2.dp
private val HeaderHeight = 48.dp

/** A row's padding, as on the search history's rows, which also lead with an icon. */
private val RowHorizontalPadding = 16.dp
private val RowVerticalPadding = 12.dp

/** The space between a row's icon and its text. */
private val IconGap = 16.dp

/** How faded a disabled row's content is, Material's disabled content opacity. */
private const val DISABLED_ALPHA = 0.38f

/**
 * A group of [content]'s rows as a segmented group under its title, styled like the Music page's
 * shelf headers. Groups after the first sit [GroupGap] below the one before.
 */
@Composable
private fun SettingsSection(@StringRes title: Int, isFirst: Boolean = false, content: @Composable () -> Unit) {
    Column(Modifier.padding(top = if (isFirst) 0.dp else GroupGap)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(HeaderHeight),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                text = stringResource(title),
                style = MaterialTheme.typography.titleLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(RowGap)) {
            content()
        }
    }
}

/**
 * Row [index] of the [count] in its group, with an icon, a title, and the current value or a hint,
 * built like the app's other segmented rows.
 */
@Composable
private fun SettingsItem(
    icon: ImageVector,
    title: String,
    summary: String?,
    index: Int,
    count: Int,
    onClick: () -> Unit,
    enabled: Boolean = true,
    summaryColor: Color = MaterialTheme.colorScheme.onSurfaceVariant,
    trailing: (@Composable () -> Unit)? = null,
) {
    Surface(
        onClick = onClick,
        enabled = enabled,
        shape = segmentedShape(index, count),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .alpha(if (enabled) 1f else DISABLED_ALPHA)
                .padding(horizontal = RowHorizontalPadding, vertical = RowVerticalPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.width(IconGap))
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleMedium)
                summary?.let {
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = summaryColor)
                }
            }
            trailing?.invoke()
        }
    }
}

/**
 * The theme, picked with connected buttons right in the item, since its three choices fit in a
 * row and switching between them shows at once. The row itself takes no tap.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ThemeItem(mode: ThemeMode?, onSelect: (ThemeMode) -> Unit, shape: Shape) {
    Surface(shape = shape, color = MaterialTheme.colorScheme.surfaceContainer, modifier = Modifier.fillMaxWidth()) {
        Column(Modifier.padding(horizontal = RowHorizontalPadding, vertical = RowVerticalPadding)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.Contrast, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                Spacer(Modifier.width(IconGap))
                Text(stringResource(R.string.settings_theme), style = MaterialTheme.typography.titleMedium)
            }
            Spacer(Modifier.height(RowVerticalPadding))
            Row(
                horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
                modifier = Modifier.fillMaxWidth(),
            ) {
                ThemeMode.entries.forEachIndexed { index, option ->
                    ToggleButton(
                        checked = option == mode,
                        onCheckedChange = { onSelect(option) },
                        shapes = when (index) {
                            0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                            ThemeMode.entries.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                            else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                        },
                        // Three buttons share the row; the default padding left no room for "System".
                        contentPadding = PaddingValues(horizontal = 8.dp),
                        modifier = Modifier
                            .weight(1f)
                            .semantics { role = Role.RadioButton },
                    ) {
                        Text(stringResource(option.label), maxLines = 1)
                    }
                }
            }
        }
    }
}

@get:StringRes
private val ThemeMode.label: Int
    get() = when (this) {
        ThemeMode.SYSTEM -> R.string.settings_theme_system
        ThemeMode.LIGHT -> R.string.settings_theme_light
        ThemeMode.DARK -> R.string.settings_theme_dark
    }

/** "Auto, adapts to your connection", or a resolution such as "720p". */
@Composable
private fun qualityLabel(quality: DefaultVideoQuality): String =
    quality.resolution?.let { stringResource(R.string.player_quality_resolution, it) }
        ?: stringResource(R.string.settings_video_quality_auto)

/**
 * The device's language and the languages the app offers, each named in itself. Picking one
 * restarts the screen in it.
 */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
@Composable
private fun LanguageSheet(onDismiss: () -> Unit) {
    val context = LocalContext.current
    val languages = remember { listOf<Locale?>(null) + AppLanguage.available(context) }
    val current = remember(LocalConfiguration.current.locales) { AppLanguage.current(context) }
    ChoiceSheet(
        title = stringResource(R.string.settings_language),
        options = languages,
        selected = languages.firstOrNull { it?.toLanguageTag() == current?.toLanguageTag() },
        label = { it?.nativeName() ?: stringResource(R.string.settings_language_system) },
        onSelect = { AppLanguage.set(context, it) },
        onDismiss = onDismiss,
    )
}

/** A bottom sheet of [options] as radio choices; picking one closes it. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun <T> ChoiceSheet(
    title: String,
    options: List<T>,
    selected: T?,
    label: @Composable (T) -> String,
    onSelect: (T) -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberPanelSheetState()) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        )
        Column(
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            modifier = Modifier
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
        ) {
            options.forEachIndexed { index, option ->
                val isSelected = option == selected
                SegmentedListItem(
                    selected = isSelected,
                    onClick = {
                        onDismiss()
                        if (!isSelected) onSelect(option)
                    },
                    shapes = ListItemDefaults.segmentedShapes(index, options.size),
                    colors = ListItemDefaults.segmentedColors(),
                    leadingContent = { RadioButton(selected = isSelected, onClick = null) },
                ) {
                    Text(label(option))
                }
            }
        }
    }
}
