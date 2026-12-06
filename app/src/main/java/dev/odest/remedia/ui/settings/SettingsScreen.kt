package dev.odest.remedia.ui.settings

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Subscriptions
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.odest.remedia.R

/** What the system file picker offers: Takeout's `subscriptions.csv`, or the zip it comes in. */
private val SubscriptionFileTypes = arrayOf(
    "text/csv",
    "text/comma-separated-values",
    "application/zip",
    "application/x-zip-compressed",
)

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SettingsScreen(
    contentPadding: PaddingValues,
    viewModel: SettingsViewModel = viewModel(),
) {
    val count by viewModel.subscriptionCount.collectAsStateWithLifecycle()
    val importState by viewModel.importState.collectAsStateWithLifecycle()
    val importing = importState == ImportState.IMPORTING

    val pickFile = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let(viewModel::importSubscriptions)
    }

    Column(
        verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(contentPadding)
            .padding(16.dp),
    ) {
        SegmentedListItem(
            onClick = { pickFile.launch(SubscriptionFileTypes) },
            enabled = !importing,
            shapes = ListItemDefaults.segmentedShapes(0, 1),
            colors = ListItemDefaults.segmentedColors(),
            leadingContent = { Icon(Icons.Outlined.Subscriptions, contentDescription = null) },
            trailingContent = if (importing) {
                { LoadingIndicator() }
            } else {
                null
            },
            supportingContent = {
                when {
                    importing -> Text(stringResource(R.string.settings_subscriptions_importing))
                    importState == ImportState.FAILED -> Text(
                        stringResource(R.string.settings_subscriptions_failed),
                        color = MaterialTheme.colorScheme.error,
                    )
                    else -> count?.let { channels ->
                        Text(
                            if (channels == 0) {
                                stringResource(R.string.settings_subscriptions_none)
                            } else {
                                pluralStringResource(R.plurals.settings_subscriptions_count, channels, channels)
                            },
                        )
                    }
                }
            },
        ) {
            Text(stringResource(R.string.settings_import_subscriptions))
        }
    }
}
