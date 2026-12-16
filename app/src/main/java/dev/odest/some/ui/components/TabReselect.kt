package dev.odest.some.ui.components

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow

/**
 * Emits when the tab showing is tapped again in the navigation, while no page is open over it.
 * Outside a tab it never emits.
 */
val LocalTabReselected = staticCompositionLocalOf<Flow<Unit>> { emptyFlow() }

/** Scrolls [state] back to the top when its tab is tapped again. */
@Composable
fun ScrollToTopOnReselect(state: LazyGridState) {
    val reselected = LocalTabReselected.current
    LaunchedEffect(reselected, state) {
        reselected.collect { state.animateScrollToItem(0) }
    }
}

/** Scrolls [state] back to the top when its tab is tapped again. */
@Composable
fun ScrollToTopOnReselect(state: LazyListState) {
    val reselected = LocalTabReselected.current
    LaunchedEffect(reselected, state) {
        reselected.collect { state.animateScrollToItem(0) }
    }
}

/** Scrolls [state] back to the top when its tab is tapped again. */
@Composable
fun ScrollToTopOnReselect(state: ScrollState) {
    val reselected = LocalTabReselected.current
    LaunchedEffect(reselected, state) {
        reselected.collect { state.animateScrollTo(0) }
    }
}
