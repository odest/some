package dev.odest.some.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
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

/**
 * The end of a paged list: a loading indicator while the next page loads, or what went wrong with
 * a retry button below it.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadMoreFooter(failed: Boolean, onRetry: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(EdgePadding),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(ItemGap),
    ) {
        if (failed) {
            Text(
                text = stringResource(R.string.load_error_message),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            Button(onClick = onRetry) {
                Text(stringResource(R.string.retry))
            }
        } else {
            LoadingIndicator()
        }
    }
}

private val FirstShape = RoundedCornerShape(ContainerCorner, ContainerCorner, SegmentInnerCorner, SegmentInnerCorner)
private val LastShape = RoundedCornerShape(SegmentInnerCorner, SegmentInnerCorner, ContainerCorner, ContainerCorner)
private val MiddleShape = RoundedCornerShape(SegmentInnerCorner)
private val OnlyShape = RoundedCornerShape(ContainerCorner)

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
