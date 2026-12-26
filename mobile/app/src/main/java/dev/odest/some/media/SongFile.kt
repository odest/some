package dev.odest.some.media

import android.app.RecoverableSecurityException
import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.content.IntentSender
import android.net.Uri
import android.os.Build
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.system.ErrnoException
import android.system.OsConstants
import android.util.Log
import androidx.core.net.toUri
import dev.odest.some.core.MediaException
import dev.odest.some.core.SongCover
import dev.odest.some.core.SongDetails
import dev.odest.some.core.correctSong
import dev.odest.some.core.songCover
import dev.odest.some.core.songDetails
import dev.odest.some.download.SharedFolder
import dev.odest.some.download.saveFile
import dev.odest.some.download.scan
import dev.odest.some.library.LocalMedia
import dev.odest.some.library.LocalSong
import dev.odest.some.transfer.mimeType
import dev.odest.some.transfer.pickedFile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.IOException
import java.nio.channels.FileChannel
import java.util.UUID

private const val TAG = "SongFile"

/**
 * A song of the user, with what it says about itself.
 *
 * @property name As the file is called.
 * @property mediaId The song in MediaStore, which the library, likes, playlists and the queue know it
 *   by, or null if it isn't there.
 * @property cover The picture in it.
 */
internal class SongFile(
    val uri: Uri,
    val name: String,
    val mediaId: Long?,
    val details: SongDetails,
    val cover: ByteArray?,
) {
    /** The song as lists of songs keep it. */
    val media: Uri? get() = mediaId?.let { ContentUris.withAppendedId(LocalMedia.audioCollection, it) }
}

/** What stands in the way of changing a file of another app. */
internal sealed interface Access {
    /** The file can be written at [uri]. */
    class Allowed(val uri: Uri) : Access

    /** The system asks the user first. */
    class Asks(val question: IntentSender) : Access

    data object Denied : Access
}

/**
 * Reads what the song at [uri] says.
 *
 * @throws MediaTroubleException if it can't be corrected.
 */
internal suspend fun readSong(context: Context, uri: Uri): SongFile = withContext(Dispatchers.IO) {
    val resolver = context.contentResolver
    val details = try {
        songDetails(resolver.descriptor(uri))
    } catch (e: MediaException) {
        throw e.trouble(uri)
    }
    SongFile(
        uri = uri,
        name = resolver.pickedFile(uri)?.name ?: uri.lastPathSegment.orEmpty(),
        mediaId = context.mediaIdOf(uri),
        details = details,
        cover = ifReadable { songCover(resolver.descriptor(uri)) },
    )
}

/** The song in MediaStore that is at [uri], which may come from the system's picker. */
private fun Context.mediaIdOf(uri: Uri): Long? = try {
    val media = when {
        uri.authority == MediaStore.AUTHORITY -> uri
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && DocumentsContract.isDocumentUri(this, uri) ->
            MediaStore.getMediaUri(this, uri)
        else -> null
    }
    media?.let(ContentUris::parseId)?.takeIf { it > 0 }
} catch (e: Exception) {
    // Most apps that have files know nothing of MediaStore.
    Log.i(TAG, "$uri isn't in MediaStore", e)
    null
}

/** Whether the app may write [song]. It has to be asked for right before [correct]. */
internal suspend fun accessTo(context: Context, song: SongFile): Access = withContext(Dispatchers.IO) {
    val resolver = context.contentResolver
    var refusal: SecurityException? = null
    for (uri in listOfNotNull(song.uri, song.media).distinct()) {
        try {
            resolver.openFileDescriptor(uri, "rw")?.use { return@withContext Access.Allowed(uri) }
        } catch (e: SecurityException) {
            refusal = e
        } catch (e: Exception) {
            // Whatever the app that has it threw
            Log.w(TAG, "$uri can't be written", e)
        }
    }
    val media = song.media
    val denied = refusal
    when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && denied != null && media != null ->
            Access.Asks(MediaStore.createWriteRequest(resolver, listOf(media)).intentSender)
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && denied is RecoverableSecurityException ->
            Access.Asks(denied.userAction.actionIntent.intentSender)
        else -> Access.Denied
    }
}

/**
 * Songs that are being corrected.
 *
 * A song is written over where it is, since a new file would be another song to MediaStore, and it
 * would leave the likes, the playlists and the queue. So that nothing can break it, all of the new
 * file lies in the app's own folder first, along with a note of where it goes. If the app ends while
 * it is copied, [finish] does the rest at the next start.
 */
internal object SongCorrections {
    private const val SONG = "song"
    private const val NOTE = "note"

    /** One at a time, so what is under way isn't taken for what was left behind. */
    private val lock = Mutex()

    private fun folder(context: Context) = File(context.filesDir, "corrections")

