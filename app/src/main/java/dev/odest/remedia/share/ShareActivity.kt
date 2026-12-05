package dev.odest.remedia.share

import android.app.Activity
import android.os.Bundle
import android.widget.Toast
import dev.odest.remedia.R
import dev.odest.remedia.download.Downloads

/**
 * Receives shares and "open with" requests. The manifest lists it under one alias per entry in
 * the share sheet, each with its own label and icon, and the alias that was picked says what to
 * do. It shows nothing and finishes at once, so the share leads straight to the result.
 */
class ShareActivity : Activity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val media = sharedMedia(this, intent)
        when (intent.component?.className) {
            DOWNLOAD_ALIAS -> download(media)
            else -> play(media)
        }
        finish()
    }

    private fun play(media: SharedMedia?) {
        if (media == null) {
            Toast.makeText(this, R.string.share_unsupported, Toast.LENGTH_SHORT).show()
            return
        }
        startActivity(media.playIntent(this))
    }

    /** Downloads a shared YouTube Music song or YouTube video. */
    private fun download(media: SharedMedia?) {
        when (val link = (media as? SharedMedia.Link)?.link) {
            is YouTubeLink.Song -> Downloads.downloadSong(this, link.videoId)
            is YouTubeLink.Video -> Downloads.downloadVideo(this, link.videoId)
            null -> Toast.makeText(this, R.string.share_download_unsupported, Toast.LENGTH_SHORT).show()
        }
    }

    private companion object {
        /** The alias for "Download with Remedia", as named in the manifest. */
        const val DOWNLOAD_ALIAS = "dev.odest.remedia.share.DownloadWithRemedia"
    }
}
