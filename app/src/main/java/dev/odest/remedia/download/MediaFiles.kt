package dev.odest.remedia.download

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import androidx.annotation.RequiresApi
import java.io.File
import java.io.IOException

/** Where a download is saved, so the Library and other apps find it. */
internal enum class MediaKind(val folder: String, val mimeType: String, val extension: String) {
    SONG(Environment.DIRECTORY_MUSIC, "audio/mp4", "m4a"),
    VIDEO(Environment.DIRECTORY_MOVIES, "video/mp4", "mp4"),
}

/** Characters file systems don't allow in names. */
private val UNSAFE_NAME = Regex("[\\\\/:*?\"<>|\\p{Cntrl}]")

/** [name] made safe to use as a file name. */
internal fun fileName(name: String): String = name.replace(UNSAFE_NAME, "_").trim().take(120).ifEmpty { "Remedia" }

/**
 * Saves a new [kind] file named [name] into its shared folder, letting [write] fill it through a
 * readable and writable descriptor, which MP4 muxing needs. If [write] fails, the file is removed.
 */
internal suspend fun saveMedia(
    context: Context,
    kind: MediaKind,
    name: String,
    write: suspend (ParcelFileDescriptor) -> Unit,
) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        saveToMediaStore(context, kind, name, write)
    } else {
        saveToFolder(context, kind, name, write)
    }
}

/**
 * Adds the file through MediaStore, which needs no permission since Android 10, and keeps it
 * hidden from other apps until it is complete.
 */
@RequiresApi(Build.VERSION_CODES.Q)
private suspend fun saveToMediaStore(
    context: Context,
    kind: MediaKind,
    name: String,
    write: suspend (ParcelFileDescriptor) -> Unit,
) {
    val resolver = context.contentResolver
    val collection = when (kind) {
        MediaKind.SONG -> MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        MediaKind.VIDEO -> MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    }
    val values = ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, "$name.${kind.extension}")
        put(MediaStore.MediaColumns.MIME_TYPE, kind.mimeType)
        put(MediaStore.MediaColumns.RELATIVE_PATH, kind.folder)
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
}

/** Writes the file into the shared folder directly, then has the media scanner add it. */
@Suppress("DEPRECATION")
private suspend fun saveToFolder(
    context: Context,
    kind: MediaKind,
    name: String,
    write: suspend (ParcelFileDescriptor) -> Unit,
) {
    val folder = Environment.getExternalStoragePublicDirectory(kind.folder)
    if (!folder.isDirectory && !folder.mkdirs()) throw IOException("Can't create $folder")
    // Keeps an earlier download of the same name, as MediaStore does.
    val file = generateSequence(1) { it + 1 }
        .map { File(folder, if (it == 1) "$name.${kind.extension}" else "$name ($it).${kind.extension}") }
        .first { !it.exists() }
    try {
        ParcelFileDescriptor.open(
            file,
            ParcelFileDescriptor.MODE_READ_WRITE or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE,
        ).use { write(it) }
    } catch (e: Throwable) {
        file.delete()
        throw e
    }
    MediaScannerConnection.scanFile(context, arrayOf(file.path), arrayOf(kind.mimeType), null)
}
