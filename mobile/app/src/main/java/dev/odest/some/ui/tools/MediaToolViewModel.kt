package dev.odest.some.ui.tools

import android.app.Application
import android.net.Uri
import android.util.Log
import androidx.annotation.StringRes
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.R
import dev.odest.some.core.MediaException
import dev.odest.some.core.MediaKeep
import dev.odest.some.core.MediaWork
import dev.odest.some.media.MediaFailure
import dev.odest.some.media.MediaPreview
import dev.odest.some.media.MediaTool
import dev.odest.some.media.MediaTrouble
import dev.odest.some.media.MediaTroubleException
import dev.odest.some.media.NewMedia
import dev.odest.some.media.OpenMedia
import dev.odest.some.media.Span
import dev.odest.some.media.framesOf
import dev.odest.some.media.loudnessOf
import dev.odest.some.media.openMedia
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** How many frames of a video its timeline has, and how high they are, in pixels. */
internal const val TIMELINE_FRAMES = 16
private const val FRAME_HEIGHT = 160

/** In how many parts a song's loudness is measured. */
private const val LOUDNESS_PARTS = 240

private const val PROGRESS_INTERVAL_MS = 100L

/** What the timeline takes hold of. */
internal enum class Grip { START, END, PLACE }

/** What the timeline is drawn with, as far as it is known. */
@Stable
internal class MediaLook {
    /** Frames of a video from its start to its end. */
    val frames = mutableStateListOf<ImageBitmap?>().apply { repeat(TIMELINE_FRAMES) { add(null) } }

    /** How loud a song is in each of its parts, from 0 to 1. */
    var loudness by mutableStateOf(FloatArray(0))
}

/**
 * Something being made of a file.
 *
 * @property sound Which of the sounds of a video is taken, by its place among them.
 * @property progress How much of the new file is written, from 0 to 1, or null while none is.
 * @property made The new file, until something else is chosen.
 */
internal data class MediaJob(
    val tool: MediaTool,
    val media: OpenMedia,
    val span: Span,
    val look: MediaLook,
    val sound: Int = 0,
    val progress: Float? = null,
    val made: NewMedia? = null,
    val failure: MediaFailure? = null,
) {
    /** Whether something would be lost with it. */
    val isBegun get() = progress != null || !span.isWhole || sound != 0

    /** Whether there is something to make. */
    val canMake get() = progress == null && (tool != MediaTool.CUT || !span.isWhole)
}

/**
 * The tools that make a new file of one of the user's songs or videos: what is open in them, its
 * preview, and writing the new one. What was begun stays while the app is open, until another tool
 * is used or the new file is there. A file that was only opened goes with the page.
 */
internal class MediaToolViewModel(application: Application) : AndroidViewModel(application) {

    private val _job = MutableStateFlow<MediaJob?>(null)
    val job: StateFlow<MediaJob?> = _job.asStateFlow()

    private val _opening = MutableStateFlow(false)

    /** Whether it is being found out what is in a file. */
    val opening: StateFlow<Boolean> = _opening.asStateFlow()

    private val _troubles = Channel<MediaTrouble>(Channel.CONFLATED)

    /** Why a file that was chosen can't be opened. */
    val troubles: Flow<MediaTrouble> = _troubles.receiveAsFlow()

    /** Plays what is open, while the page is on screen. */
    var preview: MediaPreview? by mutableStateOf(null)
        private set

    private var openJob: Job? = null
    private var lookJob: Job? = null
    private var makeJob: Job? = null

    /** Where the preview was when the page was left, in seconds. */
    private var place = 0.0

    /** How far from what it holds the finger is, in seconds, and whether it plays on afterwards. */
    private var hold = 0.0
    private var grip: Grip? = null
    private var resumes = false

    /** The page of [tool] is on screen. */
    fun show(tool: MediaTool) {
        if (job.value?.tool != tool) close()
        job.value?.let(::openPreview)
    }

    /** The page is gone, or about to be drawn anew if [comesBack]. */
    fun hide(comesBack: Boolean) {
        closePreview()
        if (comesBack) return
        openJob?.cancel()
        val job = job.value ?: return
        if (job.made != null || !job.isBegun) close()
    }

    /** Opens the file at [uri] in [tool], in place of the one before. */
    fun open(tool: MediaTool, uri: Uri) {
        openJob?.cancel()
        openJob = viewModelScope.launch {
            _opening.value = true
            try {
                val media = openMedia(getApplication(), uri, tool)
                close()
                val job = MediaJob(tool, media, Span(media.seconds, media.starts), MediaLook())
                place = job.span.from
                _job.value = job
                openPreview(job)
                lookInto(job)
            } catch (e: MediaTroubleException) {
                // What is open stays.
                _troubles.trySend(e.trouble)
            } finally {
                _opening.value = false
            }
        }
    }

    /** Leaves what is open, for something else to be chosen. */
    fun close() {
        makeJob?.cancel()
        lookJob?.cancel()
        closePreview()
        // What is being written ends before the file is closed.
        _job.value?.media?.close()
        _job.value = null
    }

    override fun onCleared() = close()

    private fun openPreview(job: MediaJob) {
        if (preview != null) return
        preview = MediaPreview(getApplication(), job.media, place).apply {
            when (job.tool) {
                MediaTool.SOUND -> pick(job.sound)
                MediaTool.SILENT -> mute()
                else -> Unit
            }
        }
    }

    private fun closePreview() {
        preview?.let {
            place = it.at
            it.release()
        }
        preview = null
        grip = null
    }

