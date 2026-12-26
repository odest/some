package dev.odest.some.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.OpenInNew
import androidx.compose.material.icons.outlined.BugReport
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Code
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.NewReleases
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.settings.NewVersion
import dev.odest.some.ui.components.IconButtonEdgeInset
import dev.odest.some.ui.components.IconRowHorizontalPadding
import dev.odest.some.ui.components.IconRowVerticalPadding
import dev.odest.some.ui.components.RowLeadingGap
import dev.odest.some.ui.components.segmentedShape

private const val GITHUB = "https://github.com/opensome/some"
private const val WEBSITE = "https://some.odest.dev"
private const val REPORTS = "https://github.com/opensome/some/issues/new"

/** The sign of a row that leaves the app. */
private val LeadsOutIconSize = 20.dp

/** Opens [address] in the browser. There may be none. */
internal fun UriHandler.open(address: String) {
    runCatching { openUri(address) }
}

/** Tells of the new [version] on top of the settings, until the user closes it. */
@Composable
internal fun UpdateCard(version: NewVersion, onClose: () -> Unit) {
    val links = LocalUriHandler.current
    Surface(
        onClick = { links.open(version.page) },
        shape = segmentedShape(0, 1),
        color = MaterialTheme.colorScheme.secondaryContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(
                start = IconRowHorizontalPadding,
                end = IconButtonEdgeInset,
                top = IconRowVerticalPadding,
                bottom = IconRowVerticalPadding,
            ),
        ) {
            Icon(Icons.Outlined.NewReleases, contentDescription = null)
            Spacer(Modifier.width(RowLeadingGap))
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.update_title, version.name), style = MaterialTheme.typography.titleMedium)
                Text(stringResource(R.string.update_open), style = MaterialTheme.typography.bodyMedium)
            }
            // On a container of its own colour a tonal one wouldn't be seen.
            IconButton(onClick = onClose) {
                Icon(Icons.Outlined.Close, contentDescription = stringResource(R.string.close))
            }
        }
    }
}

/** The version, whether there is a newer one, and where to find out more. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun AboutSection(viewModel: SettingsViewModel) {
    val known by viewModel.knownUpdates.collectAsStateWithLifecycle()
    val look by viewModel.updateLook.collectAsStateWithLifecycle()
    val announces = viewModel.announcesUpdates.collectAsStateWithLifecycle().value ?: true
    val links = LocalUriHandler.current
    val looking = look == UpdateLookState.LOOKING
    val found = known?.found
    // The app may have found one by itself since.
    val failed = look == UpdateLookState.FAILED && found == null

    SettingsSection(R.string.settings_section_about) {
        SettingsItem(
            icon = Icons.Outlined.Info,
            title = stringResource(R.string.about_version, viewModel.version),
            summary = when {
                looking -> stringResource(R.string.update_checking)
                failed -> stringResource(R.string.update_failed)
                found != null -> stringResource(R.string.update_available, found.name)
                known?.isFresh() == true -> stringResource(R.string.update_none)
                else -> null
            },
            summaryColor = if (failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
            index = 0,
            count = 5,
            onClick = null,
            trailing = {
                FilledTonalButton(
                    onClick = { if (found != null) links.open(found.page) else viewModel.lookForUpdate() },
                    shapes = ButtonDefaults.shapes(),
                    enabled = !looking,
                    modifier = Modifier.padding(start = RowLeadingGap),
                ) {
                    Text(stringResource(if (found != null) R.string.update_open else R.string.update_check))
                }
            },
        )
        SettingsItem(
            icon = Icons.Outlined.Notifications,
            title = stringResource(R.string.settings_update_news),
            summary = stringResource(R.string.settings_update_news_summary),
            index = 1,
            count = 5,
            onClick = { viewModel.setAnnouncesUpdates(!announces) },
            trailing = { SettingsSwitch(announces) },
        )
        val leadsOut = @Composable {
            Icon(
                Icons.AutoMirrored.Outlined.OpenInNew,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = RowLeadingGap).size(LeadsOutIconSize),
            )
        }
        SettingsItem(
            icon = Icons.Outlined.Code,
            title = stringResource(R.string.about_github),
            summary = null,
            index = 2,
            count = 5,
            onClick = { links.open(GITHUB) },
            trailing = leadsOut,
        )
        SettingsItem(
            icon = Icons.Outlined.Public,
            title = stringResource(R.string.about_website),
            summary = null,
            index = 3,
            count = 5,
            onClick = { links.open(WEBSITE) },
            trailing = leadsOut,
        )
        SettingsItem(
            icon = Icons.Outlined.BugReport,
            title = stringResource(R.string.about_report),
            summary = null,
            index = 4,
            count = 5,
            onClick = { links.open(REPORTS) },
            trailing = leadsOut,
        )
    }
}
