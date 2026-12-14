package dev.odest.some.widget

import android.content.ComponentName
import android.content.Context
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.glance.GlanceId
import androidx.glance.action.ActionParameters
import androidx.glance.appwidget.action.ActionCallback
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import dev.odest.some.music.PlaybackService
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/** What a widget button asks the music service to do. */
enum class PlaybackCommand { PLAY_PAUSE, NEXT, PREVIOUS }

/** The [PlaybackCommand] a widget button sends, by name. */
val PlaybackCommandKey = ActionParameters.Key<String>("dev.odest.some.widget.COMMAND")

/**
 * Sends a widget button's [PlaybackCommand] to the music service through a MediaController, as the
 * player's own buttons and the system's media controls do.
 *
 * Glance creates it by reflection, so it must keep a constructor without arguments.
 */
class PlaybackActionCallback : ActionCallback {

    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        val command = parameters[PlaybackCommandKey]
            ?.let { name -> PlaybackCommand.entries.firstOrNull { it.name == name } }
            ?: return
        // The callback gets a broadcast receiver's context, which may not bind to a service.
        val app = context.applicationContext
        // The controller and the player it talks to live on the main thread.
        withContext(Dispatchers.Main) {
            val future = MediaController.Builder(
                app,
                SessionToken(app, ComponentName(app, PlaybackService::class.java)),
            ).buildAsync()
            try {
                val controller = suspendCancellableCoroutine { continuation ->
                    future.addListener(
                        {
                            try {
                                continuation.resume(future.get())
                            } catch (e: Exception) {
                                continuation.resumeWithException(e)
                            }
                        },
                        ContextCompat.getMainExecutor(app),
                    )
                }
                // The widget outlived the queue, such as after the system stopped the app: it
                // shows the empty state again once the service has started.
                if (controller.mediaItemCount == 0) return@withContext
                controller.run(command)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Couldn't reach the music service", e)
            } finally {
                // The commands are already on their way; the service keeps playing without it.
                MediaController.releaseFuture(future)
            }
        }
    }

    private fun Player.run(command: PlaybackCommand) {
        when (command) {
            PlaybackCommand.PLAY_PAUSE -> if (playWhenReady && playbackState != Player.STATE_ENDED) {
                pause()
            } else {
                // As the player's own button: a stopped queue loads again, an ended one restarts.
                if (playbackState == Player.STATE_IDLE) prepare()
                if (playbackState == Player.STATE_ENDED) seekToDefaultPosition()
                play()
            }
            PlaybackCommand.NEXT -> seekToNextMediaItem()
            // Back to the start of the song, or to the one before it near its start, as the button does.
            PlaybackCommand.PREVIOUS -> seekToPrevious()
        }
    }

    private companion object {
        const val TAG = "PlaybackActionCallback"
    }
}
