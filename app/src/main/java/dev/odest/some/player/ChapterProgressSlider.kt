package dev.odest.some.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.ui.compose.indicators.ProgressIndicator
import dev.odest.some.youtube.Chapter
import dev.odest.some.youtube.SkipSegment

/** Height of the track at rest. */
private val TrackHeight = 4.dp

/** Height of the chapter the thumb is in while it is dragged; the other chapters stay thin. */
private val ActiveChapterHeight = 8.dp

/** Size of the thumb, a short upright bar, at rest and while dragged. */
private val ThumbWidth = 4.dp
private val ThumbHeight = 20.dp
private val DraggedThumbHeight = 28.dp

/** Gap between the thumb and the track on either side of it. */
private val ThumbTrackGap = 4.dp

/** Gap that divides the track where a chapter starts. */
private val ChapterGap = 2.dp

/** The track not yet played nor loaded, over the video. */
private const val InactiveTrackAlpha = 0.28f

/** The track loaded but not yet played, over the video; brighter than the rest of it. */
private const val BufferedTrackAlpha = 0.5f

/**
 * The seek bar of the video player: a thin Material slider fed by the player's progress, as
 * Media3's `ProgressSlider` is, with its track divided where each chapter starts. Ahead of the
 * thumb, the part already loaded is brighter, and the parts SponsorBlock skips take their own
 * color. While the thumb is dragged, the chapter it is in thickens.
 *
 * @param chapters The video's chapters; without any, the track stays whole.
 * @param skipSegments The parts the player skips.
 * @param durationMs The video's length, which places the chapters along the track.
 * @param onValueChange Called as the thumb is dragged, with where it points, from 0 to 1.
 * @param onValueChangeFinished Called once the thumb is let go, after the player has seeked there.
 */
@androidx.annotation.OptIn(UnstableApi::class)
@Composable
fun ChapterProgressSlider(
    player: Player,
    chapters: List<Chapter>,
    skipSegments: List<SkipSegment>,
    durationMs: Long,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var sliderWidthPx by remember { mutableIntStateOf(0) }
    // One progress update per pixel of the track, as ProgressSlider asks for.
    ProgressIndicator(player, totalTickCount = sliderWidthPx) {
        var isDragging by remember { mutableStateOf(false) }
        var seekPosition by remember { mutableFloatStateOf(0f) }
        val sliderState = remember { SliderState() }
        sliderState.value = if (isDragging) seekPosition else currentPositionProgress

        val chapterFractions = if (durationMs > 0) {
            // The first chapter starts at 0, so it divides nothing.
            chapters.map { it.startMs }.filter { it in 1 until durationMs }.map { it.toFloat() / durationMs }
        } else {
            emptyList()
        }
        val skipRanges = if (durationMs > 0) {
            skipSegments.map { it.startMs.toFloat() / durationMs..minOf(it.endMs, durationMs).toFloat() / durationMs }
        } else {
            emptyList()
        }
        val colors = MaterialTheme.colorScheme
        Slider(
            state = sliderState,
            onValueChange = {
                isDragging = true
                seekPosition = it
                onValueChange(it)
            },
            onValueChangeFinished = {
                updateCurrentPositionProgress(seekPosition)
                isDragging = false
                onValueChangeFinished()
            },
            modifier = modifier.onSizeChanged { sliderWidthPx = it.width },
            enabled = changingProgressEnabled,
            thumb = {
                Spacer(
                    Modifier
                        .size(ThumbWidth, if (isDragging) DraggedThumbHeight else ThumbHeight)
                        .background(colors.primary, RoundedCornerShape(ThumbWidth / 2)),
                )
            },
            track = { state ->
                ChapterTrack(
                    fraction = state.value,
                    bufferedFraction = bufferedPositionProgress,
                    chapterFractions = chapterFractions,
                    skipRanges = skipRanges,
                    isDragging = isDragging,
                    playedColor = colors.primary,
                    // Ahead of the thumb in the played color, so it stands out from the rest of
                    // the track; behind it in white, which stands out from the played color
                    // whatever the wallpaper made it.
                    skipColor = colors.primary,
                    playedSkipColor = Color.White,
                    bufferedColor = Color.White.copy(alpha = BufferedTrackAlpha),
                    unplayedColor = Color.White.copy(alpha = InactiveTrackAlpha),
                    activeUnplayedColor = colors.secondaryContainer,
                )
            },
        )
    }
}

