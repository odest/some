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
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.core.content.ContextCompat
import dev.odest.some.R
import dev.odest.some.download.Downloads
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A file of the device's media, by its MediaStore URI, and the name it is shown by. */
internal class MediaFile(val uri: Uri, val title: String)

/**
 * Deletes a file of the device's media once the user agrees, as [rememberMediaFilesDelete] does
 * for several.
 *
 * @param onDeleted Called once the file is gone, so the list can load again.
 */
@Composable
fun rememberMediaDelete(onDeleted: () -> Unit): (uri: Uri, title: String) -> Unit {
    val currentOnDeleted by rememberUpdatedState(onDeleted)
    val delete = rememberMediaFilesDelete(onDeleted = { currentOnDeleted() })
    return { uri, title -> delete(listOf(MediaFile(uri, title))) }
}

/**
 * Deletes files of the device's media once the user agrees, all of them with one question. The
 * files the app saved, such as its downloads, are asked about in the app's own dialog. Once any
 * file is one it doesn't own, such as one saved by another app or by the app before it was
 * installed again, the system alone asks about them all from Android 11 on, since it asks anyway;
 * Android 10 asks once more for each such file after the app's dialog, and before Android 10
 * deleting needs the storage permission. The dialog stays in the composition it is called from,
 * so call it from the screen, not from the menu or toolbar that closes.
 *
 * @param onDeleted Called with the files that are gone, so the list can load again and forget them.
 */
@Composable
internal fun rememberMediaFilesDelete(onDeleted: (List<Uri>) -> Unit): (List<MediaFile>) -> Unit {
    val context = LocalContext.current
    val resources = LocalResources.current
    val scope = rememberCoroutineScope()
    val currentOnDeleted by rememberUpdatedState(onDeleted)
    // Asked about in the app's own dialog.
    var confirming by remember { mutableStateOf<List<MediaFile>?>(null) }
    // Waiting on the system's dialog or the storage permission: the files still to delete.
    var waiting by remember { mutableStateOf<List<MediaFile>?>(null) }

    val failed = { files: List<MediaFile> ->
        val message = files.singleOrNull()?.let { resources.getString(R.string.library_delete_failed, it.title) }
            ?: resources.getQuantityString(R.plurals.library_delete_files_failed, files.size, files.size)
        Toast.makeText(context, message, Toast.LENGTH_SHORT).show()
    }
    lateinit var delete: (List<MediaFile>) -> Unit
    lateinit var askSystem: (List<MediaFile>, IntentSender) -> Unit
    val systemDialog = rememberLauncherForActivityResult(StartIntentSenderForResult()) { result ->
        val files = waiting ?: return@rememberLauncherForActivityResult
        waiting = null
        when {
            result.resultCode != Activity.RESULT_OK -> Unit
            // The system deleted them.
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> currentOnDeleted(files.map { it.uri })
            // Android 10 let the app at another app's file, the first of the rest.
            else -> delete(files)
        }
    }
    val storagePermission = rememberLauncherForActivityResult(RequestPermission()) { granted ->
        val files = waiting ?: return@rememberLauncherForActivityResult
        waiting = null
        if (granted) delete(files) else failed(files)
    }
    delete = { files ->
        scope.launch {
            val gone = mutableListOf<Uri>()
            val notDeleted = mutableListOf<MediaFile>()
            for ((index, file) in files.withIndex()) {
                try {
                    val rows = withContext(Dispatchers.IO) { context.contentResolver.delete(file.uri, null, null) }
                    if (rows > 0) gone += file.uri else notDeleted += file
                } catch (e: SecurityException) {
                    // Another app's file: the system asks before letting the app at it, and at the
                    // rest of the files too from Android 11 on.
                    val rest = files.drop(index)
                    val request = when {
                        Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                            MediaStore.createDeleteRequest(context.contentResolver, rest.map { it.uri })
                        Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && e is RecoverableSecurityException ->
                            e.userAction.actionIntent
                        else -> null
                    }
                    if (request != null) {
                        if (gone.isNotEmpty()) currentOnDeleted(gone.toList())
                        if (notDeleted.isNotEmpty()) failed(notDeleted)
                        askSystem(rest, request.intentSender)
                        return@launch
                    }
                    notDeleted += file
                }
            }
            if (gone.isNotEmpty()) currentOnDeleted(gone.toList())
            if (notDeleted.isNotEmpty()) failed(notDeleted)
        }
    }
    askSystem = { files, sender ->
        waiting = files
        systemDialog.launch(IntentSenderRequest.Builder(sender).build())
    }

    confirming?.let { files ->
        val single = files.singleOrNull()
        AlertDialog(
            onDismissRequest = { confirming = null },
            title = {
                Text(
                    if (single != null) stringResource(R.string.library_delete_title, single.title)
                    else pluralStringResource(R.plurals.library_delete_files_title, files.size, files.size),
                )
            },
            text = {
                Text(stringResource(if (single != null) R.string.library_delete_message else R.string.library_delete_files_message))
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirming = null
                        val permission = Downloads.storagePermission
                        if (permission != null &&
                            ContextCompat.checkSelfPermission(context, permission) != PackageManager.PERMISSION_GRANTED
                        ) {
                            waiting = files
                            storagePermission.launch(permission)
                        } else {
                            delete(files)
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

    return request@{ files ->
        if (files.isEmpty()) return@request
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            scope.launch {
                // The system's own dialog is the only one, rather than one after the other.
                val owned = withContext(Dispatchers.IO) { files.all { context.ownsMedia(it.uri) } }
                if (owned) {
                    confirming = files
                } else {
                    askSystem(files, MediaStore.createDeleteRequest(context.contentResolver, files.map { it.uri }).intentSender)
                }
            }
        } else {
            confirming = files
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
