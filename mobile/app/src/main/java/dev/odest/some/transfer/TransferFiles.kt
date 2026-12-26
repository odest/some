package dev.odest.some.transfer

import android.content.ClipData
import android.content.ContentResolver
import android.content.Context
import android.database.Cursor
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.os.StatFs
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.OpenableColumns
import android.provider.Settings
import android.util.Log
import android.webkit.MimeTypeMap
import dev.odest.some.R
import dev.odest.some.download.SharedFolder
import dev.odest.some.download.fileName
import java.io.File
import java.io.IOException
import java.util.Locale
import java.util.concurrent.atomic.AtomicLong

/** What is picked to be sent. */
internal sealed class Picked {
    /** Tells it from everything else that is picked, also from what is just the same. */
    val id: Long = last.incrementAndGet()

    /** What it is called in a list. */
    abstract val title: String

    /** In bytes. */
    abstract val size: Long

    private companion object {
        val last = AtomicLong()
    }
}

internal class PickedFile(
    val uri: Uri,
    /** What the other side calls it, with `/` between the folders it is in, if one was picked. */
    val name: String,
    override val size: Long,
    /** In milliseconds since 1970, if its app says so. */
    val modified: Long?,
) : Picked() {
    override val title: String get() = name.substringAfterLast('/')
}

internal class PickedText(val text: String) : Picked() {
    override val title: String = beginning(text)
    override val size: Long = text.encodeToByteArray().size.toLong()
}

/** How much of a text stands for it. */
private const val TITLE_LENGTH = 40

/** How [text] begins, in quotation marks. */
internal fun beginning(text: String): String {
    val all = text.trim()
    val shown = all.lineSequence().first().take(TITLE_LENGTH)
    return if (shown.length == all.length) "“$shown”" else "“$shown…”"
}

/** What was found where something was picked. */
internal class Found(
    val picked: List<Picked>,
    /** Whether some of what is there can't be read. */
    val misses: Boolean = false,
)

private fun <T> Cursor.value(column: String, read: Cursor.(Int) -> T): T? =
    getColumnIndex(column).takeIf { it >= 0 && !isNull(it) }?.let { read(it) }

/** The files at [uris]. */
internal fun ContentResolver.pickedFiles(uris: List<Uri>): Found {
    val files = uris.mapNotNull(::pickedFile)
    return Found(files, misses = files.size < uris.size)
}

/** What is known about the file at [uri], or null if it can't be read. It may have to be read once. */
internal fun ContentResolver.pickedFile(uri: Uri): PickedFile? = readable {
    // Every column is optional, so all of them are asked for.
    query(uri, null, null, null, null).use { cursor ->
        val about = cursor?.takeIf { it.moveToFirst() }
        PickedFile(
            uri = uri,
            name = about?.value(OpenableColumns.DISPLAY_NAME, Cursor::getString) ?: uri.lastPathSegment?.substringAfterLast('/') ?: "file",
            size = about.sizeOr { sizeOf(uri) },
            modified = about?.value(Document.COLUMN_LAST_MODIFIED, Cursor::getLong)?.takeIf { it > 0 },
        )
    }
}

/** The size the app that has the file says, which can be 0 while it doesn't know. */
private inline fun Cursor?.sizeOr(measured: () -> Long): Long =
    this?.value(OpenableColumns.SIZE, Cursor::getLong)?.takeIf { it > 0 } ?: measured()

/** What [read] gives, or null whatever the app that has the file throws. */
private inline fun <T> readable(read: () -> T): T? = try {
    read()
} catch (e: Exception) {
    Log.w("Some", "Something that was picked can't be read", e)
    null
}

