package dev.odest.some.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Sort
import androidx.compose.material.icons.automirrored.filled.ViewList
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.R
import dev.odest.some.library.CollectionSort
import dev.odest.some.library.DeviceGroupKind
import dev.odest.some.library.GroupSort
import dev.odest.some.library.KeptVideoSort
import dev.odest.some.library.ListLayout
import dev.odest.some.library.ListOptions
import dev.odest.some.library.ListOrder
import dev.odest.some.library.OrderedList
import dev.odest.some.library.SongSort
import dev.odest.some.library.SortKey
import dev.odest.some.library.SubscriptionSort
import dev.odest.some.library.VideoSort
import dev.odest.some.ui.components.SheetTitle
import dev.odest.some.ui.components.rememberPanelSheetState
import dev.odest.some.ui.components.sheetChoices
import kotlinx.coroutines.launch

/**
 * A list's order as kept on the device, and how to change it.
 *
 * @property order The order, or null until it has been read, so the list doesn't show in one order
 *   and then jump to another.
 */
internal class ListOrderState<T : SortKey>(val order: ListOrder<T>?, val onOrder: (ListOrder<T>) -> Unit)

/** The order kept for [list], one of [sorts], starting as [default]. */
@Composable
internal fun <T> rememberListOrder(list: OrderedList, sorts: List<T>, default: ListOrder<T>): ListOrderState<T>
    where T : Enum<T>, T : SortKey {
    val context = LocalContext.current
    val options = remember(context) { ListOptions(context) }
    val flow = remember(options, list) { options.order(list, sorts, default) }
    val order by flow.collectAsStateWithLifecycle(initialValue = null)
    val scope = rememberCoroutineScope()
    return ListOrderState(order) { scope.launch { options.setOrder(list, it) } }
}

/**
 * A list's controls at the end of its header: its order, and when [layout] is given, whether it
 * shows as rows or a grid. Each is an icon button without a container, their touch targets side by
 * side with no gap, so the icons read as one set.
 */
@Composable
internal fun <T : SortKey> ListControls(
    sorts: List<T>,
    order: ListOrder<T>,
    sortLabel: @Composable (T) -> String,
    onOrder: (ListOrder<T>) -> Unit,
    layout: ListLayout? = null,
    onLayout: (ListLayout) -> Unit = {},
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        SortButton(sorts, order, sortLabel, onOrder)
        layout?.let { LayoutButton(it, onLayout) }
    }
}

/** Opens a panel of the orders a list can be in. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun <T : SortKey> SortButton(
    sorts: List<T>,
    order: ListOrder<T>,
    label: @Composable (T) -> String,
    onOrder: (ListOrder<T>) -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(false) }
    IconButton(onClick = { open = true }, shapes = IconButtonDefaults.shapes()) {
        Icon(Icons.AutoMirrored.Filled.Sort, contentDescription = stringResource(R.string.list_sort))
    }
    if (open) SortSheet(sorts, order, label, onOrder, onDismiss = { open = false })
}

/**
 * The orders a list can be in, the chosen one with an arrow for which way it runs. Picking another
 * closes the panel; picking the chosen one again turns it the other way and leaves the panel open,
 * so the arrow shows the change.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun <T : SortKey> SortSheet(
    sorts: List<T>,
    order: ListOrder<T>,
    label: @Composable (T) -> String,
    onOrder: (ListOrder<T>) -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberPanelSheetState()
    val scope = rememberCoroutineScope()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        SheetTitle(stringResource(R.string.list_sort))
        Column(
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            modifier = Modifier.sheetChoices(),
        ) {
            sorts.forEachIndexed { index, sort ->
                val isSelected = sort == order.sort
                SegmentedListItem(
                    selected = isSelected,
                    onClick = {
                        if (isSelected) {
                            onOrder(order.copy(reversed = !order.reversed))
                        } else {
                            onOrder(ListOrder(sort))
                            scope.launch { sheetState.hide() }.invokeOnCompletion { onDismiss() }
                        }
                    },
                    shapes = ListItemDefaults.segmentedShapes(index, sorts.size),
                    colors = ListItemDefaults.segmentedColors(),
                    leadingContent = { RadioButton(selected = isSelected, onClick = null) },
                    trailingContent = if (isSelected) {
                        {
                            Icon(
                                imageVector = if (order.descending) Icons.Filled.ArrowDownward else Icons.Filled.ArrowUpward,
                                contentDescription = stringResource(
                                    if (order.descending) R.string.list_sort_descending else R.string.list_sort_ascending,
                                ),
                            )
                        }
                    } else {
                        null
                    },
                ) {
                    Text(label(sort))
                }
            }
        }
    }
}

/** Switches a list between rows and a grid; its icon shows the layout a tap turns to. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun LayoutButton(layout: ListLayout, onLayout: (ListLayout) -> Unit) {
    val next = if (layout == ListLayout.LIST) ListLayout.GRID else ListLayout.LIST
    IconButton(onClick = { onLayout(next) }, shapes = IconButtonDefaults.shapes()) {
        if (next == ListLayout.GRID) {
            Icon(Icons.Filled.GridView, contentDescription = stringResource(R.string.list_show_grid))
        } else {
            Icon(Icons.AutoMirrored.Filled.ViewList, contentDescription = stringResource(R.string.list_show_list))
        }
    }
}

@Composable
internal fun songSortLabel(sort: SongSort): String = stringResource(
    when (sort) {
        SongSort.RECENT -> R.string.list_sort_recent
        SongSort.TITLE -> R.string.list_sort_title
        SongSort.ARTIST -> R.string.list_sort_artist
        SongSort.LENGTH -> R.string.list_sort_length
    },
)

@Composable
internal fun videoSortLabel(sort: VideoSort): String = stringResource(
    when (sort) {
        VideoSort.RECENT -> R.string.list_sort_recent
        VideoSort.TITLE -> R.string.list_sort_title
        VideoSort.SIZE -> R.string.list_sort_size
        VideoSort.LENGTH -> R.string.list_sort_length
    },
)

@Composable
internal fun keptVideoSortLabel(sort: KeptVideoSort): String = stringResource(
    when (sort) {
        KeptVideoSort.RECENT -> R.string.list_sort_recent
        KeptVideoSort.TITLE -> R.string.list_sort_title
        KeptVideoSort.CHANNEL -> R.string.list_sort_channel
        KeptVideoSort.LENGTH -> R.string.list_sort_length
    },
)

/** An album's name is its title; an artist's or a folder's is its name. */
@Composable
internal fun groupSortLabel(kind: DeviceGroupKind, sort: GroupSort): String = stringResource(
    when (sort) {
        GroupSort.RECENT -> R.string.list_sort_recent
        GroupSort.NAME -> if (kind == DeviceGroupKind.ALBUM) R.string.list_sort_title else R.string.list_sort_name
    },
)

@Composable
internal fun collectionSortLabel(sort: CollectionSort): String = stringResource(
    when (sort) {
        CollectionSort.RECENT -> R.string.list_sort_recent
        CollectionSort.TITLE -> R.string.list_sort_title
    },
)

@Composable
internal fun subscriptionSortLabel(sort: SubscriptionSort): String = stringResource(
    when (sort) {
        SubscriptionSort.LAST_UPLOAD -> R.string.list_sort_last_upload
        SubscriptionSort.NAME -> R.string.list_sort_name
    },
)
