package dev.odest.some.youtube

/**
 * A YouTube video's storyboard: small frames taken at a fixed interval, laid out in a grid on a
 * few page images. The seek bar shows them while it is dragged, without seeking the video.
 *
 * @property pageUrls The page images, in order.
 * @property frameWidth Width of one frame on a page, in pixels.
 * @property frameHeight Height of one frame on a page, in pixels.
 * @property frameCount How many frames there are across all pages.
 * @property frameDurationMs How much of the video each frame stands for.
 * @property columns Frames per row on a page.
 * @property rows Rows of frames on a page.
 */
class Storyboard(
    val pageUrls: List<String>,
    val frameWidth: Int,
    val frameHeight: Int,
    val frameCount: Int,
    val frameDurationMs: Int,
    val columns: Int,
    val rows: Int,
) {
    init {
        require(pageUrls.isNotEmpty() && frameWidth > 0 && frameHeight > 0 && frameCount > 0)
        require(frameDurationMs > 0 && columns > 0 && rows > 0)
    }

    /** The frame that stands for [positionMs], clamped to the first and last frames. */
    fun frameAt(positionMs: Long): StoryboardFrame {
        val frame = (positionMs / frameDurationMs).coerceIn(0, frameCount - 1L).toInt()
        val framesPerPage = columns * rows
        val onPage = frame % framesPerPage
        val page = (frame / framesPerPage).coerceAtMost(pageUrls.lastIndex)
        return StoryboardFrame(
            pageUrl = pageUrls[page],
            x = onPage % columns * frameWidth,
            y = onPage / columns * frameHeight,
        )
    }
}

/** Where one frame of a [Storyboard] is: on the page at [pageUrl], with its top left corner at [x], [y]. */
data class StoryboardFrame(val pageUrl: String, val x: Int, val y: Int)
