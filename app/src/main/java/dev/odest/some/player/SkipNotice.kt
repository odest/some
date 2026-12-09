package dev.odest.some.player

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import dev.odest.some.R
import dev.odest.some.youtube.SkipSegment
import kotlinx.coroutines.delay
import kotlin.time.Duration.Companion.seconds

/** How long the notice offers to undo a skip. */
private val SkipNoticeDuration = 3.seconds

/** Space between the notice's text and its edge; the undo button brings its own. */
private val NoticeStartPadding = 16.dp
private val NoticeEndPadding = 4.dp

/**
 * A pill naming what was just skipped, with a button to undo it. It shows while there is a
 * [notice], and asks to be dismissed through [onTimeout] after a few seconds.
 */
@Composable
internal fun SkipNoticePill(
    notice: SkipNotice?,
    onUndo: () -> Unit,
    onTimeout: (id: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    // Keeps the last notice on screen while it fades away.
    var shown by remember { mutableStateOf(notice) }
    if (notice != null) shown = notice
    notice?.let { LaunchedEffect(it.id) { delay(SkipNoticeDuration); onTimeout(it.id) } }

    AnimatedVisibility(
        visible = notice != null,
        modifier = modifier,
        enter = fadeIn() + scaleIn(initialScale = 0.8f),
        exit = fadeOut() + scaleOut(targetScale = 0.8f),
    ) {
        val segment = shown?.segment ?: return@AnimatedVisibility
        Surface(
            shape = CircleShape,
            color = MaterialTheme.colorScheme.inverseSurface,
            contentColor = MaterialTheme.colorScheme.inverseOnSurface,
        ) {
            Row(
                modifier = Modifier.padding(start = NoticeStartPadding, end = NoticeEndPadding),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = stringResource(segment.category.skippedText()),
                    style = MaterialTheme.typography.labelLarge,
                )
                TextButton(
                    onClick = onUndo,
                    colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.inversePrimary),
                ) {
                    Text(stringResource(R.string.player_skip_undo))
                }
            }
        }
    }
}

private fun SkipSegment.Category.skippedText(): Int = when (this) {
    SkipSegment.Category.SPONSOR -> R.string.player_skipped_sponsor
    SkipSegment.Category.SELF_PROMOTION -> R.string.player_skipped_self_promotion
    SkipSegment.Category.INTERACTION -> R.string.player_skipped_interaction
}
