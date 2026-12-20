package dev.odest.some.ui.library

import android.app.Activity
import android.app.RecoverableSecurityException
import android.content.Context
import android.content.IntentSender
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.util.Log
import androidx.annotation.RequiresApi
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.activity.result.contract.ActivityResultContracts.StartIntentSenderForResult
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.core.content.ContextCompat
import dev.odest.some.R
import dev.odest.some.download.Downloads
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A file of the device's media, by its MediaStore URI, and the name it is shown by. */
private class MediaFile(val uri: Uri, val title: String)

/**
 * Deletes a file of the device's media once the user agrees. The files the app saved, such as its
 * downloads, are asked about in the app's own dialog. A file it doesn't own, such as one saved by
 * another app or by the app before it was installed again, is asked about by the system alone
 * from Android 11 on, since it asks anyway; Android 10 asks once more after the app's dialog, and
 * before Android 10 deleting needs the storage permission. The dialog stays in the composition it is called from, so call it from the screen,
 * not from the menu that closes.
 *
 * @param onDeleted Called once a file is gone, so the list can load again.
 */
@Composable
fun rememberMediaDelete(onDeleted: () -> Unit): (uri: Uri, title: String) -> Unit {
    val context = LocalContext.current
    val resources = LocalResources.current
    val scope = rememberCoroutineScope()
    val currentOnDeleted by rememberUpdatedState(onDeleted)
    // Asked about in the app's own dialog.
    var confirming by remember { mutableStateOf<MediaFile?>(null) }
    // Waiting on the system's dialog or the storage permission.
    var waiting by remember { mutableStateOf<MediaFile?>(null) }

    val failed = { file: MediaFile ->
        Toast.makeText(context, resources.getString(R.string.library_delete_failed, file.title), Toast.LENGTH_SHORT).show()
    }
    lateinit var delete: (MediaFile) -> Unit
    lateinit var askSystem: (MediaFile, IntentSender) -> Unit
    val systemDialog = rememberLauncherForActivityResult(StartIntentSenderForResult()) { result ->
        val file = waiting ?: return@rememberLauncherForActivityResult
        waiting = null
        when {
            result.resultCode != Activity.RESULT_OK -> Unit
            // The system deleted it.
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> currentOnDeleted()
            // Android 10 let the app at another app's file.
            else -> delete(file)
        }
    }
    val storagePermission = rememberLauncherForActivityResult(RequestPermission()) { granted ->
        val file = waiting ?: return@rememberLauncherForActivityResult
        waiting = null
        if (granted) delete(file) else failed(file)
    }
    delete = { file ->
        scope.launch {
            try {
                val rows = withContext(Dispatchers.IO) { context.contentResolver.delete(file.uri, null, null) }
                if (rows > 0) currentOnDeleted() else failed(file)
            } catch (e: SecurityException) {
                // Another app's file: the system asks before letting the app at it.
                val request = when {
                    Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                        MediaStore.createDeleteRequest(context.contentResolver, listOf(file.uri))
                    Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && e is RecoverableSecurityException ->
                        e.userAction.actionIntent
                    else -> null
                }
                if (request != null) askSystem(file, request.intentSender) else failed(file)
            }
        }
    }
    askSystem = { file, sender ->
        waiting = file
        systemDialog.launch(IntentSenderRequest.Builder(sender).build())
    }

    confirming?.let { file ->
        AlertDialog(
            onDismissRequest = { confirming = null },
            title = { Text(stringResource(R.string.library_delete_title, file.title)) },
            text = { Text(stringResource(R.string.library_delete_message)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirming = null
                        val permission = Downloads.storagePermission
                        if (permission != null &&
                            ContextCompat.checkSelfPermission(context, permission) != PackageManager.PERMISSION_GRANTED
                        ) {
                            waiting = file
                            storagePermission.launch(permission)
                        } else {
                            delete(file)
                        }
                    },
                ) {
                    Text(stringResource(R.string.library_delete))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirming = null }) {
                    Text(stringResource(R.string.library_delete_cancel))
                }
            },
        )
    }

    return { uri, title ->
        val file = MediaFile(uri, title)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            scope.launch {
                // The system's own dialog is the only one, rather than one after the other.
                val owned = withContext(Dispatchers.IO) { context.ownsMedia(uri) }
                if (owned) {
                    confirming = file
                } else {
                    askSystem(file, MediaStore.createDeleteRequest(context.contentResolver, listOf(uri)).intentSender)
                }
            }
        } else {
            confirming = file
        }
    }
}

/**
 * Whether the app saved the media file at [uri], so it may delete it without the system asking.
 * A file it can't read the owner of counts as its own; deleting it falls back on the system's dialog.
 */
@RequiresApi(Build.VERSION_CODES.Q)
private fun Context.ownsMedia(uri: Uri): Boolean = try {
    contentResolver.query(uri, arrayOf(MediaStore.MediaColumns.OWNER_PACKAGE_NAME), null, null, null)?.use { cursor ->
        !cursor.moveToFirst() || cursor.getString(0) == packageName
    } ?: true
} catch (e: Exception) {
    Log.w(TAG, "Couldn't read who owns $uri", e)
    true
}

private const val TAG = "MediaDelete"
