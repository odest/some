package dev.odest.some.download

import android.app.ActivityManager
import android.content.Context
import android.content.pm.ServiceInfo
import android.os.Build
import android.util.Log
import android.widget.Toast
import androidx.annotation.StringRes
import androidx.work.CoroutineWorker
import androidx.work.Data
import androidx.work.ForegroundInfo
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import dev.odest.some.R
import dev.odest.some.share.YouTubeLink
import dev.odest.some.youtube.LiveStreamDownloadException
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.VideoDownload
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeMusic
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.io.IOException

/**
 * Downloads one song or video, as [Downloads] asks, and saves it into the shared Music or Movies
 * folder. It runs as a foreground service with a notification that shows its progress and can
 * cancel it. A failed attempt is retried; a video's parts keep what has arrived, so a retry, or a
 * download whose links expired, carries on where it stopped.
 */
internal class DownloadWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {

    private val key = requireNotNull(inputData.getString(KEY_KEY))
    private val videoId = requireNotNull(inputData.getString(KEY_VIDEO_ID))

    /** The download's files in progress, kept apart from the cache, which the system may clear meanwhile. */
    private val partsFolder = File(context.filesDir, "downloads")
    private val partsPrefix = key.replace(':', '_')

    private var notifications = DownloadNotifications(context, key, inputData.getString(KEY_TITLE) ?: videoId)

    /** How far the download has come, from 0 to 1, or null while the file is being saved. */
    private val fraction = MutableStateFlow<Float?>(0f)

    override suspend fun doWork(): Result = coroutineScope {
        val reporter = launch { fraction.collect { report(it) } }
        try {
            when (inputData.getString(KEY_KIND)) {
                KIND_SONG -> downloadSong()
                KIND_SONG_VIDEO -> downloadVideo(YouTubeMusic.musicVideoId(videoId) ?: throw NoVideoException())
                else -> downloadVideo(videoId)
            }
            deleteParts()
            notifications.showDone()
            toastIfSilent(R.string.download_done)
            Result.success()
        } catch (e: CancellationException) {
            // Cancelled from the notification, which leaves nothing behind.
            deleteParts()
            throw e
        } catch (e: LiveStreamDownloadException) {
            fail(e, R.string.download_live_unsupported)
        } catch (e: TrackNotFoundException) {
            fail(e, R.string.download_not_found)
        } catch (e: NoVideoException) {
            fail(e, R.string.download_no_video)
        } catch (e: Exception) {
            if (runAttemptCount + 1 < MAX_ATTEMPTS) {
                Log.w(TAG, "Download of $key failed, retrying", e)
                Result.retry()
            } else {
                fail(e, R.string.download_notification_failed)
            }
        } finally {
            reporter.cancel()
            if (inBackground) notifications.hideProgress()
        }
    }

    private suspend fun fail(e: Exception, @StringRes reason: Int): Result {
        Log.e(TAG, "Couldn't download $key", e)
        deleteParts()
        notifications.showFailed(reason)
        // The notification keeps the outcome for later; while the app is on screen, where a new
        // icon in the status bar is easy to miss, a toast says it at once.
        if (!notifications.canShow() || isAppOnScreen()) {
            if (reason == R.string.download_notification_failed) toast(R.string.download_failed) else toast(reason)
        }
        return Result.failure()
    }