/**
 * The track: one rounded piece per chapter, played up to the thumb at [fraction], loaded up to
 * [bufferedFraction], and cut open around the thumb. While [isDragging], the chapter under the
 * thumb is drawn thicker, its loaded part in [activeUnplayedColor]. The parts in [skipRanges]
 * are drawn over it in [skipColor] ahead of the thumb and [playedSkipColor] behind it.
 */
@Composable
private fun ChapterTrack(
    fraction: Float,
    bufferedFraction: Float,
    chapterFractions: List<Float>,
    skipRanges: List<ClosedFloatingPointRange<Float>>,
    isDragging: Boolean,
    playedColor: Color,
    skipColor: Color,
    playedSkipColor: Color,
    bufferedColor: Color,
    unplayedColor: Color,
    activeUnplayedColor: Color,
) {
    val isRtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(
        Modifier
            .fillMaxWidth()
            .height(ActiveChapterHeight),
    ) {
        val edges = listOf(0f) + chapterFractions + 1f
        val thumbX = size.width * fraction
        val bufferedX = size.width * bufferedFraction
        val thumbClearance = ThumbWidth.toPx() / 2 + ThumbTrackGap.toPx()
        val halfChapterGap = ChapterGap.toPx() / 2
        mirroredIf(isRtl) {
            for (i in 0 until edges.size - 1) {
                val start = edges[i]
                val end = edges[i + 1]
                val isActive = isDragging &&
                    fraction >= start && (fraction < end || end == 1f)
                val height = (if (isActive) ActiveChapterHeight else TrackHeight).toPx()
                val left = size.width * start + if (i > 0) halfChapterGap else 0f
                val right = size.width * end - if (i < edges.size - 2) halfChapterGap else 0f
                drawPill(left, minOf(right, thumbX - thumbClearance), height, playedColor)
                val unplayedLeft = maxOf(left, thumbX + thumbClearance)
                // One pill in two colors, split where loading reached, so the split stays straight.
                clipRect(right = bufferedX) {
                    drawPill(unplayedLeft, right, height, if (isActive) activeUnplayedColor else bufferedColor)
                }
                clipRect(left = bufferedX) {
                    drawPill(unplayedLeft, right, height, unplayedColor)
                }
                // The same pieces again, cut down to each skipped part.
                for (range in skipRanges) {
                    clipRect(left = size.width * range.start, right = size.width * range.endInclusive) {
                        drawPill(left, minOf(right, thumbX - thumbClearance), height, playedSkipColor)
                        drawPill(unplayedLeft, right, height, skipColor)
                    }
                }
            }
        }
    }
}

/** A fully rounded bar from [left] to [right], centered vertically; nothing if it has no length. */
private fun DrawScope.drawPill(left: Float, right: Float, height: Float, color: Color) {
    if (right <= left) return
    drawRoundRect(
        color = color,
        topLeft = Offset(left, (size.height - height) / 2),
        size = Size(right - left, height),
        cornerRadius = CornerRadius(minOf(height, right - left) / 2),
    )
}

/** Draws [block] flipped horizontally when [mirrored], so a right-to-left track fills from the right. */
private inline fun DrawScope.mirroredIf(mirrored: Boolean, block: DrawScope.() -> Unit) {
    if (mirrored) scale(scaleX = -1f, scaleY = 1f) { block() } else block()
}
