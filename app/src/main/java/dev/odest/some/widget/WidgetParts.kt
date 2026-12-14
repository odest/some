package dev.odest.some.widget

import android.os.Build
import androidx.annotation.DrawableRes
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.expressiveLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.ColorFilter
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.action.Action
import androidx.glance.action.clickable
import androidx.glance.appwidget.appWidgetBackground
import androidx.glance.appwidget.cornerRadius
import androidx.glance.background
import androidx.glance.color.DynamicThemeColorProviders
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.size
import androidx.glance.material3.ColorProviders
import androidx.glance.semantics.contentDescription
import androidx.glance.semantics.semantics
import androidx.glance.text.FontWeight
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider

/** Padding inside a widget, from its edge to its content. */
internal val WidgetPadding = 12.dp

/** The smallest a button gets, so it stays a comfortable touch target. */
internal val WidgetButtonSize = 48.dp

/** The space between buttons side by side. */
internal val WidgetButtonGap = 8.dp

/** From a cover or a leading icon to the text beside it, as in the app's rows. */
internal val WidgetCoverToText = 16.dp

internal val WidgetIconSize = 24.dp

/** A fully round shape, for circles and pills. */
internal val WidgetRoundCorner = 100.dp

/** The rounded square the play button becomes while playing, as Material 3 Expressive's toggle buttons do. */
internal val WidgetSquareCorner = 16.dp

/** Before Android 12, which follows the wallpaper's colors, the widgets use the app's own. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
private val FallbackColors = ColorProviders(light = expressiveLightColorScheme(), dark = darkColorScheme())

/** The app's Material 3 colors, from the wallpaper where the system offers them, as the app does. */
@Composable
internal fun SomeWidgetTheme(content: @Composable () -> Unit) {
    GlanceTheme(
        colors = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) DynamicThemeColorProviders else FallbackColors,
        content = content,
    )
}

/** The widget's container: the system's widget background color and its corner radius. */
@Composable
internal fun GlanceModifier.widgetContainer(): GlanceModifier = fillMaxSize()
    .appWidgetBackground()
    .background(GlanceTheme.colors.widgetBackground)
    .systemCorner(outer = true)

/**
 * Rounds the corners as the home screen does its widgets, [outer] for the widget itself and
 * otherwise for what sits inside it, so the two line up. Android 12 added both radii; before it
 * corners can't be rounded at all.
 */
internal fun GlanceModifier.systemCorner(outer: Boolean = false): GlanceModifier =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        cornerRadius(
            if (outer) android.R.dimen.system_app_widget_background_radius else android.R.dimen.system_app_widget_inner_radius,
        )
    } else {
        this
    }

/** A row title, as the app's `titleMedium`. */
@Composable
internal fun widgetTitleStyle() = TextStyle(
    color = GlanceTheme.colors.onSurface,
    fontSize = 16.sp,
    fontWeight = FontWeight.Medium,
)

/** The line under a row title, as the app's `bodyMedium` in `onSurfaceVariant`. */
@Composable
internal fun widgetSupportingStyle() = TextStyle(
    color = GlanceTheme.colors.onSurfaceVariant,
    fontSize = 14.sp,
)

/**
 * An icon button in a filled container of [corner] radius, at least [WidgetButtonSize] tall and
 * wide. A disabled one dims its icon and does nothing.
 */
@Composable
internal fun WidgetIconButton(
    @DrawableRes icon: Int,
    contentDescription: String,
    onClick: Action,
    container: ColorProvider,
    content: ColorProvider,
    corner: Dp,
    modifier: GlanceModifier = GlanceModifier.size(WidgetButtonSize),
    enabled: Boolean = true,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .background(container)
            .cornerRadius(corner)
            .semantics { this.contentDescription = contentDescription }
            .let { if (enabled) it.clickable(onClick) else it },
    ) {
        Image(
            provider = ImageProvider(icon),
            contentDescription = null,
            colorFilter = ColorFilter.tint(if (enabled) content else GlanceTheme.colors.outline),
            modifier = GlanceModifier.size(WidgetIconSize),
        )
    }
}
