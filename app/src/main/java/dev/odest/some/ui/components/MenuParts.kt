package dev.odest.some.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

// What every long-press menu shares: the thing it is for on top, then its choices.

/** The art of a song or a square collection at the top of its menu. */
val MenuArtSize = 64.dp

/** The art of a video or a horizontal playlist at the top of its menu, 16:9. */
val MenuArtWideWidth = 112.dp

/**
 * The top of a menu: [art], then the [title] and [subtitle] beside it, as a row in the lists
 * shows them.
 */
@Composable
fun MenuHeader(title: String, subtitle: String?, art: @Composable () -> Unit) {
    Row(
        modifier = Modifier.padding(horizontal = SheetTitleHorizontalPadding, vertical = SheetTitleVerticalPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        art()
        Spacer(Modifier.width(RowLeadingGap))
        Column {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            subtitle?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** A panel's title, above its choices or fields. */
@Composable
fun SheetTitle(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.titleLarge,
        modifier = Modifier.padding(horizontal = SheetTitleHorizontalPadding, vertical = SheetTitleVerticalPadding),
    )
}

/**
 * A panel's choices below its header: as far from the sides as a page's content, room below the
 * last one, and scrolling on a short screen, where they don't all fit under the header.
 */
@Composable
fun Modifier.sheetChoices(): Modifier = verticalScroll(rememberScrollState()).padding(
    start = SheetContentHorizontalPadding,
    end = SheetContentHorizontalPadding,
    top = SheetContentTopPadding,
    bottom = SheetBottomPadding,
)
