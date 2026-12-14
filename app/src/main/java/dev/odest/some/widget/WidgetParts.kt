package dev.odest.some.widget

import android.os.Build
import androidx.annotation.DrawableRes
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.expressiveLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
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
import androidx.glance.layout.size
import androidx.glance.material3.ColorProviders
import androidx.glance.semantics.contentDescription
import androidx.glance.semantics.semantics
import androidx.glance.text.FontWeight
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import dev.odest.some.R

/** The smallest a button gets in either direction, so it stays a comfortable touch target. */
internal val WidgetButtonSize = 48.dp

/** The space between buttons side by side. */
internal val WidgetButtonGap = 8.dp

internal val WidgetIconSize = 24.dp

/**
 * The tallest a one-row pill widget gets, the same for every widget so they line up; a taller row
 * leaves the rest of it to the wallpaper, as search widgets do.
 */
internal val WidgetPillMaxHeight = 80.dp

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

/**
 * The widget's container in the system's widget background color: rounded as the home screen
 * rounds its widgets, or by [corner] for a pill-shaped one.
 */
@Composable
internal fun GlanceModifier.widgetContainer(corner: Dp? = null): GlanceModifier = this
    .appWidgetBackground()
    .background(GlanceTheme.colors.widgetBackground)
    .let { if (corner != null) it.cornerRadius(corner) else it.systemCorner(outer = true) }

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

/** A title, as the app's `titleMedium`, or `titleLarge` at [fontSize] 22 sp. */
internal fun widgetTitleStyle(color: ColorProvider, fontSize: TextUnit = 16.sp) = TextStyle(
    color = color,
    fontSize = fontSize,
    fontWeight = FontWeight.Medium,
)

/** The line under a title, as the app's `bodyMedium`, or `bodyLarge` at [fontSize] 16 sp. */
internal fun widgetSupportingStyle(color: ColorProvider, fontSize: TextUnit = 14.sp) = TextStyle(
    color = color,
    fontSize = fontSize,
)

/**
 * An icon in a filled container of [corner] radius, sized by [modifier]. A disabled one shows its
 * icon in [disabledContent] and does nothing.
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
    disabledContent: ColorProvider = GlanceTheme.colors.outline,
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
            colorFilter = ColorFilter.tint(if (enabled) content else disabledContent),
            modifier = GlanceModifier.size(WidgetIconSize),
        )
    }
}

/** A music note in a filled container, where there is no cover to show. */
@Composable
internal fun NoteTile(
    container: ColorProvider,
    content: ColorProvider,
    corner: Dp?,
    modifier: GlanceModifier,
    iconSize: Dp = WidgetIconSize,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .background(container)
            .let { if (corner != null) it.cornerRadius(corner) else it.systemCorner() },
    ) {
        Image(
            provider = ImageProvider(R.drawable.ic_widget_music_note),
            contentDescription = null,
            colorFilter = ColorFilter.tint(content),
            modifier = GlanceModifier.size(iconSize),
        )
    }
}
