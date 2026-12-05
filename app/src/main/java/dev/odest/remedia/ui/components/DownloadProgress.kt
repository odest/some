package dev.odest.remedia.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.remedia.R
import dev.odest.remedia.download.Downloads
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

/**
 * How far the download under [key] has come, from 0 to 1, or null while it isn't downloading.
 * Each caller follows only its own download, so one download doesn't recompose every row.
 */
@Composable
fun downloadProgress(key: String?): Float? {
    val context = LocalContext.current
    val progress by remember(key) {
        Downloads.progress(context).map { key?.let(it::get) }.distinctUntilChanged()
    }.collectAsStateWithLifecycle(initialValue = null)
    return progress
}

/** A wavy ring filling up as something downloads, with the percentage inside. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun DownloadProgress(progress: Float, modifier: Modifier = Modifier, textColor: Color = MaterialTheme.colorScheme.primary) {
    // Moves smoothly between the steps the download reports.
    val shown by animateFloatAsState(progress, label = "download")
    Box(modifier, contentAlignment = Alignment.Center) {
        CircularWavyProgressIndicator(progress = { shown }, modifier = Modifier.fillMaxSize())
        Text(
            text = stringResource(R.string.download_percent, (shown * 100).toInt()),
            style = MaterialTheme.typography.labelMedium,
            color = textColor,
        )
    }
}
