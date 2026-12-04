package dev.odest.remedia.ui.player

import android.content.ContentResolver
import android.content.pm.ActivityInfo
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.media3.common.MediaItem
import dev.odest.remedia.player.PlayerViewModel
import dev.odest.remedia.player.VideoPlayer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Full-screen playback of a video file on the device. */
@Composable
fun VideoPlayerScreen(
    uri: Uri,
    onBack: () -> Unit,
) {
    val contentResolver = LocalContext.current.contentResolver
    val title by produceState<String?>(initialValue = null, uri) {
        value = withContext(Dispatchers.IO) { contentResolver.displayName(uri) }
    }

    HideSystemBars()
    RotateWithSensor()

    FullScreenPlayer(mediaItem = MediaItem.fromUri(uri), title = title, onBack = onBack)
}

/**
 * Plays [mediaItem] in the full-screen [VideoPlayer]. Callers hide the system bars and set the
 * rotation with [HideSystemBars] and [RotateWithSensor].
 */
@Composable
internal fun FullScreenPlayer(
    mediaItem: MediaItem,
    title: String?,
    onBack: () -> Unit,
) {
    val viewModel: PlayerViewModel = viewModel(factory = PlayerViewModel.factory(mediaItem))
    val player = viewModel.player

    // Stop playing when the app goes to the background, but not when the activity is only being
    // recreated because the screen rotated.
    val activity = LocalActivity.current
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) {
        if (activity?.isChangingConfigurations != true) player.pause()
    }

    VideoPlayer(
        player = player,
        title = title,
        onBack = onBack,
        modifier = Modifier.fillMaxSize(),
    )
}

/** The file name of [uri] without its extension, or null if the provider doesn't report one. */
private fun ContentResolver.displayName(uri: Uri): String? =
    try {
        query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0)?.substringBeforeLast('.') else null
        }
    } catch (_: SecurityException) {
        // Read access to the picked video doesn't survive process death; the player shows the error.
        null
    }

/** Hides the status and navigation bars while in composition; a swipe from the edge shows them briefly. */
@Composable
internal fun HideSystemBars() {
    val window = LocalActivity.current?.window
    val view = LocalView.current
    DisposableEffect(window, view) {
        val controller = window?.let { WindowCompat.getInsetsController(it, view) }
        controller?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        controller?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { controller?.show(WindowInsetsCompat.Type.systemBars()) }
    }
}

/**
 * Turns the screen with the device while in composition, even when the system's auto-rotate
 * is off.
 */
@Composable
internal fun RotateWithSensor() {
    val activity = LocalActivity.current ?: return
    DisposableEffect(activity) {
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR
        onDispose {
            // A rotation recreates the activity; keep the setting so the new instance doesn't turn
            // back before it applies it again. The rest of the app follows the system setting.
            if (!activity.isChangingConfigurations) {
                activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
    }
}
