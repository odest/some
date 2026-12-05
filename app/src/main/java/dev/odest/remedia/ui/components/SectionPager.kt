package dev.odest.remedia.ui.components

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** A section of a [SectionPager], as its switcher shows it. */
interface PagerSection {
    @get:StringRes val label: Int
    val icon: ImageVector
}

/**
 * Sections side by side in a pager, with connected toggle buttons for them floating over the top
 * in a toolbar. Swiping and the buttons stay in step, and the page shown is saved.
 *
 * Each page fills the pager and scrolls under the switcher; its content should start
 * [SectionSwitcherAreaHeight] from the top, plus the height of [header] if there is one.
 *
 * @param header Floats above the switcher, such as a search bar.
 * @param headerOffset How far, in pixels, the header and the switcher are moved up, read while
 *   placing them so it can change every frame without recomposing.
 */
@Composable
fun SectionPager(
    sections: List<PagerSection>,
    modifier: Modifier = Modifier,
    state: PagerState = rememberPagerState { sections.size },
    header: (@Composable () -> Unit)? = null,
    headerOffset: () -> Int = { 0 },
    page: @Composable (index: Int) -> Unit,
) {
    val scope = rememberCoroutineScope()
    Box(modifier) {
        HorizontalPager(
            state = state,
            key = { index -> sections[index].label },
            modifier = Modifier.fillMaxSize(),
        ) { index ->
            page(index)
        }
        Column(
            Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .offset { IntOffset(0, -headerOffset()) },
        ) {
            header?.invoke()
            SectionSwitcher(
                sections = sections,
                // The page being settled on, so the switcher changes as soon as a swipe or tap commits.
                selected = state.targetPage,
                onSelect = { index -> scope.launch { state.animateScrollToPage(index) } },
                modifier = Modifier
                    .fillMaxWidth()
                    // As far from the status bar, or the header, as from the sides.
                    .padding(start = SwitcherEdgeMargin, top = SwitcherEdgeMargin, end = SwitcherEdgeMargin),
            )
        }
    }
}

/** The switcher's distance from the sides and the status bar, and from the content below it. */
private val SwitcherEdgeMargin = 16.dp

/** The room the floating switcher takes at the top, which a page's content starts below. */
val SectionSwitcherAreaHeight = SwitcherEdgeMargin + FloatingToolbarDefaults.ContainerSize + SwitcherEdgeMargin

/**
 * Connected toggle buttons that switch between the sections, in a floating toolbar whose
 * container and shadow set it apart from the content scrolling underneath.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SectionSwitcher(
    sections: List<PagerSection>,
    selected: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    HorizontalFloatingToolbar(
        expanded = true,
        colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors(),
        modifier = modifier,
    ) {
        sections.forEachIndexed { index, section ->
            if (index > 0) Spacer(Modifier.width(ButtonGroupDefaults.ConnectedSpaceBetween))
            ToggleButton(
                checked = index == selected,
                onCheckedChange = { onSelect(index) },
                shapes = when (index) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    sections.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
                modifier = Modifier
                    .weight(1f)
                    .semantics { role = Role.RadioButton },
            ) {
                Icon(section.icon, contentDescription = null)
                Spacer(Modifier.size(ToggleButtonDefaults.IconSpacing))
                Text(stringResource(section.label))
            }
        }
    }
}