/** All files in the folder that was picked as [tree], and in those within it. */
internal fun ContentResolver.filesIn(tree: Uri): Found {
    val files = mutableListOf<PickedFile>()
    var misses = false

    fun look(folder: String, name: String) {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, folder)
        val folders = mutableListOf<Pair<String, String>>()
        val seen = readable {
            query(children, null, null, null, null)?.use { cursor ->
                while (cursor.moveToNext()) {
                    val id = cursor.value(Document.COLUMN_DOCUMENT_ID, Cursor::getString) ?: continue
                    val path = "$name/${cursor.value(Document.COLUMN_DISPLAY_NAME, Cursor::getString) ?: "file"}"
                    if (cursor.value(Document.COLUMN_MIME_TYPE, Cursor::getString) == Document.MIME_TYPE_DIR) {
                        folders += id to path
                        continue
                    }
                    val uri = DocumentsContract.buildDocumentUriUsingTree(tree, id)
                    val size = readable { cursor.sizeOr { sizeOf(uri) } }
                    if (size == null) {
                        misses = true
                        continue
                    }
                    val modified = cursor.value(Document.COLUMN_LAST_MODIFIED, Cursor::getLong)?.takeIf { it > 0 }
                    files += PickedFile(uri, path, size, modified)
                }
            }
        }
        if (seen == null) misses = true
        folders.forEach { (id, path) -> look(id, path) }
    }

    val root = DocumentsContract.getTreeDocumentId(tree)
    val name = readable {
        query(DocumentsContract.buildDocumentUriUsingTree(tree, root), null, null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.value(Document.COLUMN_DISPLAY_NAME, Cursor::getString) else null
        }
    }
    look(root, name ?: root.substringAfterLast('/').substringAfterLast(':').ifEmpty { "folder" })
    return Found(files.sortedBy { it.name }, misses)
}

/** How many files were copied into the app since it started. */
private val copies = AtomicLong()

/**
 * What [clip] has: files, or else a text. Its files are kept as they are now, since the app can't
 * read them any longer once something else is copied.
 */
internal fun Context.pasted(clip: ClipData): Found {
    val items = List(clip.itemCount, clip::getItemAt)
    val uris = items.mapNotNull { it.uri }.filter { it.scheme == ContentResolver.SCHEME_CONTENT }
    if (uris.isNotEmpty()) {
        val files = uris.mapNotNull(::copied)
        return Found(files, misses = files.size < uris.size)
    }
    val text = items.mapNotNull { it.text ?: it.uri?.toString() }.joinToString("\n")
    return Found(if (text.isBlank()) emptyList() else listOf(PickedText(text)))
}

private fun Context.copied(uri: Uri): PickedFile? = readable {
    val number = copies.getAndIncrement()
    val all = File(cacheDir, "pasted")
    // Those of the last time are of no use anymore.
    if (number == 0L) all.deleteRecursively()
    val known = contentResolver.query(uri, null, null, null, null)?.use { cursor ->
        if (cursor.moveToFirst()) cursor.value(OpenableColumns.DISPLAY_NAME, Cursor::getString) else null
    }
    val ending = MimeTypeMap.getSingleton().getExtensionFromMimeType(contentResolver.getType(uri))
    val name = known ?: listOfNotNull(getString(R.string.transfer_copied_picture), ending).joinToString(".")
    // In a folder of its own, as others can be called the same.
    val file = File(File(all, "$number").apply { mkdirs() }, fileName(name))
    val from = contentResolver.openInputStream(uri) ?: throw IOException("$uri can't be opened")
    from.use { input -> file.outputStream().use(input::copyTo) }
    PickedFile(Uri.fromFile(file), file.name, file.length(), modified = null)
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

/** A file that came, which is called [name] unless that was taken, in the folder at [path] of the shared storage. */
internal class SavedFile(val uri: Uri, val name: String, val path: String)

/** How much room there is for received files, in bytes. */
internal fun freeSpace(): Long? = try {
    @Suppress("DEPRECATION") // Only asked how full it is, which needs no access to it.
    StatFs(Environment.getExternalStorageDirectory().path).availableBytes
} catch (_: IllegalArgumentException) {
    null
}

/** Who made this phone, which others see beside its name. */
internal val maker: String get() = Build.MANUFACTURER.replaceFirstChar { it.titlecase(Locale.ROOT) }

/** What the user calls this phone. */
internal fun deviceName(context: Context): String =
    Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() }
        ?: Build.MODEL
