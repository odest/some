package dev.odest.some.widget

import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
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
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxHeight
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.Text
import dev.odest.some.R

/** The tallest the pill gets; a taller row leaves the rest of it to the wallpaper, as search widgets do. */
private val PillMaxHeight = 80.dp

/** From the pill's edge to the field and the button inside it, so they are concentric with it. */
private val PillPadding = 8.dp

/** From the field's start to its icon, and from the icon to its text. */
private val FieldIconInset = 20.dp
private val FieldIconToText = 12.dp

/** The narrowest the field's "Search" gets before only its icon is left. */
private val FieldTextMinWidth = 64.dp

/** The picker's preview size, a 4x1 widget on most phones. */
private val PreviewSize = DpSize(360.dp, PillMaxHeight)

/**
 * The app's search on the home screen: one pill holding a search field, which opens the Search tab
 * ready to type, and a round button that listens for a song to identify. Without a microphone the
 * button is left out, as the app leaves it out of the tab.
 */
class SearchWidget : GlanceAppWidget() {

    // The field shows its text only where there is room for it.
    override val sizeMode: SizeMode = SizeMode.Exact

    override suspend fun provideGlance(context: Context, id: GlanceId) = provideSearch(context)

    // Drawn at the drop size, rather than at the smallest it resizes to, which leaves out the text.
    override val previewSizeMode: PreviewSizeMode = SizeMode.Responsive(setOf(PreviewSize))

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
    val size = LocalSize.current
    val hint = context.getString(R.string.search_hint)
    val height = min(size.height, PillMaxHeight)
    val inner = height - PillPadding * 2
    val buttonRoom = if (canRecognize) inner + WidgetButtonGap else 0.dp
    val fieldWidth = size.width - PillPadding * 2 - buttonRoom
    val showText = fieldWidth >= FieldIconInset * 2 + WidgetIconSize + FieldIconToText + FieldTextMinWidth
    Box(contentAlignment = Alignment.Center, modifier = GlanceModifier.fillMaxSize()) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = GlanceModifier
                .fillMaxWidth()
                .height(height)
                .widgetContainer(corner = height / 2)
                .padding(PillPadding),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalAlignment = if (showText) Alignment.Start else Alignment.CenterHorizontally,
                modifier = GlanceModifier
                    .defaultWeight()
                    .fillMaxHeight()
                    .background(GlanceTheme.colors.secondaryContainer)
                    .cornerRadius(inner / 2)
                    .clickable(actionStartActivity(WidgetEntry.SEARCH.intent(context)))
                    .padding(horizontal = FieldIconInset),
            ) {
                Image(
                    provider = ImageProvider(R.drawable.ic_widget_search),
                    // The text names the field; without it, the icon does.
                    contentDescription = if (showText) null else hint,
                    colorFilter = ColorFilter.tint(GlanceTheme.colors.onSecondaryContainer),
                    modifier = GlanceModifier.size(WidgetIconSize),
                )
                if (showText) {
                    Spacer(GlanceModifier.width(FieldIconToText))
                    // As the app's search bar placeholder, in `bodyLarge`.
                    Text(
                        text = hint,
                        maxLines = 1,
                        style = widgetSupportingStyle(GlanceTheme.colors.onSecondaryContainer, 16.sp),
                    )
                }
            }
            if (canRecognize) {
                Spacer(GlanceModifier.width(WidgetButtonGap))
                WidgetIconButton(
                    icon = R.drawable.ic_widget_graphic_eq,
                    contentDescription = context.getString(R.string.recognition_button),
                    onClick = actionStartActivity(WidgetEntry.RECOGNIZE.intent(context)),
                    container = GlanceTheme.colors.primary,
                    content = GlanceTheme.colors.onPrimary,
                    corner = inner / 2,
                    // Round beside the field's text; without it, as wide as the field, so the
                    // pill has no empty part.
                    modifier = if (showText) {
                        GlanceModifier.size(inner)
                    } else {
                        GlanceModifier.defaultWeight().fillMaxHeight()
                    },
                )
            }
        }
    }
}
