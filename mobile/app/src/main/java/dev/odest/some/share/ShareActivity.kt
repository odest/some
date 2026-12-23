package dev.odest.some.share

import android.app.Activity
import android.content.pm.PackageManager
import android.os.Bundle
import android.widget.Toast
import dev.odest.some.R
import dev.odest.some.download.Downloads

/**
 * Receives shares and "open with" requests. The manifest lists it under one alias per entry in
 * the share sheet, each with its own label and icon, and the alias that was picked says what to
 * do. It shows nothing and finishes at once, so the share leads straight to the result; only a
 * download first asks for the permissions it uses, as the app's own download menu does.
 */
class ShareActivity : Activity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Recreated while the permission dialog is open: its answer still comes here.
        if (savedInstanceState != null) return
        val download = intent.component?.className in DOWNLOAD_ALIASES
        val missing = if (download) missingPermissions() else emptyList()
        if (missing.isEmpty()) {
            handle()
            finish()
        } else {
            requestPermissions(missing.toTypedArray(), PERMISSIONS_REQUEST)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        // Notifications are asked for but not needed; saving before Android 10 needs storage.
        if (Downloads.storagePermission.let { it == null || isGranted(it) }) handle()
        finish()
    }

    /** Does what the picked alias says with what was shared. */
    private fun handle() {
        val media = sharedMedia(this, intent)
        when (intent.component?.className) {
            DOWNLOAD_VIDEO_ALIAS -> downloadVideo(media)
            DOWNLOAD_MUSIC_ALIAS -> downloadMusic(media)
            else -> play(media)
        }
    }

    private fun missingPermissions() =
        listOfNotNull(Downloads.storagePermission, Downloads.notificationPermission).filterNot(::isGranted)

    private fun isGranted(permission: String) = checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    private fun play(media: SharedMedia?) {
        if (media == null) {
            Toast.makeText(this, R.string.share_unsupported, Toast.LENGTH_SHORT).show()
            return
        }
        startActivity(media.playIntent(this))
    }

    /**
     * Downloads a shared YouTube video, or a YouTube Music song's video. A song that is only audio
     * has none, which the download tells once it has looked.
     */
    private fun downloadVideo(media: SharedMedia?) {
        when (val link = (media as? SharedMedia.Link)?.link) {
            is YouTubeLink.Song -> Downloads.downloadSongVideo(this, link.videoId)
            is YouTubeLink.Video -> Downloads.downloadVideo(this, link.videoId)
            null -> unsupportedDownload()
        }
    }

    /**
     * Downloads a shared YouTube Music song, or a YouTube video's audio, as a song. YouTube Music
     * knows any YouTube video, so a video gets its title and channel as the song's details.
     */
    private fun downloadMusic(media: SharedMedia?) {
        val link = (media as? SharedMedia.Link)?.link ?: return unsupportedDownload()
        Downloads.downloadSong(this, link.videoId)
    }

    private fun unsupportedDownload() {
        Toast.makeText(this, R.string.share_download_unsupported, Toast.LENGTH_SHORT).show()
    }

    private companion object {
        /** The aliases for the download entries, as named in the manifest. */
        const val DOWNLOAD_VIDEO_ALIAS = "dev.odest.some.share.DownloadVideoWithSome"
        const val DOWNLOAD_MUSIC_ALIAS = "dev.odest.some.share.DownloadMusicWithSome"
        val DOWNLOAD_ALIASES = setOf(DOWNLOAD_VIDEO_ALIAS, DOWNLOAD_MUSIC_ALIAS)

        const val PERMISSIONS_REQUEST = 1
    }
}
