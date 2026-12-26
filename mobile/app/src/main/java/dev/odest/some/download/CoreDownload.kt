package dev.odest.some.download

import android.os.ParcelFileDescriptor
import dev.odest.some.core.CoreException
import dev.odest.some.core.Download
import dev.odest.some.core.Saving
import dev.odest.some.youtube.SharedCore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException

/** How often a download is asked how far it has come. */
private const val PROGRESS_INTERVAL_MS = 200L

/** Live streams can't be downloaded; they have no end, only a feed that keeps going. */
internal class LiveStreamDownloadException(videoId: String) : IOException("$videoId is live")

/**
 * The video with [videoId], ready to be downloaded as [saving] asks: only its sound, or the video
 * with it, in H.264 up to 1080p, which every player opens, and in VP9 above. The caller closes it.
 *
 * @throws LiveStreamDownloadException for live streams, which have no file to download.
 */
internal suspend fun startDownload(videoId: String, saving: Saving): Download {
    val download = SharedCore.ask { download(videoId, saving) }
    if (!download.live()) return download
    download.close()
    throw LiveStreamDownloadException(videoId)
}

/**
 * Fetches what [folder] doesn't have of the download yet, so one interrupted part way resumes.
 *
 * @param onProgress Called as parts arrive, with how much there is, from 0 to 1.
 */
internal suspend fun Download.fetchInto(folder: File, onProgress: (Float) -> Unit = {}) = coroutineScope {
    val reporter = launch {
        while (true) {
            onProgress(fraction())
            delay(PROGRESS_INTERVAL_MS)
        }
    }
    try {
        untilCancelled { fetch(folder.path) }
        onProgress(fraction())
    } finally {
        reporter.cancel()
    }
}

/** Writes the download, fetched into [folder], as one file into [output], which is empty and stays open. */
internal suspend fun Download.writeTo(output: ParcelFileDescriptor, folder: File) =
    untilCancelled { write(folder.path, output.dup().detachFd()) }

/** Runs [work], which blocks, and ends it early when the coroutine is cancelled. */
private suspend fun Download.untilCancelled(work: Download.() -> Unit) = coroutineScope {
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
        withContext(Dispatchers.IO) { work() }
    } catch (e: CoreException.Stopped) {
        throw CancellationException("The download was cancelled", e)
    } finally {
        stopper.cancel()
    }
}
