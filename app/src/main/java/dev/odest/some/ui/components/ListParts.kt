package dev.odest.some.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import dev.odest.some.R

internal val ShortTextPadding = 12.dp
internal val ShortDetailsGap = 4.dp

/**
 * The widest a page of rows gets, such as the settings or the subscriptions. On a wide window the
 * rows stay this wide in the middle rather than stretching from edge to edge. The same as the
 * widest a Material bottom sheet gets, so the sheets opened from those rows line up with them.
 */
val ListMaxWidth = 640.dp

/** The end of a paged list: a loading indicator while the next page loads, or a retry button. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadMoreFooter(failed: Boolean, onRetry: () -> Unit) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (failed) {
            Button(onClick = onRetry) {
                Text(stringResource(R.string.retry))
            }
        } else {
            LoadingIndicator()
        }
    }
}

private val OuterCorner = 24.dp
private val InnerCorner = 4.dp
private val FirstShape = RoundedCornerShape(OuterCorner, OuterCorner, InnerCorner, InnerCorner)
private val LastShape = RoundedCornerShape(InnerCorner, InnerCorner, OuterCorner, OuterCorner)
private val MiddleShape = RoundedCornerShape(InnerCorner)
private val OnlyShape = RoundedCornerShape(OuterCorner)

/**
 * The shape of row [index] of [count] in a segmented list, where the rows form one group:
 * rounded at its ends, with tight corners between the rows.
 */
fun segmentedShape(index: Int, count: Int): Shape = when {
    count == 1 -> OnlyShape
    index == 0 -> FirstShape
    index == count - 1 -> LastShape
    else -> MiddleShape
}

private val BadgeHorizontalPadding = 8.dp
private val BadgeVerticalPadding = 4.dp

/**
 * A small red label on a thumbnail, such as "LIVE". It takes the length badge's place, so it has
 * the same shape and padding; pass the [style] that badge uses where this one is shown.
 */
@Composable
fun LiveBadge(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = MaterialTheme.typography.labelSmall,
) {
    Surface(
        modifier = modifier,
        color = MaterialTheme.colorScheme.error,
        contentColor = MaterialTheme.colorScheme.onError,
        shape = MaterialTheme.shapes.small,
    ) {
        Text(
            text = text,
            style = style,
            modifier = Modifier.padding(horizontal = BadgeHorizontalPadding, vertical = BadgeVerticalPadding),
        )
    }
}