    private suspend fun downloadSong() {
        val song = inputData.getString(KEY_TITLE)?.let { title ->
            SongDetails(
                title = title,
                artists = inputData.getString(KEY_ARTISTS),
                album = inputData.getString(KEY_ALBUM),
                coverUrl = inputData.getString(KEY_COVER_URL),
            ).let { if (it.album == null) withAlbum(it) else it }
        } ?: lookUpSong()
        val name = listOfNotNull(song.artists, song.title).joinToString(" - ")
        retitle(name)

        // The stream's client may differ from one extraction to the next, so the song starts over.
        val audio = File(partsFolder.apply { mkdirs() }, "$partsPrefix.m4a").apply { delete() }
        YouTubeMusic.m4aStream(videoId).toRemoteFile().downloadTo(audio) { saved, total ->
            fraction.value = saved.toFloat() / total
        }
        fraction.value = null
        val tags = SongTags(
            title = song.title,
            artist = song.artists,
            // A song without a known album is filed as its own single, so its cover stays its own.
            album = song.album ?: song.title,
            cover = song.coverUrl?.let { url ->
                runCatching { fetchBytes(url) }.onFailure { Log.w(TAG, "No cover for $videoId", it) }.getOrNull()
            },
        )
        saveMedia(applicationContext, MediaKind.SONG, fileName(name)) { descriptor ->
            withContext(Dispatchers.IO) {
                FileOutputStream(descriptor.fileDescriptor).buffered().use { writeTagged(audio, it, tags) }
            }
        }
    }

    /**
     * [song] with its album, and that album's cover, looked up when the list it was downloaded
     * from didn't name it, as results of every kind don't. It stays as it is if it has none.
     */
    private suspend fun withAlbum(song: SongDetails): SongDetails {
        val track = try {
            YouTubeMusic.track(videoId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "No album for $videoId", e)
            return song
        }
        val album = track.album ?: return song
        return SongDetails(song.title, song.artists, album, track.artworkUrl ?: song.coverUrl)
    }

    private suspend fun lookUpSong(): SongDetails {
        val track = try {
            YouTubeMusic.track(videoId)
        } catch (e: IOException) {
            throw TrackNotFoundException(e)
        }
        return SongDetails(track.title, track.artists, track.album, track.artworkUrl ?: track.thumbnailUrl)
    }

    /** Downloads the video with [id], which a song's download may have looked up in place of its own. */
    private suspend fun downloadVideo(id: String) {
        val url = YouTubeLink.Video(id).url
        var download = YouTube.videoDownload(url)
        retitle(download.title)

        partsFolder.mkdirs()
        val files = download.parts.map { File(partsFolder, "$partsPrefix-${it.itag}.part") }
        var renewals = 0
        while (true) {
            try {
                downloadParts(download, files)
                break
            } catch (e: ExpiredUrlException) {
                // The links last hours; a long or resumed download asks YouTube for new ones.
                if (++renewals > MAX_URL_RENEWALS) throw e
                Log.i(TAG, "Links of $key expired, renewing")
                val renewed = YouTube.videoDownload(url)
                if (renewed.parts.map { it.itag } != download.parts.map { it.itag }) {
                    files.forEach { it.delete() }
                    throw IOException("Streams of $key changed")
                }
                download = renewed
            }
        }

        fraction.value = null
        saveMedia(applicationContext, MediaKind.VIDEO, fileName(download.title)) { descriptor ->
            if (files.size == 2) {
                muxVideo(video = files[0], audio = files[1], output = descriptor.fileDescriptor)
            } else {
                withContext(Dispatchers.IO) {
                    files[0].inputStream().use { input ->
                        FileOutputStream(descriptor.fileDescriptor).use { input.copyTo(it) }
                    }
                }
            }
        }
    }

    /** Downloads the video's parts together, so both their sizes are known early for the progress. */
    private suspend fun downloadParts(download: VideoDownload, files: List<File>) = coroutineScope {
        val saved = LongArray(files.size) { files[it].length() }
        val totals = LongArray(files.size)
        download.parts.mapIndexed { index, part ->
            async {
                RemoteFile(part.url, part.headers).downloadTo(files[index]) { partSaved, partTotal ->
                    synchronized(saved) {
                        saved[index] = partSaved
                        totals[index] = partTotal
                        if (totals.all { it > 0 }) fraction.value = saved.sum().toFloat() / totals.sum()
                    }
                }
            }
        }.awaitAll()
    }

    private suspend fun retitle(title: String) {
        notifications = DownloadNotifications(applicationContext, key, title)
        report(fraction.value, force = true)
    }

    /** Whether Android refused the foreground service, so the progress notification is posted on its own. */
    private var inBackground = false

