package dev.odest.some.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import coil3.SingletonImageLoader
import coil3.compose.LocalPlatformContext
import coil3.request.CachePolicy
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.toBitmap
import dev.odest.some.youtube.Storyboard
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** Width of the storyboard frame shown above the dragged seek bar. */
val StoryboardPreviewWidth = 160.dp

/**
 * The storyboard frame for [positionMs]. While shown, it fetches every page of [storyboard] into
 * the disk cache, so dragging onto another page shows its frame without a network request.
 */
@Composable
fun StoryboardPreview(storyboard: Storyboard, positionMs: Long, modifier: Modifier = Modifier) {
    val context = LocalPlatformContext.current
    val imageLoader = remember(context) { SingletonImageLoader.get(context) }

    LaunchedEffect(storyboard) {
        for (url in storyboard.pageUrls) {
            launch {
                // Only the disk cache; the page on screen is the only one held in memory.
                imageLoader.execute(
                    ImageRequest.Builder(context).data(url).memoryCachePolicy(CachePolicy.DISABLED).build(),
                )
            }
        }
    }

    val frame = storyboard.frameAt(positionMs)
    // The page last loaded, with its URL, so a frame from another page is never drawn from it.
    var page by remember(storyboard) { mutableStateOf<Pair<String, ImageBitmap>?>(null) }
    LaunchedEffect(frame.pageUrl) {
        val result = imageLoader.execute(ImageRequest.Builder(context).data(frame.pageUrl).build())
        val bitmap = (result as? SuccessResult)?.image?.toBitmap()?.asImageBitmap() ?: return@LaunchedEffect
        page = frame.pageUrl to bitmap
    }

    val height = StoryboardPreviewWidth * storyboard.frameHeight / storyboard.frameWidth
    Canvas(
        modifier
            .size(StoryboardPreviewWidth, height)
            .clip(MaterialTheme.shapes.medium)
            .background(Color.Black),
    ) {
        val bitmap = page?.takeIf { it.first == frame.pageUrl }?.second ?: return@Canvas
        // The last page can be smaller than the grid when it isn't full.
        if (frame.x + storyboard.frameWidth > bitmap.width || frame.y + storyboard.frameHeight > bitmap.height) {
            return@Canvas
        }
        drawImage(
            image = bitmap,
            srcOffset = IntOffset(frame.x, frame.y),
            srcSize = IntSize(storyboard.frameWidth, storyboard.frameHeight),
            dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt()),
        )
    }
}
