package dev.odest.some.widget

import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.ColorFilter
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalContext
import androidx.glance.LocalSize
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.PreviewSizeMode
import androidx.glance.appwidget.SizeMode
import androidx.compose.ui.unit.DpSize
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.appWidgetBackground
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import dev.odest.some.R

/** As tall as the app's search bar, and its round button beside it as wide. */
private val BarHeight = 56.dp

/** From the bar's ends to its icon, as in the app's search bar. */
private val BarIconInset = 16.dp

/** The narrowest the bar's "Search" gets before only its icon is left. */
private val BarTextMinWidth = 64.dp

/**
 * The app's search bar on the home screen: tapping it opens the Search tab ready to type, and the
 * round button beside it, as in the app, listens for a song to identify. Without a microphone the
 * button is left out, as the app leaves it out of the tab.
 */
class SearchWidget : GlanceAppWidget() {

    // The bar shows its text only where there is room for it.
    override val sizeMode: SizeMode = SizeMode.Exact

    override suspend fun provideGlance(context: Context, id: GlanceId) = provideSearch(context)

    // Drawn at the drop size, rather than at the smallest it resizes to, which leaves out the text.
    override val previewSizeMode: PreviewSizeMode = SizeMode.Responsive(setOf(DpSize(256.dp, BarHeight)))

    // The picker's preview is the widget itself, which shows nothing that changes.
    override suspend fun providePreview(context: Context, widgetCategory: Int) = provideSearch(context)

    private suspend fun provideSearch(context: Context): Nothing {
        val canRecognize = context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE)
        provideContent {
            SomeWidgetTheme { SearchContent(canRecognize) }
        }
    }
}

/** Registered in the manifest, where the home screen finds the widget. */
class SearchWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = SearchWidget()
}

@Composable
private fun SearchContent(canRecognize: Boolean) {
    val context = LocalContext.current
    val hint = context.getString(R.string.search_hint)
    val recognizeRoom = if (canRecognize) BarHeight + WidgetButtonGap else 0.dp
    val barWidth = LocalSize.current.width - recognizeRoom
    val showText = barWidth >= BarIconInset * 2 + WidgetIconSize + WidgetCoverToText + BarTextMinWidth
    // No background of its own: the bar and the button float on the wallpaper, as search widgets do.
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = GlanceModifier.fillMaxSize().appWidgetBackground(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalAlignment = if (showText) Alignment.Start else Alignment.CenterHorizontally,
            modifier = GlanceModifier
                .defaultWeight()
                .height(BarHeight)
                .background(GlanceTheme.colors.widgetBackground)
                .cornerRadius(WidgetRoundCorner)
                .clickable(actionStartActivity(WidgetEntry.SEARCH.intent(context)))
                .padding(horizontal = BarIconInset),
        ) {
            Image(
                provider = ImageProvider(R.drawable.ic_widget_search),
                // The text names the bar; without it, the icon does.
                contentDescription = if (showText) null else hint,
                colorFilter = ColorFilter.tint(GlanceTheme.colors.onSurfaceVariant),
                modifier = GlanceModifier.size(WidgetIconSize),
            )
            if (showText) {
                Spacer(GlanceModifier.width(WidgetCoverToText))
                // As the app's search bar placeholder, in `bodyLarge`.
                Text(
                    text = hint,
                    maxLines = 1,
                    style = TextStyle(color = GlanceTheme.colors.onSurfaceVariant, fontSize = 16.sp),
                )
            }
        }
        if (canRecognize) {
            Spacer(GlanceModifier.width(WidgetButtonGap))
            WidgetIconButton(
                icon = R.drawable.ic_widget_graphic_eq,
                contentDescription = context.getString(R.string.recognition_button),
                onClick = actionStartActivity(WidgetEntry.RECOGNIZE.intent(context)),
                container = GlanceTheme.colors.secondaryContainer,
                content = GlanceTheme.colors.onSecondaryContainer,
                corner = WidgetRoundCorner,
                modifier = GlanceModifier.size(BarHeight),
            )
        }
    }
}
