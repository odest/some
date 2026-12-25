package dev.odest.some.ui.tools

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import dev.odest.some.media.exactTime
import dev.odest.some.ui.components.CoverCorner
import kotlin.math.abs
import kotlin.math.roundToInt

/** An end of the part, beside what is kept, so it hides nothing of it. */
private val HandleWidth = 20.dp
private val HandleMark = 4.dp
private val HandleMarkHeight = 20.dp
private val FrameLine = 3.dp

/** How far from an end a finger still takes hold of it: a touch target of 48 dp and a little more. */
private val HandleReach = 28.dp
private val PlaceWidth = 4.dp

/** How much of the line at the place it plays at is over and under the rest. */
private val PlaceOver = 4.dp

private val BarWidth = 3.dp
private val BarGap = 2.dp

/** Narrower than this, a video shows every other of its frames. */
private val AllFramesMinWidth = 480.dp

/** How much of what is cut off is covered. */
private const val CUT_ALPHA = 0.72f

/**
 * The file from its start to its end: frames of a video, or how loud a song is. A tap or a drag goes
 * to a place in it, and where a part is cut out its ends can be dragged. It is as high as [modifier]
 * says, and reaches [PlaceOver] beyond that.
 *
 * @param at Where it plays, in seconds, read while it is drawn.
 * @param onDrag Follows the finger to a second, and says whether an end of the part has moved.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun MediaTimeline(
    job: MediaJob,
    cuts: Boolean,
    at: () -> Double,
    onSeek: (Double) -> Unit,
    onMove: (Grip, Double) -> Unit,
    onGrab: (Grip, Double) -> Unit,
    onDrag: (Double) -> Boolean,
    onLetGo: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val span by rememberUpdatedState(job.span)
    val length = job.media.seconds
    val busy by rememberUpdatedState(job.progress != null)
    val haptics = LocalHapticFeedback.current
    val current by rememberUpdatedState(at)
    // To the second, for it is said again whenever it changes.
    val place by remember { derivedStateOf { current().toInt() } }
    var held by remember { mutableStateOf<Grip?>(null) }
    val colors = MaterialTheme.colorScheme
    val startSize by animateFloatAsState(if (held == Grip.START) 1.6f else 1f, MaterialTheme.motionScheme.fastSpatialSpec(), label = "start")
    val endSize by animateFloatAsState(if (held == Grip.END) 1.6f else 1f, MaterialTheme.motionScheme.fastSpatialSpec(), label = "end")
    val seek by rememberUpdatedState(onSeek)
    val grab by rememberUpdatedState(onGrab)
    val drag by rememberUpdatedState(onDrag)
    val letGo by rememberUpdatedState(onLetGo)

    BoxWithConstraints(
        modifier
            .fillMaxWidth()
            // The start of a file is where going back is swiped, too.
            .systemGestureExclusion()
            .pointerInput(length, cuts) {
                val inset = if (cuts) HandleWidth.toPx() else 0f
                val strip = (size.width - inset * 2).coerceAtLeast(1f)
                fun secondAt(x: Float) = ((x - inset) / strip * length).coerceIn(0.0, length)
                fun placeOf(second: Double) = inset + (second / length).toFloat() * strip
                fun gripAt(x: Float): Grip {
                    if (!cuts || busy) return Grip.PLACE
                    val start = placeOf(span.from) - inset / 2
                    val end = placeOf(span.until) + inset / 2
                    // Of two that are close to each other, the one on this side
                    val nearest = if (x < (start + end) / 2) Grip.START to start else Grip.END to end
                    return if (abs(nearest.second - x) <= HandleReach.toPx()) nearest.first else Grip.PLACE
                }
                awaitEachGesture {
                    val down = awaitFirstDown()
                    // Up and down is for the page.
                    val drawn = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume() }
                    if (drawn == null) {
                        val up = currentEvent.changes.firstOrNull { it.id == down.id }
                        if (up?.changedToUp() == true) seek(secondAt(up.position.x))
                        return@awaitEachGesture
                    }
                    val grip = gripAt(down.position.x)
                    held = grip
                    grab(grip, secondAt(down.position.x))
                    try {
                        var next = drawn
                        horizontalDrag(drawn.id) { change ->
                            next = change
                            if (drag(secondAt(change.position.x)) && grip == Grip.START && span.starts.isNotEmpty()) {
                                haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
                            }
                            change.consume()
                        }
                        drag(secondAt(next.position.x))
                    } finally {
                        held = null
                        letGo()
                    }
                }
            },
    ) {
        val shown = if (maxWidth < AllFramesMinWidth) TIMELINE_FRAMES / 2 else TIMELINE_FRAMES
        val strip = maxWidth - if (cuts) HandleWidth * 2 else 0.dp
        fun left(second: Double): Dp = (if (cuts) HandleWidth else 0.dp) + strip * (second / length).toFloat()

        Canvas(Modifier.fillMaxSize()) {
            val inset = if (cuts) HandleWidth.toPx() else 0f
            val area = Size(size.width - inset * 2, size.height)
            val start = inset + (span.from / length).toFloat() * area.width
            val end = inset + (span.until / length).toFloat() * area.width
            val corner = CornerRadius(CoverCorner.toPx())
            val outline = Path().apply {
                addRoundRect(RoundRect(inset, 0f, inset + area.width, area.height, corner))
                // Up to its ends, which are straight on this side, the part is whole.
                if (cuts) addRect(Rect(start, 0f, end, area.height))
            }
            clipPath(outline) {
                drawRect(colors.surfaceContainerHighest)
                if (job.media.isVideo) {
                    drawFrames(job.look.frames, shown, inset, area)
                } else {
                    drawLoudness(job.look.loudness, inset, area) { middle ->
                        if (!cuts || middle in start..end) colors.primary else colors.outline
                    }
                }
                if (cuts) {
                    val cover = colors.surfaceContainer.copy(alpha = CUT_ALPHA)
                    drawRect(cover, Offset(inset, 0f), Size(start - inset, area.height))
                    drawRect(cover, Offset(end, 0f), Size(inset + area.width - end, area.height))
                }
            }
            if (cuts) {
                val color = if (busy) colors.outline else colors.primary
                val line = FrameLine.toPx()
                drawRect(color, Offset(start, 0f), Size(end - start, line))
                drawRect(color, Offset(start, area.height - line), Size(end - start, line))
                drawHandle(color, colors.onPrimary, start - inset, inset, startSize, isStart = true)
                drawHandle(color, colors.onPrimary, end, inset, endSize, isStart = false)
            }
            val now = inset + (at() / length).toFloat().coerceIn(0f, 1f) * area.width
            val over = PlaceOver.toPx()
            val wide = PlaceWidth.toPx()
            val top = Offset(now, -over + wide / 2)
            val bottom = Offset(now, area.height + over - wide / 2)
            // Its rim sets it off from whatever it is on.
            drawLine(colors.surfaceContainer, top, bottom, wide * 2, StrokeCap.Round)
            drawLine(colors.onSurface, top, bottom, wide, StrokeCap.Round)
        }

        // What the drawing is for those who don't see it
        @Composable
        fun Handle(label: String, second: Double, onChange: (Double) -> Unit) {
            Box(
                Modifier
                    .offset { IntOffset((left(second) - HandleReach).roundToPx(), 0) }
                    .width(HandleReach * 2)
                    .fillMaxHeight()
                    .semantics {
                        contentDescription = label
                        stateDescription = exactTime(second)
                        progressBarRangeInfo = ProgressBarRangeInfo(second.toFloat(), 0f..length.toFloat())
                        if (busy) disabled()
                        setProgress { onChange(it.toDouble()); true }
                    },
            )
        }
        if (cuts) {
            Handle(stringResource(R.string.media_start), span.from) { onMove(Grip.START, it) }
            Handle(stringResource(R.string.media_end), span.until) { onMove(Grip.END, it) }
        }
        Handle(stringResource(R.string.player_position), place.toDouble(), onSeek)
    }
}

private fun DrawScope.drawFrames(frames: List<ImageBitmap?>, shown: Int, left: Float, area: Size) {
    val step = frames.size / shown
    val wide = area.width / shown
    for (index in 0 until shown) {
        val frame = frames[index * step] ?: continue
        // Cropped to its place
        val ratio = wide / area.height
        val source = if (frame.width > frame.height * ratio) {
            IntSize((frame.height * ratio).roundToInt().coerceAtLeast(1), frame.height)
        } else {
            IntSize(frame.width, (frame.width / ratio).roundToInt().coerceAtLeast(1))
        }
        val from = (left + index * wide).roundToInt()
        val to = (left + (index + 1) * wide).roundToInt()
        drawImage(
            image = frame,
            srcOffset = IntOffset((frame.width - source.width) / 2, (frame.height - source.height) / 2),
            srcSize = source,
            dstOffset = IntOffset(from, 0),
            dstSize = IntSize(to - from, area.height.roundToInt()),
        )
    }
}

private fun DrawScope.drawLoudness(loudness: FloatArray, left: Float, area: Size, color: (Float) -> Color) {
    if (loudness.isEmpty()) return
    val wide = BarWidth.toPx()
    val step = wide + BarGap.toPx()
    val count = (area.width / step).toInt()
    val room = area.height - FrameLine.toPx() * 6
    for (index in 0 until count) {
        val first = index * loudness.size / count
        val last = ((index + 1) * loudness.size / count).coerceAtLeast(first + 1)
        var loudest = 0f
        for (part in first until last.coerceAtMost(loudness.size)) loudest = maxOf(loudest, loudness[part])
        val high = (room * loudest).coerceAtLeast(wide)
        val middle = left + (area.width - count * step) / 2 + (index + 0.5f) * step
        drawLine(
            color = color(middle),
            start = Offset(middle, (area.height - high + wide) / 2),
            end = Offset(middle, (area.height + high - wide) / 2),
            strokeWidth = wide,
            cap = StrokeCap.Round,
        )
    }
}

/** An end of the part from [left] on, [wide] pixels wide, round on the side that is cut off. */
private fun DrawScope.drawHandle(color: Color, mark: Color, left: Float, wide: Float, grown: Float, isStart: Boolean) {
    val round = CornerRadius(CoverCorner.toPx())
    val bounds = RoundRect(
        left = left,
        top = 0f,
        right = left + wide,
        bottom = size.height,
        topLeftCornerRadius = if (isStart) round else CornerRadius.Zero,
        topRightCornerRadius = if (isStart) CornerRadius.Zero else round,
        bottomRightCornerRadius = if (isStart) CornerRadius.Zero else round,
        bottomLeftCornerRadius = if (isStart) round else CornerRadius.Zero,
    )
    drawPath(Path().apply { addRoundRect(bounds) }, color)
    val half = HandleMarkHeight.toPx() * grown / 2
    val middle = Offset(left + wide / 2, size.height / 2)
    drawLine(mark, middle.copy(y = middle.y - half), middle.copy(y = middle.y + half), HandleMark.toPx(), StrokeCap.Round)
}
