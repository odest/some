package dev.odest.some.ui.components

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SheetState
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable

/**
 * The state for a panel's bottom sheet, such as a menu or a list of choices. It opens straight to
 * the height of its content: by default a sheet taller than half the screen stops halfway first,
 * which on a short screen cuts the choices off. Content taller than the screen still scrolls.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberPanelSheetState(): SheetState = rememberBottomSheetState(
    initialValue = SheetValue.Hidden,
    enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
)
