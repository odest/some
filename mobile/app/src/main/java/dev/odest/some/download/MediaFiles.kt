package dev.odest.some.download

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import androidx.annotation.RequiresApi
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import java.io.IOException
import kotlin.coroutines.resume

/** The folders of the device that other apps find files in, too. */
internal enum class SharedFolder(val path: String) {
    MUSIC(Environment.DIRECTORY_MUSIC),
    MOVIES(Environment.DIRECTORY_MOVIES),
    DOWNLOADS(Environment.DIRECTORY_DOWNLOADS),
}

/** Where a download is saved, so the Library and other apps find it. */
internal enum class MediaKind(val folder: SharedFolder, val mimeType: String, val extension: String) {
    SONG(SharedFolder.MUSIC, "audio/mp4", "m4a"),
    VIDEO(SharedFolder.MOVIES, "video/mp4", "mp4"),
}

/** How long to wait for the media scanner. The file is there without it. */
private const val SCAN_TIMEOUT_MS = 5_000L

/** Characters file systems don't allow in names. */
private val UNSAFE_NAME = Regex("[\\\\/:*?\"<>|\\p{Cntrl}]")

/** [name] made safe to use as a file name. */
internal fun fileName(name: String): String = name.replace(UNSAFE_NAME, "_").trim().take(120).ifEmpty { "Some" }

/** Saves a new [kind] file named [name], without its ending, as [saveFile] does. */
internal suspend fun saveMedia(
    context: Context,
    kind: MediaKind,
    name: String,
    write: suspend (ParcelFileDescriptor) -> Unit,
) {
    saveFile(context, kind.folder, "$name.${kind.extension}", kind.mimeType, write = write)
}

/**
 * Saves a new file named [name] into the shared [folder], letting [write] fill it through a
 * readable and writable descriptor, which MP4 muxing needs. If [write] fails, the file is removed. A
 * file of that name stays, and the new one gets a number. With [within], it goes into that folder in
 * there, which is made if it isn't there.
 *
 * @return Where the file is in MediaStore, or null if it couldn't be found there.
 */
internal suspend fun saveFile(
    context: Context,
    folder: SharedFolder,
    name: String,
    mimeType: String,
    within: String? = null,
    write: suspend (ParcelFileDescriptor) -> Unit,
): Uri? {
    val path = listOfNotNull(folder.path, within).joinToString("/")
    return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        saveToMediaStore(context, folder, path, name, mimeType, write)
    } else {
        saveToFolder(context, path, name, mimeType, write)
    }
}

/**
 * Adds the file through MediaStore, which needs no permission since Android 10, and keeps it
 * hidden from other apps until it is complete.
 */
@RequiresApi(Build.VERSION_CODES.Q)
private suspend fun saveToMediaStore(
    context: Context,
    folder: SharedFolder,
    path: String,
    name: String,
    mimeType: String,
    write: suspend (ParcelFileDescriptor) -> Unit,
): Uri {
    val resolver = context.contentResolver
    val collection = when (folder) {
        SharedFolder.MUSIC -> MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        SharedFolder.MOVIES -> MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        SharedFolder.DOWNLOADS -> MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    }
    val values = ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, name)
        put(MediaStore.MediaColumns.MIME_TYPE, mimeType)
        put(MediaStore.MediaColumns.RELATIVE_PATH, path)
        put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val uri = resolver.insert(collection, values) ?: throw IOException("MediaStore didn't add $name")
    try {
        val descriptor = resolver.openFileDescriptor(uri, "rw") ?: throw IOException("Can't write $uri")
        descriptor.use { write(it) }
        resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
    } catch (e: Throwable) {
        resolver.delete(uri, null, null)
        throw e
    }
    return uri
}

/** Writes the file into the shared folder at [path] directly, then has the media scanner add it. */
@Suppress("DEPRECATION")
private suspend fun saveToFolder(
    context: Context,
    path: String,
    name: String,
    mimeType: String,
    write: suspend (ParcelFileDescriptor) -> Unit,
): Uri? {
    val directory = Environment.getExternalStoragePublicDirectory(path)
    if (!directory.isDirectory && !directory.mkdirs()) throw IOException("Can't create $directory")
    // Keeps an earlier file of the same name, as MediaStore does.
    val file = numberedNames(name).map { File(directory, it) }.first { !it.exists() }
    try {
        ParcelFileDescriptor.open(
            file,
            ParcelFileDescriptor.MODE_READ_WRITE or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE,
        ).use { write(it) }
    } catch (e: Throwable) {
        file.delete()
        throw e
    }
    return scan(context, file.path, mimeType)
}

/** Has the media scanner read the file at [path], and says where it is in MediaStore from then on. */
internal suspend fun scan(context: Context, path: String, mimeType: String?): Uri? = withTimeoutOrNull(SCAN_TIMEOUT_MS) {
    suspendCancellableCoroutine { continuation ->
        MediaScannerConnection.scanFile(context, arrayOf(path), arrayOf(mimeType)) { _, uri ->
            if (continuation.isActive) continuation.resume(uri)
        }
    }
}

/** [name], then "[name] (2)" and so on, with the number before its ending. */
internal fun numberedNames(name: String): Sequence<String> {
    val stem = name.substringBeforeLast('.').ifEmpty { name }
    val ending = name.removePrefix(stem)
    return generateSequence(1) { it + 1 }.map { if (it == 1) name else "$stem ($it)$ending" }
}
