package dev.odest.some.download

import android.Manifest
import android.content.Context
import android.os.Build
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.workDataOf
import dev.odest.some.youtube.MusicTrack
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import java.util.concurrent.TimeUnit

/**
 * Downloads YouTube Music songs into the Music folder and YouTube videos into the Movies folder.
 * Each download is a [DownloadWorker], which WorkManager keeps running in a foreground service
 * when the app leaves the screen, retries after network failures, and resumes after the process
 * is killed.
 */
object Downloads {

    /** The tag of every download's work. */
    internal const val WORK_TAG = "download"

    /** Tags a download's work with its key, which progress is reported under. */
    private const val KEY_TAG_PREFIX = "key:"

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Volatile
    private var progress: StateFlow<Map<String, Float>>? = null

    /** The key a song's download is known by, in [progress]. */
    fun songKey(videoId: String) = "song:$videoId"

    /** The key a video's download is known by, in [progress]. */
    fun videoKey(videoId: String) = "video:$videoId"

    /**
     * The permission saving into the shared folders needs, or null if it needs none. Since
     * Android 10, apps add media through MediaStore without one.
     */
    val storagePermission: String? =
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) Manifest.permission.WRITE_EXTERNAL_STORAGE else null

    /**
     * The permission downloads need to show in a notification, or null before Android 13, which
     * needs none. Downloads work without it.
     */
    val notificationPermission: String? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.POST_NOTIFICATIONS else null

    /** Downloads [track], with the title, artists and cover already known. */
    fun downloadSong(context: Context, track: MusicTrack) = enqueue(
        context,
        songKey(track.videoId),
        DownloadWorker.songInput(track),
    )

    /** Downloads the song with [videoId], such as one from a shared link; its details are looked up first. */
    fun downloadSong(context: Context, videoId: String) = enqueue(
        context,
        songKey(videoId),
        workDataOf(DownloadWorker.KEY_KIND to DownloadWorker.KIND_SONG, DownloadWorker.KEY_VIDEO_ID to videoId),
    )

    /** Downloads the video with [videoId] in up to 1080p. [title] names it until its page is read. */
    fun downloadVideo(context: Context, videoId: String, title: String? = null) = enqueue(
        context,
        videoKey(videoId),
        workDataOf(
            DownloadWorker.KEY_KIND to DownloadWorker.KIND_VIDEO,
            DownloadWorker.KEY_VIDEO_ID to videoId,
            DownloadWorker.KEY_TITLE to title,
        ),
    )

    /**
     * Downloads the video of the YouTube Music song with [videoId]: the song itself if it is a
     * video, or its music video. A song that is only audio fails with a note saying it has none.
     */
    fun downloadSongVideo(context: Context, videoId: String) = enqueue(
        context,
        videoKey(videoId),
        workDataOf(
            DownloadWorker.KEY_KIND to DownloadWorker.KIND_SONG_VIDEO,
            DownloadWorker.KEY_VIDEO_ID to videoId,
        ),
    )

    /**
     * The downloads waiting or running now, by key, with how far each has come, from 0 to 1. A
     * download leaves once it ends, however it ends.
     */
    fun progress(context: Context): StateFlow<Map<String, Float>> = progress ?: synchronized(this) {
        progress ?: WorkManager.getInstance(context.applicationContext)
            .getWorkInfosByTagFlow(WORK_TAG)
            .map { works ->
                works.filter { !it.state.isFinished }.mapNotNull { work ->
                    val key = work.tags.firstOrNull { it.startsWith(KEY_TAG_PREFIX) }?.removePrefix(KEY_TAG_PREFIX)
                    key?.let { it to work.progress.getFloat(DownloadWorker.KEY_PROGRESS, 0f) }
                }.toMap()
            }
            .stateIn(scope, SharingStarted.WhileSubscribed(5_000), emptyMap())
            .also { progress = it }
    }

    /** Starts the download under [key], unless one under it is already waiting or running. */
    private fun enqueue(context: Context, key: String, input: androidx.work.Data) {
        val request = OneTimeWorkRequestBuilder<DownloadWorker>()
            .setInputData(
                androidx.work.Data.Builder().putAll(input).putString(DownloadWorker.KEY_KEY, key).build(),
            )
            // Waits for a network instead of failing without one.
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15, TimeUnit.SECONDS)
            .addTag(WORK_TAG)
            .addTag(KEY_TAG_PREFIX + key)
            .build()
        WorkManager.getInstance(context.applicationContext)
            .enqueueUniqueWork(key, ExistingWorkPolicy.KEEP, request)
    }
}
