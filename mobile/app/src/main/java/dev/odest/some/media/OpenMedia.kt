package dev.odest.some.media

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.util.Log
import androidx.annotation.StringRes
import dev.odest.some.R
import dev.odest.some.core.MediaException
import dev.odest.some.core.MediaFile
import dev.odest.some.core.MediaKeep
import dev.odest.some.core.MediaPart
import dev.odest.some.core.MediaWork
import dev.odest.some.core.songCover
import dev.odest.some.core.songDetails
import dev.odest.some.download.fileName
import dev.odest.some.download.saveFile
import dev.odest.some.transfer.mimeType
import dev.odest.some.transfer.pickedFile
import dev.odest.some.transfer.sharedFolder
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException

private const val TAG = "Media"

/** Why a file can't be opened. */
internal enum class MediaTrouble(@StringRes val text: Int) {
    /** It is of a kind that can't be read. */
    UNSUPPORTED(R.string.media_unsupported),
    DAMAGED(R.string.media_damaged),

    /** It is a song where only videos can be opened. */
    SONG(R.string.media_no_video),

    /** It is a video without the sound that the tool is for. */
    SILENT(R.string.media_no_sound),

    /** It is gone, or its app doesn't hand it out. */
    CLOSED(R.string.media_closed),
}

/** Why there is no new file. */
internal enum class MediaFailure(@StringRes val text: Int) {
    FULL(R.string.storage_full),
    OTHER(R.string.media_save_failed),
}

internal class MediaTroubleException(val trouble: MediaTrouble) : Exception(trouble.name)

/**
 * A song or a video that something is made of.
 *
 * @property name As the file is called.
 * @property size In bytes.
 * @property title What a song says it is called, or null if it doesn't, and for videos.
 * @property cover The picture in a song.
 */
internal class OpenMedia(
    val uri: Uri,
    val name: String,
    val size: Long,
    val title: String?,
    val artist: String?,
    val cover: ByteArray?,
    private val file: MediaFile,
) : AutoCloseable by file {
    private val about = file.about()

    val seconds get() = about.seconds
    val isVideo get() = about.pictures
    val sounds get() = about.sounds

    /** Every place a part of a video can start at. A song has none, as it can start anywhere. */
    val starts: List<Double> = file.starts()

    /** The name without its ending. */
    val stem get() = name.substringBeforeLast('.').ifEmpty { name }

    /**
     * Makes a new file of what [keep] says, or of a [part] of that, and saves it as [name], without
     * its ending, where downloads go. Cancelling it leaves nothing behind.
     */
    suspend fun make(context: Context, keep: MediaKeep, part: Span?, name: String, work: MediaWork): NewMedia {
        val full = "${fileName(name)}.${file.ending(keep)}"
        val type = mimeType(full)
        val uri = saveFile(context, sharedFolder(type), full, type) { out ->
            val kept = part?.let { MediaPart(it.from, it.until) }
            work.untilCancelled { file.make(keep, kept, out.dup().detachFd(), work) }
        } ?: throw IOException("$full isn't in MediaStore")
        // There may have been a file of that name, so the new one got another.
        val saved = withContext(Dispatchers.IO) { context.contentResolver.pickedFile(uri) }
        return NewMedia(
            uri = uri,
            name = saved?.name ?: full,
            size = saved?.size ?: 0,
            seconds = part?.seconds ?: seconds,
            isSong = type.startsWith("audio/"),
        )
    }
}

/** A new file that is there. */
internal data class NewMedia(val uri: Uri, val name: String, val size: Long, val seconds: Double, val isSong: Boolean)

/**
 * Opens the file at [uri] for [tool]. The caller closes it.
 *
 * @throws MediaTroubleException if nothing can be made of it.
 */
internal suspend fun openMedia(context: Context, uri: Uri, tool: MediaTool): OpenMedia = withContext(Dispatchers.IO) {
    val resolver = context.contentResolver
    val file = try {
        MediaFile.open(resolver.descriptor(uri))
    } catch (e: MediaException) {
        throw e.trouble(uri)
    }
    val trouble = tool.refuses(file.about())
    if (trouble != null) {
        file.close()
        throw MediaTroubleException(trouble)
    }
    val isSong = !file.about().pictures
    // A song that says nothing of itself can be cut as well.
    val details = if (isSong) ifReadable { songDetails(resolver.descriptor(uri)) } else null
    val picked = resolver.pickedFile(uri)
    OpenMedia(
        uri = uri,
        name = picked?.name ?: uri.lastPathSegment.orEmpty(),
        size = picked?.size ?: 0,
        title = details?.title,
        artist = details?.artist,
        cover = if (isSong) ifReadable { songCover(resolver.descriptor(uri)) } else null,
        file = file,
    )
}

/** The file at [uri], open for reading, for the core to close. */
private fun ContentResolver.descriptor(uri: Uri): Int = try {
    openFileDescriptor(uri, "r")?.detachFd()
} catch (e: Exception) {
    // Whatever the app that has it threw
    Log.w(TAG, "A file can't be opened", e)
    null
} ?: throw MediaTroubleException(MediaTrouble.CLOSED)

private fun MediaException.trouble(uri: Uri): MediaTroubleException {
    Log.w(TAG, "Nothing can be made of $uri", this)
    return MediaTroubleException(
        when (this) {
            is MediaException.Unsupported -> MediaTrouble.UNSUPPORTED
            is MediaException.Broken, is MediaException.Empty -> MediaTrouble.DAMAGED
            else -> MediaTrouble.CLOSED
        },
    )
}

private fun <T> ifReadable(read: () -> T): T? = try {
    read()
} catch (e: MediaException) {
    Log.i(TAG, "A song can't say what it is", e)
    null
}

/** Runs [make], which blocks, and ends it early when the coroutine is cancelled. */
private suspend fun MediaWork.untilCancelled(make: () -> Unit) = coroutineScope {
    val scope = this
    val stopper = launch {
        try {
            awaitCancellation()
        } finally {
            // Also gets here once the work is done, when there is nothing to end.
            if (!scope.isActive) stop()
        }
    }
    try {
        withContext(Dispatchers.IO) { make() }
    } catch (e: MediaException.Stopped) {
        throw CancellationException("It was told to stop", e)
    } finally {
        stopper.cancel()
    }
}
