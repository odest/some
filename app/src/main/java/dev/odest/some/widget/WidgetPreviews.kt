package dev.odest.some.widget

import android.content.Context
import android.os.Build
import android.util.Log
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import kotlin.reflect.KClass

private val Context.widgetDataStore: DataStore<Preferences> by preferencesDataStore(name = "widgets")

private val PublishedPreviewsKey = intPreferencesKey("published_previews")

/** Raised whenever a widget's preview changes, so the picker gets the new one after an update. */
private const val PreviewsVersion = 1

private val Receivers: List<KClass<out GlanceAppWidgetReceiver>> =
    listOf(NowPlayingWidgetReceiver::class, SearchWidgetReceiver::class)

/**
 * Gives the widget picker a preview of each widget drawn from its own layout, from Android 15,
 * which keeps it. Older versions show the preview image in the widget's info instead. The
 * previews are published once per [PreviewsVersion]; the system limits how often they may be, so
 * ones it refused are tried again on the next launch.
 */
suspend fun publishWidgetPreviews(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) return
    val store = context.applicationContext.widgetDataStore
    if (store.data.first()[PublishedPreviewsKey] == PreviewsVersion) return
    val published = withContext(Dispatchers.Default) {
        val glance = GlanceAppWidgetManager(context)
        Receivers.all { receiver ->
            val result = glance.setWidgetPreviews(receiver)
            if (result != GlanceAppWidgetManager.SET_WIDGET_PREVIEWS_RESULT_SUCCESS) {
                Log.w("Some", "The preview of ${receiver.simpleName} was rate-limited")
            }
            result == GlanceAppWidgetManager.SET_WIDGET_PREVIEWS_RESULT_SUCCESS
        }
    }
    if (published) store.edit { it[PublishedPreviewsKey] = PreviewsVersion }
}
