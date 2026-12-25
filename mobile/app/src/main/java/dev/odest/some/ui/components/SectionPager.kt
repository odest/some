package dev.odest.some.ui.components

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ShortNavigationBarDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.material3.ToggleButtonShapes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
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
 * Sections side by side in a pager, with a segmented switcher floating over the top. Swiping
 * and the buttons stay in step, and the page shown is saved.
 *
 * Each page fills the pager and scrolls under the switcher; its content should start
 * [SectionSwitcherAreaHeight] from the top, plus the height of [header] if there is one.
 *
 * @param contextualToolbar Replaces the switcher and pauses paging during selection.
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
    contextualToolbar: (@Composable () -> Unit)? = null,
    page: @Composable (index: Int) -> Unit,
) {
    val scope = rememberCoroutineScope()
    Box(modifier) {
        HorizontalPager(
            state = state,
            userScrollEnabled = contextualToolbar == null,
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
            Box(
                Modifier.fillMaxWidth().padding(start = EdgePadding, top = EdgePadding, end = EdgePadding),
                contentAlignment = Alignment.Center,
            ) {
                if (contextualToolbar != null) {
                    contextualToolbar()
                } else {
                    SectionSwitcher(
                        sections = sections,
                        // The page being settled on, so the switcher changes as soon as a swipe or tap commits.
                        selected = state.targetPage,
                        onSelect = { index -> scope.launch { state.animateScrollToPage(index) } },
                    )
                }
            }
        }
    }
}

/** The switchers are as wide as each other, unless a label takes more. */
private val SwitcherMinWidth = 224.dp
private val SwitcherInset = 4.dp
private val SectionButtonHeight = 48.dp

/** The room the floating switcher takes at the top, including its margins. */
val SectionSwitcherAreaHeight = (EdgePadding + SwitcherInset) * 2 + SectionButtonHeight

/**
 * Toggle buttons that switch between the sections, in a compact pill that floats over the content
 * like the navigation bar. The buttons stay round and squeeze while pressed.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SectionSwitcher(
    sections: List<PagerSection>,
    selected: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val buttonColors = ToggleButtonDefaults.colors(
        containerColor = Color.Transparent,
        contentColor = ShortNavigationBarDefaults.contentColor,
        // The same as the navigation bar's selected item, so the two read as a pair.
        checkedContainerColor = colors.secondaryContainer,
        checkedContentColor = colors.onSecondaryContainer,
    )
    val buttonShapes = ToggleButtonShapes(
        shape = CircleShape,
        pressedShape = ToggleButtonDefaults.pressedShape,
        checkedShape = CircleShape,
    )
    Box(modifier, contentAlignment = Alignment.Center) {
        Surface(
            modifier = Modifier.widthIn(min = SwitcherMinWidth).width(IntrinsicSize.Max),
            shape = CircleShape,
            color = ShortNavigationBarDefaults.containerColor,
            shadowElevation = FloatingControlElevation,
        ) {
            Row(Modifier.fillMaxWidth().padding(SwitcherInset)) {
                sections.forEachIndexed { index, section ->
                    ToggleButton(
                        checked = index == selected,
                        onCheckedChange = { onSelect(index) },
                        shapes = buttonShapes,
                        colors = buttonColors,
                        modifier = Modifier
                            .weight(1f)
                            .height(SectionButtonHeight)
                            .semantics { role = Role.RadioButton },
                    ) {
                        Icon(section.icon, contentDescription = null)
                        Spacer(Modifier.size(ToggleButtonDefaults.IconSpacing))
                        Text(stringResource(section.label), maxLines = 1)
                    }
                }
            }
        }
    }
}
