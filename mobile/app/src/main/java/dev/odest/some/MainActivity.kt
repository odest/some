package dev.odest.some

import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.view.View
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.odest.some.settings.AppSettings
import dev.odest.some.settings.ThemeMode
import dev.odest.some.share.SharedMedia
import dev.odest.some.share.mediaToPlay
import dev.odest.some.ui.SomeApp
import dev.odest.some.ui.theme.SomeTheme
import androidx.lifecycle.lifecycleScope
import androidx.glance.appwidget.updateAll
import dev.odest.some.widget.NowPlayingWidget
import dev.odest.some.widget.SearchWidget
import dev.odest.some.widget.publishWidgetPreviews
import dev.odest.some.media.SongCorrections
import dev.odest.some.recognition.RecognitionTileService
import dev.odest.some.transfer.Transfers
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {

    /** What a share asked to play and the app hasn't opened yet. */
    private var mediaToPlay by mutableStateOf<SharedMedia?>(null)

    /** Where a widget or a shortcut asked to open the app, until the app is there. */
    private var appEntry by mutableStateOf<AppEntry?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // A recreated activity gets its old intent again, which was already played.
        if (savedInstanceState == null) {
            mediaToPlay = intent.mediaToPlay()
            appEntry = intent.appEntry()
            intent.transfer()?.let { Transfers.opened.value = it }
        }
        lifecycleScope.launch { SongCorrections.finish(applicationContext) }
        lifecycleScope.launch { publishWidgetPreviews(applicationContext) }
        // Nothing else redraws Search: if the app was stopped while drawing it, as after an update,
        // it would be left loading. Now playing is redrawn by the player's state, which doesn't
        // change with the language, so both are redrawn here in the app's current language.
        lifecycleScope.launch { SearchWidget().updateAll(applicationContext) }
        lifecycleScope.launch { NowPlayingWidget().updateAll(applicationContext) }
        lifecycleScope.launch { publishAppShortcuts(applicationContext) }
        lifecycleScope.launch(Dispatchers.Default) { RecognitionTileService.updateAvailability(applicationContext) }
        val settings = AppSettings(this)
        setContent {
            // Nothing is drawn until the theme is read, so the app doesn't flash the other one.
            val themeMode by settings.themeMode.collectAsStateWithLifecycle(initialValue = null)
            val mode = themeMode ?: return@setContent
            val darkTheme = when (mode) {
                ThemeMode.SYSTEM -> isSystemInDarkTheme()
                ThemeMode.LIGHT -> false
                ThemeMode.DARK -> true
            }
            // The system bars' icons follow the app's theme, not the system's.
            DisposableEffect(darkTheme) {
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { darkTheme },
                    navigationBarStyle = SystemBarStyle.auto(LightScrim, DarkScrim) { darkTheme },
                )
                onDispose {}
            }
            SomeTheme(darkTheme = darkTheme) {
                SomeApp(
                    mediaToPlay = mediaToPlay,
                    onMediaPlayed = { mediaToPlay = null },
                    appEntry = appEntry,
                    onAppEntryOpened = { appEntry = null },
                )
            }
        }
    }

    /**
     * Has the renderer draw the whole window from scratch once, shortly after a rotation.
     *
     * On some devices, rotating while a screen is loading leaves the renderer skipping parts of
     * the window: thumbnails, shapes and whole lists stay blank until the app goes to the
     * background. The content itself is intact; a redraw from scratch brings it back, and a
     * hardware layer forces one.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val root = window.decorView
        root.postDelayed({
            root.setLayerType(View.LAYER_TYPE_HARDWARE, null)
            root.postDelayed({ root.setLayerType(View.LAYER_TYPE_NONE, null) }, RedrawLayerDurationMs)
        }, RedrawAfterRotationDelayMs)
    }

    /** A share, a widget or a shortcut tapped while the app is open reaches the running screen here. */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.mediaToPlay()?.let { mediaToPlay = it }
        intent.appEntry()?.let { appEntry = it }
        intent.transfer()?.let { Transfers.opened.value = it }
    }

    private companion object {
        // The scrims enableEdgeToEdge() puts behind a three-button navigation bar by default.
        val LightScrim = Color.argb(0xe6, 0xFF, 0xFF, 0xFF)
        val DarkScrim = Color.argb(0x80, 0x1b, 0x1b, 0x1b)

        // How long after a rotation the window is redrawn from scratch, and how long the layer
        // that forces it stays on.
        const val RedrawAfterRotationDelayMs = 500L
        const val RedrawLayerDurationMs = 100L
    }
}
