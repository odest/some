package dev.odest.remedia.ui.components

import android.content.Context
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import dev.odest.remedia.download.Downloads

/**
 * Starts downloads once the permissions they use are settled: saving needs storage before
 * Android 10, and notifications are asked for but not needed. [onFinished] runs once the download
 * has started, or was refused, so a menu stays until the permission dialog is answered.
 */
@Composable
fun rememberDownloadRequest(onFinished: () -> Unit): (download: () -> Unit) -> Unit {
    val context = LocalContext.current
    var pending by remember { mutableStateOf<(() -> Unit)?>(null) }
    val permissions = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { results ->
        val download = pending
        pending = null
        if (Downloads.storagePermission.let { it == null || results[it] == true || context.isGranted(it) }) {
            download?.invoke()
        }
        onFinished()
    }
    return { download ->
        val missing = listOfNotNull(Downloads.storagePermission, Downloads.notificationPermission)
            .filterNot(context::isGranted)
        if (missing.isEmpty()) {
            download()
            onFinished()
        } else {
            pending = download
            permissions.launch(missing.toTypedArray())
        }
    }
}

private fun Context.isGranted(permission: String) =
    ContextCompat.checkSelfPermission(this, permission) == PackageManager.PERMISSION_GRANTED