    /**
     * Makes [song] say [details] and have [cover], through [uri], where it may be written.
     *
     * @return The song as MediaStore has it then, if it is there.
     */
    suspend fun correct(context: Context, song: SongFile, uri: Uri, details: SongDetails, cover: SongCover): LocalSong? =
        // Once begun, it is brought to its end.
        withContext(NonCancellable + Dispatchers.IO) {
            lock.withLock {
                val resolver = context.contentResolver
                val name = UUID.randomUUID().toString()
                val folder = folder(context).apply { mkdirs() }
                val corrected = File(folder, "$name.$SONG")
                val note = File(folder, "$name.$NOTE")
                try {
                    val mode = ParcelFileDescriptor.MODE_READ_WRITE or ParcelFileDescriptor.MODE_CREATE
                    val from = resolver.descriptor(song.uri)
                    correctSong(from, details, cover, ParcelFileDescriptor.open(corrected, mode).detachFd())
                    note.writeText("$uri\n${song.name}")
                    resolver.overwrite(uri, corrected)
                } catch (e: HalfWrittenException) {
                    // Both stay for the next start.
                    throw e
                } catch (e: Exception) {
                    note.delete()
                    corrected.delete()
                    throw e
                }
                note.delete()
                corrected.delete()
                song.mediaId?.let { rescan(context, it) }
            }
        }

    /** Finishes what the app was in the middle of when it ended. */
    suspend fun finish(context: Context) = withContext(NonCancellable + Dispatchers.IO) {
        lock.withLock {
            val files = folder(context).listFiles().orEmpty()
            for (note in files.filter { it.extension == NOTE }) {
                val corrected = File(note.path.removeSuffix(NOTE) + SONG)
                val (uri, name) = note.readText().split('\n', limit = 2).takeIf { it.size == 2 } ?: continue
                try {
                    finish(context, uri.toUri(), name, corrected)
                    note.delete()
                } catch (e: Exception) {
                    // Another start may bring it.
                    Log.w(TAG, "A song is still half written", e)
                }
            }
            // The song itself wasn't touched yet where there is no note.
            files.filter { it.extension == SONG && !File(it.path.removeSuffix(SONG) + NOTE).exists() }.forEach(File::delete)
        }
    }

    private suspend fun finish(context: Context, uri: Uri, name: String, corrected: File) {
        try {
            context.contentResolver.overwrite(uri, corrected)
        } catch (e: Exception) {
            // What the user allowed may have ended with the app. Then the song is saved as a new one.
            Log.w(TAG, "A song can't be written any more", e)
            val type = mimeType(name)
            saveFile(context, SharedFolder.MUSIC, name, type) { out ->
                FileOutputStream(out.fileDescriptor).use { song -> corrected.inputStream().use { it.copyTo(song) } }
            }
        }
        context.mediaIdOf(uri)?.let { rescan(context, it) }
    }

    /** Has MediaStore read the song with [id] again. */
    @Suppress("DEPRECATION")
    private suspend fun rescan(context: Context, id: Long): LocalSong? {
        val resolver = context.contentResolver
        val uri = ContentUris.withAppendedId(LocalMedia.audioCollection, id)
        val columns = arrayOf(MediaStore.MediaColumns.DATA, MediaStore.MediaColumns.MIME_TYPE)
        try {
            val (path, type) = resolver.query(uri, columns, null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) to cursor.getString(1) else null
            } ?: return null
            if (path != null) scan(context, path, type)
            return LocalMedia.song(resolver, id)
        } catch (e: SecurityException) {
            // The file came from the system's picker, and the library may not be read.
            Log.i(TAG, "The library can't be read", e)
            return null
        }
    }
}

/** The song is half the old one and half the new. */
private class HalfWrittenException(cause: IOException) : IOException(cause)

/**
 * Writes [file] over what is at [uri].
 *
 * @throws HalfWrittenException if that broke off. After any other exception, what was there still is.
 */
private fun ContentResolver.overwrite(uri: Uri, file: File) {
    val descriptor = openFileDescriptor(uri, "rw") ?: throw IOException("$uri can't be opened")
    descriptor.use {
        val into = FileOutputStream(it.fileDescriptor).channel
        FileInputStream(file).channel.use { from ->
            val before = into.size()
            val after = from.size()
            // What it has more than before comes first, so if there is no room for that, nothing is lost.
            try {
                into.copy(from, before, after)
                into.force(false)
            } catch (e: IOException) {
                into.truncate(before)
                throw e
            }
            try {
                into.copy(from, 0, minOf(before, after))
                into.truncate(after)
                into.force(true)
            } catch (e: IOException) {
                throw HalfWrittenException(e)
            }
        }
    }
}

/** Copies what [from] has between [start] and [end] to the same place. */
private fun FileChannel.copy(from: FileChannel, start: Long, end: Long) {
    var at = start
    while (at < end) at += from.transferTo(at, end - at, position(at)).also { if (it <= 0) throw IOException("It ends at $at") }
}

/** Whether something failed because the device is full. */
internal val Throwable.isFull: Boolean
    get() = generateSequence(this) { it.cause }.any { it is ErrnoException && it.errno == OsConstants.ENOSPC }
