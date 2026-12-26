package dev.odest.some.transfer

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.os.StatFs
import android.provider.DocumentsContract.Document
import android.provider.OpenableColumns
import android.provider.Settings
import android.util.Log
import android.webkit.MimeTypeMap
import dev.odest.some.download.SharedFolder
import java.io.File
import java.io.IOException

/** A file picked to be sent. */
internal data class PickedFile(
    val uri: Uri,
    val name: String,
    /** In bytes. */
    val size: Long,
    /** In milliseconds since 1970, if its app says so. */
    val modified: Long?,
)

/** What is known about the file at [uri], or null if it can't be read. It may have to be read once. */
internal fun ContentResolver.pickedFile(uri: Uri): PickedFile? = try {
    var name: String? = null
    var size: Long? = null
    var modified: Long? = null
    // Every column is optional, so all of them are asked for.
    query(uri, null, null, null, null)?.use { cursor ->
        if (cursor.moveToFirst()) {
            fun <T> read(column: String, value: (Int) -> T): T? =
                cursor.getColumnIndex(column).takeIf { it >= 0 && !cursor.isNull(it) }?.let(value)
            name = read(OpenableColumns.DISPLAY_NAME, cursor::getString)
            size = read(OpenableColumns.SIZE, cursor::getLong)
            modified = read(Document.COLUMN_LAST_MODIFIED, cursor::getLong)?.takeIf { it > 0 }
        }
    }
    PickedFile(
        uri = uri,
        name = name ?: uri.lastPathSegment?.substringAfterLast('/') ?: "file",
        // What an app says can be 0 while it doesn't know.
        size = size?.takeIf { it > 0 } ?: sizeOf(uri),
        modified = modified,
    )
} catch (e: Exception) {
    // Whatever the app that has it threw
    Log.w("Some", "A picked file can't be read", e)
    null
}

/** How much there is to read at [uri], for the other side has to know it before the first byte. */
private fun ContentResolver.sizeOf(uri: Uri): Long {
    val descriptor = openFileDescriptor(uri, "r") ?: throw IOException("$uri can't be opened")
    descriptor.statSize.takeIf { it >= 0 }?.let {
        descriptor.close()
        return it
    }
    // It comes from elsewhere, such as an online storage, as it is read.
    return ParcelFileDescriptor.AutoCloseInputStream(descriptor).use { input ->
        val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
        var size = 0L
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            size += read
        }
        size
    }
}

/** What kind of file one named [name] is, as far as its ending says. */
internal fun mimeType(name: String): String =
    MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
        ?: "application/octet-stream"

/** Where a received file of [mimeType] goes: music and videos where downloads do, for the Library to show them. */
internal fun sharedFolder(mimeType: String): SharedFolder = when {
    // Lists of songs, which are texts.
    mimeType.endsWith("mpegurl") || mimeType.endsWith("scpls") -> SharedFolder.DOWNLOADS
    mimeType.startsWith("audio/") -> SharedFolder.MUSIC
    mimeType.startsWith("video/") -> SharedFolder.MOVIES
    else -> SharedFolder.DOWNLOADS
}

/**
 * The folders that came with one transfer, by what they are called there. Each is put in a new one
 * in [downloads], so that nothing gets mixed up with what is in a folder of that name already.
 */
internal class ReceivedFolders(private val downloads: File) {

    private val made = HashMap<String, String>()

    /** What the folder is called here in which the files are that came in one called [name]. */
    @Synchronized
    fun nameOf(name: String): String = made.getOrPut(name) {
        val names = generateSequence(1) { it + 1 }.map { if (it == 1) name else "$name ($it)" }
        names.first { !File(downloads, it).exists() }
    }
}

/** How much room there is for received files, in bytes. */
internal fun freeSpace(): Long? = try {
    @Suppress("DEPRECATION") // Only asked how full it is, which needs no access to it.
    StatFs(Environment.getExternalStorageDirectory().path).availableBytes
} catch (_: IllegalArgumentException) {
    null
}

/** What the user calls this phone. */
internal fun deviceName(context: Context): String =
    Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() }
        ?: Build.MODEL
