package dev.odest.some.download

import dev.odest.some.core.Saving
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.YouTubeMusic
import java.io.IOException

/**
 * A video to download.
 *
 * @property videoId Its ID, or a YouTube Music song's.
 * @property isSong Whether it is a YouTube Music song: its video is the song itself if that is a
 *   video, or its music video.
 * @property title Names it until its page is read, or null if it isn't known yet, as with a link.
 * @property by Its channel or its artists.
 */
data class VideoToDownload(
    val videoId: String,
    val title: String?,
    val by: String? = null,
    val thumbnailUrl: String? = "https://i.ytimg.com/vi/$videoId/hqdefault.jpg",
    val isSong: Boolean = false,
)

fun MusicTrack.toVideoToDownload() = VideoToDownload(videoId, title, artists, thumbnailUrl, isSong = true)

/**
 * A quality a video can be saved in.
 *
 * @property lines How many lines its picture has.
 * @property name Such as "1080p60".
 * @property size How many bytes the file will have, or null if that isn't known.
 */
data class DownloadQuality(val lines: Int, val name: String, val size: Long?)

/**
 * What can be picked for a download.
 *
 * @property title What the video is called, or null for several.
 * @property qualities The best first.
 * @property preselected The one that is saved unless another is picked.
 */
class DownloadChoices private constructor(
    val title: String?,
    val qualities: List<DownloadQuality>,
    val preselected: DownloadQuality,
) {
    /** The best of [qualities] with at most [most] lines is preselected. */
    constructor(title: String?, qualities: List<DownloadQuality>, most: Int) :
        this(title, qualities, qualities.firstOrNull { it.lines <= most } ?: qualities.last())
}

/** A song that is only audio with a still cover, asked to be downloaded as a video. */
internal class NoVideoException : Exception()

/** The ID of the video a song's download saves. */
internal suspend fun videoOfSong(videoId: String): String = YouTubeMusic.musicVideoId(videoId) ?: throw NoVideoException()

/**
 * The qualities [video] has, with the size of each, where the best of at most [most] lines is
 * preselected.
 *
 * @throws NoVideoException for a song that has none.
 * @throws LiveStreamDownloadException for a live stream.
 */
internal suspend fun downloadChoices(video: VideoToDownload, most: Int): DownloadChoices {
    val id = if (video.isSong) videoOfSong(video.videoId) else video.videoId
    return startDownload(id, Saving.Video(most)).use { download ->
        val qualities = download.qualities().map { DownloadQuality(it.lines, it.name, it.size) }
        if (qualities.isEmpty()) throw IOException("$id has nothing that can be saved")
        DownloadChoices(download.title(), qualities, most)
    }
}
