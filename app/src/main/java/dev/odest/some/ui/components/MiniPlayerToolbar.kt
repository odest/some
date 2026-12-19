package dev.odest.some.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/**
 * The bar floating above the navigation bar: a Material 3 Expressive floating toolbar holding the
 * mini player, with a floating action button beside it. With nothing playing the toolbar slides
 * away and only the button shows.
 *
 * The toolbar's own FAB slot sizes the button itself, smaller than the toolbar while expanded and
 * larger when collapsed. Laid out side by side here instead, the button keeps one size, as tall
 * as the toolbar, so the two line up.
 *
 * Without a button the toolbar takes the whole width, and with neither it takes no room at all, so
 * the lists above it run to the navigation bar.
 *
 * @param expanded Whether something is playing, so the toolbar shows [content].
 * @param floatingActionButton The button beside the toolbar, or null for none.
 * @param content The mini player. It gets a modifier that makes it fill the toolbar.
 */
@Composable
fun MiniPlayerToolbar(
    expanded: Boolean,
    floatingActionButton: (@Composable () -> Unit)?,
    modifier: Modifier = Modifier,
    content: @Composable (Modifier) -> Unit,
) {
    val toolbar = remember { MutableTransitionState(expanded) }
    toolbar.targetState = expanded
    // Still there while it slides away, so it isn't cut off.
    val toolbarShown = toolbar.currentState || toolbar.targetState
    if (!toolbarShown && floatingActionButton == null) return

    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(start = FloatingToolbarDefaults.ScreenOffset, end = FloatingToolbarDefaults.ScreenOffset, bottom = ItemGap)
            // On a wide window, as wide as a page of rows and centred, so it lines up with them.
            .wrapContentWidth()
            .widthIn(max = ListMaxWidth)
            .fillMaxWidth()
            // The toolbar would otherwise stretch to the height it is offered.
            .height(FloatingToolbarDefaults.ContainerSize),
        horizontalArrangement = Arrangement.spacedBy(ToolbarToFabGap, Alignment.End),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AnimatedVisibility(
            visibleState = toolbar,
            enter = FloatingToolbarDefaults.horizontalEnterTransition(expandFrom = Alignment.End),
            exit = FloatingToolbarDefaults.horizontalExitTransition(shrinkTowards = Alignment.End),
            modifier = Modifier.weight(1f),
        ) {
            HorizontalFloatingToolbar(
                expanded = true,
                // Vibrant, like the library's section switcher, so it stands out from the page.
                colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors(),
                // The mini player pads itself, so its whole area responds to a tap.
                contentPadding = PaddingValues(0.dp),
                // As the toolbar has beside a FAB, to lift it off the list scrolling underneath.
                expandedShadowElevation = FloatingToolbarDefaults.ContainerExpandedElevationWithFab,
                modifier = Modifier.fillMaxWidth(),
            ) {
                content(Modifier.weight(1f))
            }
        }
        if (floatingActionButton != null) {
            Box(Modifier.size(FloatingToolbarDefaults.ContainerSize)) {
                floatingActionButton()
            }
        }
    }
}

/** The gap the toolbar leaves before its own FAB. */
private val ToolbarToFabGap = ItemGap
