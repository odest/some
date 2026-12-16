package dev.odest.some.player

import android.graphics.Bitmap
import androidx.annotation.OptIn
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import androidx.media3.common.listen
import androidx.media3.common.text.Cue
import androidx.media3.common.util.UnstableApi
import kotlinx.coroutines.delay
import kotlin.time.Duration.Companion.milliseconds

/** Text height as a fraction of the video height; matches Media3's default subtitle size. */
private const val TEXT_SIZE_FRACTION = 0.0533f

/** Gap between the bottom of the video and the lowest subtitle, as a fraction of video height. */
private const val BOTTOM_PADDING_FRACTION = 0.08f

/**
 * The longest a line of text stays on screen. A subtitle track in an MP4 file stores how long each
 * line lasts, but Media3 drops it and keeps a line until the next one comes. Every line is followed
 * by one that clears it, except the track's last, which would stay on screen to the end of the video.
 * Subtitle guidelines keep a line to a few seconds, so this is well above any real one.
 */
private const val MAX_LINE_DURATION_MS = 10_000L

/** How often a line's time on screen is checked against [MAX_LINE_DURATION_MS]. */
private val LineExpiryCheckInterval = 250.milliseconds

/**
 * Draws the player's current subtitles. Size it to the video area so that cues land where
 * the video expects them.
 *
 * Text cues are stacked at the bottom center. Bitmap cues (for example PGS or VobSub
 * subtitles) are drawn at the position and size the cue specifies.
 */
@OptIn(UnstableApi::class)
@Composable
fun Subtitles(player: Player, modifier: Modifier = Modifier) {
    var cues by remember(player) { mutableStateOf(player.currentCues.cues) }
    // Where the player was when the cues last changed, and whether the text has been on screen for
    // longer than a line is meant to be.
    var shownAtMs by remember(player) { mutableLongStateOf(player.currentPosition) }
    var expired by remember(player) { mutableStateOf(false) }
    LaunchedEffect(player) {
        player.listen { events ->
            if (events.contains(Player.EVENT_CUES)) {
                cues = currentCues.cues
                shownAtMs = currentPosition
                expired = false
            }
        }
    }
    // Measured in the video's own time, so a paused video keeps its line.
    LaunchedEffect(player, cues) {
        while (cues.isNotEmpty() && !expired) {
            if (player.currentPosition - shownAtMs > MAX_LINE_DURATION_MS) expired = true
            delay(LineExpiryCheckInterval)
        }
    }

    BoxWithConstraints(modifier) {
        cues.forEach { cue ->
            cue.bitmap?.let { BitmapCue(cue, it, maxWidth, maxHeight) }
        }

        // YouTube's WebVTT subtitles hold every cue twice, with the same timing and text, and
        // the player stacks the two. The same line twice says nothing more.
        val lines = if (expired) {
            emptyList()
        } else {
            cues.mapNotNull { cue -> cue.text?.toString()?.takeIf { it.isNotBlank() } }.distinct()
        }
        if (lines.isNotEmpty()) {
            val fontSize = with(LocalDensity.current) { (maxHeight * TEXT_SIZE_FRACTION).toSp() }
            Column(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(start = 16.dp, end = 16.dp, bottom = maxHeight * BOTTOM_PADDING_FRACTION),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                lines.forEach { line ->
                    Text(
                        text = line,
                        color = Color.White,
                        fontSize = fontSize,
                        lineHeight = fontSize * 1.2f,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .background(Color.Black.copy(alpha = 0.6f))
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    )
                }
            }
        }
    }
}

@OptIn(UnstableApi::class)
@Composable
private fun BitmapCue(cue: Cue, bitmap: Bitmap, boxWidth: Dp, boxHeight: Dp) {
    val image = remember(bitmap) { bitmap.asImageBitmap() }
    val density = LocalDensity.current

    val width = if (cue.size != Cue.DIMEN_UNSET) {
        boxWidth * cue.size
    } else {
        with(density) { bitmap.width.toDp() }
    }
    val height = if (cue.bitmapHeight != Cue.DIMEN_UNSET) {
        boxHeight * cue.bitmapHeight
    } else {
        width * (bitmap.height.toFloat() / bitmap.width)
    }
    val x = if (cue.position != Cue.DIMEN_UNSET) {
        boxWidth * cue.position - width * anchorFraction(cue.positionAnchor)
    } else {
        (boxWidth - width) / 2
    }
    val y = if (cue.line != Cue.DIMEN_UNSET && cue.lineType == Cue.LINE_TYPE_FRACTION) {
        boxHeight * cue.line - height * anchorFraction(cue.lineAnchor)
    } else {
        boxHeight * (1 - BOTTOM_PADDING_FRACTION) - height
    }

    Image(
        bitmap = image,
        contentDescription = null,
        contentScale = ContentScale.FillBounds,
        modifier = Modifier
            .offset(x, y)
            .size(width, height),
    )
}

/** Where along its own size a cue is anchored: start, middle or end. */
private fun anchorFraction(anchor: @Cue.AnchorType Int): Float = when (anchor) {
    Cue.ANCHOR_TYPE_MIDDLE -> 0.5f
    Cue.ANCHOR_TYPE_END -> 1f
    else -> 0f
}