    private var reportedPercent: Int? = -1
    private var shownPercent: Int? = -1

    /** Shows [fraction] in the notification and to [Downloads.progress], whole percents at a time. */
    private suspend fun report(fraction: Float?, force: Boolean = false) {
        val percent = fraction?.let { (it * 100).toInt().coerceIn(0, 100) }
        if (percent == reportedPercent && !force) return
        reportedPercent = percent
        setProgress(workDataOf(KEY_PROGRESS to (fraction ?: 1f)))
        // Android drops notification updates that come too often.
        val shown = shownPercent
        if (!force && percent != null && shown != null && shown >= 0 && percent - shown < NOTIFICATION_STEP_PERCENT) return
        shownPercent = percent
        val notification = notifications.progress(
            percent = percent,
            text = if (fraction == null) R.string.download_saving else R.string.download_notification_progress,
            cancel = WorkManager.getInstance(applicationContext).createCancelPendingIntent(id),
        )
        val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ForegroundInfo(notifications.progressId, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            ForegroundInfo(notifications.progressId, notification)
        }
        if (inBackground) {
            notifications.showProgress(notification)
            return
        }
        try {
            setForeground(info)
        } catch (e: IllegalStateException) {
            // Android doesn't let a download that starts while the app is away, such as one from
            // the share sheet or a retry, become a foreground service. It goes on without one,
            // and shows its progress in a plain notification.
            Log.w(TAG, "Download of $key runs in the background", e)
            inBackground = true
            notifications.showProgress(notification)
        }
    }

    /** Without notifications, a toast tells how the download ended. */
    private suspend fun toastIfSilent(@StringRes message: Int) {
        if (!notifications.canShow()) toast(message)
    }

    /** Shows [message], given the download's title for its placeholder if it has one. */
    private suspend fun toast(@StringRes message: Int) = withContext(Dispatchers.Main) {
        Toast.makeText(applicationContext, applicationContext.getString(message, notifications.title), Toast.LENGTH_SHORT).show()
    }

    /**
     * Whether one of the app's screens is showing. The download's own foreground service ranks
     * lower, so it doesn't count.
     */
    private fun isAppOnScreen(): Boolean {
        val state = ActivityManager.RunningAppProcessInfo().also(ActivityManager::getMyMemoryState)
        return state.importance == ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
    }

    private fun deleteParts() {
        partsFolder.listFiles { file -> file.name.startsWith(partsPrefix) }?.forEach { it.delete() }
    }

    private class SongDetails(val title: String, val artists: String?, val album: String?, val coverUrl: String?)

    private class TrackNotFoundException(cause: Throwable) : IOException(cause)

    /** A song that is only audio with a still cover, asked to be downloaded as a video. */
    private class NoVideoException : Exception()

    companion object {
        private const val TAG = "DownloadWorker"

        const val KEY_KEY = "key"
        const val KEY_KIND = "kind"
        const val KEY_VIDEO_ID = "videoId"
        const val KEY_TITLE = "title"
        const val KEY_ARTISTS = "artists"
        const val KEY_ALBUM = "album"
        const val KEY_COVER_URL = "coverUrl"
        const val KEY_PROGRESS = "progress"

        const val KIND_SONG = "song"
        const val KIND_VIDEO = "video"
        const val KIND_SONG_VIDEO = "songVideo"

        private const val MAX_ATTEMPTS = 3
        private const val MAX_URL_RENEWALS = 3

        /** How far a download moves before its notification is updated. */
        private const val NOTIFICATION_STEP_PERCENT = 5

        /** A song's details, known already, so the download needn't look them up. */
        fun songInput(track: MusicTrack): Data = workDataOf(
            KEY_KIND to KIND_SONG,
            KEY_VIDEO_ID to track.videoId,
            KEY_TITLE to track.title,
            KEY_ARTISTS to track.artists,
            KEY_ALBUM to track.album,
            KEY_COVER_URL to (track.artworkUrl ?: track.thumbnailUrl),
        )
    }
}