    /** Finds out what the timeline shows. */
    private fun lookInto(job: MediaJob) {
        val media = job.media
        lookJob = viewModelScope.launch {
            // It can be cut without that too.
            fun <T> Flow<T>.orNothing() = catch { Log.w(TAG, "Couldn't look into a file", it) }
            if (media.isVideo) {
                // First a few of them all over the video, then those in between
                val order = (0 until TIMELINE_FRAMES step 2) + (1 until TIMELINE_FRAMES step 2)
                val times = order.map { media.seconds * (it + 0.5) / TIMELINE_FRAMES }
                framesOf(getApplication(), media.uri, times, FRAME_HEIGHT).orNothing()
                    .collect { (index, frame) -> job.look.frames[order[index]] = frame.asImageBitmap() }
            } else {
                loudnessOf(getApplication(), media.uri, media.seconds, LOUDNESS_PARTS).orNothing()
                    .collect { job.look.loudness = it }
            }
        }
    }

    /** Plays the part, or pauses it. */
    fun togglePreview() {
        val job = job.value ?: return
        val preview = preview ?: return
        if (preview.playing) preview.pause() else preview.play(job.span)
    }

    /** Makes way for whatever else is played, or for nothing. */
    fun pausePreview() {
        preview?.pause()
    }

    /** Goes to [second] of what is open. */
    fun seek(second: Double) {
        val job = job.value ?: return
        preview?.seek(second, job.span)
    }

    /** Changes the part, and shows the end that was moved. */
    private fun changeSpan(grip: Grip, change: Span.() -> Span) {
        val before = job.value?.takeIf { it.progress == null } ?: return
        val span = before.span.change()
        if (span != before.span) _job.value = before.copy(span = span, made = null, failure = null)
        seek(if (grip == Grip.START) span.from else span.until)
    }

    /** Moves the start or the end by [seconds]. */
    fun nudge(grip: Grip, seconds: Double) {
        pausePreview()
        changeSpan(grip) { if (grip == Grip.START) moveStart(seconds) else moveEnd(seconds) }
    }

    /** Moves the start or the end to [second], which was typed. */
    fun moveTo(grip: Grip, second: Double) {
        pausePreview()
        changeSpan(grip) { if (grip == Grip.START) startWith(second) else endAt(second) }
    }

    /** Starts or ends the part where it plays. */
    fun cutHere(grip: Grip) {
        val preview = preview ?: return
        val job = job.value?.takeIf { it.progress == null } ?: return
        if (grip == Grip.START && preview.playing) {
            // It is heard on, rather than from there again.
            _job.value = job.copy(span = job.span.startWith(preview.at), made = null, failure = null)
        } else {
            moveTo(grip, preview.at)
        }
    }

    /** Takes hold of [grip] with the finger at [second], until [letGo]. */
    fun grab(grip: Grip, second: Double) {
        val span = job.value?.span ?: return
        this.grip = grip
        // An end stays under the finger as it was, rather than jumping to it.
        hold = when (grip) {
            Grip.START -> span.from - second
            Grip.END -> span.until - second
            Grip.PLACE -> 0.0
        }
        resumes = grip == Grip.PLACE && preview?.playing == true
        pausePreview()
        preview?.scrub(true)
        dragTo(second)
    }

    /**
     * Follows the finger to [second] with what it has hold of.
     *
     * @return Whether an end of the part has moved.
     */
    fun dragTo(second: Double): Boolean {
        val before = job.value?.span
        when (grip) {
            null -> Unit
            Grip.PLACE -> seek(second)
            Grip.START -> changeSpan(Grip.START) { startNear(second + hold) }
            Grip.END -> changeSpan(Grip.END) { endAt(second + hold) }
        }
        return job.value?.span != before
    }

    fun letGo() {
        grip = null
        preview?.scrub(false)
        if (resumes) togglePreview()
        resumes = false
    }

    /** Takes the sound at [index] of the open video. */
    fun pickSound(index: Int) {
        val job = job.value?.takeIf { it.progress == null } ?: return
        _job.value = job.copy(sound = index, made = null, failure = null)
        preview?.pick(index)
    }

    /** Writes the new file. */
    fun make() {
        val job = job.value?.takeIf { it.canMake } ?: return
        pausePreview()
        makeJob = viewModelScope.launch {
            // Only of this one, should another be open by then
            fun tell(change: MediaJob.() -> MediaJob) = _job.update { if (it?.media == job.media) it.change() else it }
            val work = MediaWork()
            tell { copy(progress = 0f, made = null, failure = null) }
            val reporter = launch {
                while (true) {
                    delay(PROGRESS_INTERVAL_MS)
                    tell { copy(progress = work.fraction()) }
                }
            }
            try {
                val made = job.make(work)
                tell { copy(made = made) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Including what MediaStore throws for a name or a kind it doesn't want
                Log.w(TAG, "A file wasn't made", e)
                tell { copy(failure = if (e is MediaException.Full) MediaFailure.FULL else MediaFailure.OTHER) }
            } finally {
                reporter.cancel()
                tell { copy(progress = null) }
            }
        }
    }

    private suspend fun MediaJob.make(work: MediaWork): NewMedia {
        val context = getApplication<Application>()
        fun named(@StringRes name: Int) = context.getString(name, media.stem)
        return when (tool) {
            MediaTool.CUT -> media.make(context, MediaKeep.All, span, named(R.string.media_cut_name), work)
            // It has another ending than the video.
            MediaTool.SOUND -> media.make(context, MediaKeep.Sound(sound), null, media.stem, work)
            MediaTool.SILENT -> media.make(context, MediaKeep.Silent, null, named(R.string.media_silent_name), work)
            MediaTool.DETAILS -> error("It makes no new file")
        }
    }

    /** Ends the writing of the new file, of which nothing is left. */
    fun stop() {
        makeJob?.cancel()
    }

    private companion object {
        const val TAG = "MediaTools"
    }
}
