package dev.odest.some.ui.assistant

import android.Manifest
import android.app.Application
import android.content.pm.PackageManager
import android.os.SystemClock
import android.util.Log
import androidx.annotation.RequiresPermission
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.assistant.LiveConnection
import dev.odest.some.assistant.LiveConnectionException
import dev.odest.some.assistant.LiveEvent
import dev.odest.some.assistant.LiveMicrophone
import dev.odest.some.assistant.LiveMicrophoneException
import dev.odest.some.assistant.LiveSpeaker
import dev.odest.some.assistant.PlaybackAction
import dev.odest.some.assistant.PlaySource
import dev.odest.some.library.LocalMedia
import dev.odest.some.library.LocalSong
import dev.odest.some.library.LocalVideo
import dev.odest.some.library.SongSearch
import dev.odest.some.settings.AppSettings
import dev.odest.some.ui.components.videoId
import dev.odest.some.youtube.MusicTrack
import dev.odest.some.youtube.YouTube
import dev.odest.some.youtube.YouTubeMusic
import dev.odest.some.youtube.YouTubeVideo
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.coroutines.cancellation.CancellationException
import java.util.concurrent.atomic.AtomicInteger
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

/** Where the conversation with the assistant stands. */
sealed interface AssistantStatus {
    data object Connecting : AssistantStatus

    /** Connected: the user and the assistant talk. */
    data object Talking : AssistantStatus

    /** Disconnected after a quiet while, or by Gemini; a tap talks again. */
    data object Paused : AssistantStatus

    data class Failed(val reason: Reason) : AssistantStatus

    enum class Reason { KEY, CONNECTION, MICROPHONE }
}

/** What the assistant said in one go. */
data class AssistantTurn(val text: String)

/** The songs on the phone to queue, and which of them to start with. */
data class LocalPlayback(val songs: List<LocalSong>, val index: Int)

/**
 * The assistant ended the conversation, having found something to play if it was asked for it:
 * [song] from YouTube Music, [tracks] queued from YouTube Music as an artist's are, [local] music
 * from the phone, [video] from YouTube, or [localVideo] from the phone.
 */
data class AssistantEnd(
    val song: MusicTrack? = null,
    val tracks: List<MusicTrack>? = null,
    val local: LocalPlayback? = null,
    val video: YouTubeVideo? = null,
    val localVideo: LocalVideo? = null,
) {
    val playsSomething: Boolean
        get() = song != null || tracks != null || local != null || video != null || localVideo != null
}

/** A download the assistant started, which its sheet hands on once the permissions are settled. */
sealed interface AssistantDownload {
    /** A song from YouTube Music, as music. */
    data class Song(val track: MusicTrack) : AssistantDownload

    /** The video of the YouTube Music song with [videoId]: the song itself, or its music video. */
    data class SongVideo(val videoId: String) : AssistantDownload

    /** A YouTube video, as a video. */
    data class Video(val videoId: String, val title: String) : AssistantDownload

    /** A YouTube video's audio, as music. */
    data class VideoAudio(val videoId: String) : AssistantDownload
}

/**
 * A song the assistant asks to queue: [track] from YouTube Music or [local] from the phone, right
 * after the current song if [next], or else at the end. Whoever queues it completes [queued] with
 * whether there was a queue to add it to.
 */
class AssistantQueue(val track: MusicTrack?, val local: LocalSong?, val next: Boolean) {
    val queued = CompletableDeferred<Boolean>()
}

/**
 * What the assistant asks to do to what is playing: [action], seeking by [seconds] or playing at
 * [speed]. Whoever does it completes [result].
 */
class AssistantControl(val action: PlaybackAction, val seconds: Double?, val speed: Double?) {
    val result = CompletableDeferred<ControlResult>()
}

/** What controlling playback came to. */
sealed interface ControlResult {
    /** Done; [playing] says what plays now, such as the next song's title, if that changed. */
    data class Done(val playing: String? = null) : ControlResult

    /** Not done, and [reason] says why, for the assistant to tell the user. */
    data class Failed(val reason: String) : ControlResult
}

/** What looking for something to download came to: the download, with what the assistant is told, or why not. */
private sealed interface DownloadLookup {
    class Found(val download: AssistantDownload, val output: JsonObject) : DownloadLookup

    class Failed(val reason: String) : DownloadLookup
}

/**
 * What looking for a song or video came to: what to play, with what the assistant is told of it
 * in [Found.output], or why not.
 */
private sealed interface Lookup {
    class Found(val end: AssistantEnd, val output: JsonObject) : Lookup

    class Failed(val reason: String) : Lookup
}

/**
 * The conversation with the assistant over the Gemini Live API, while its sheet is open: the
 * user's voice goes in as they speak, and the assistant answers aloud, with its words written
 * out in [turns].
 *
 * Nobody speaking for [IDLE_TIMEOUT] ends the connection, rather than streaming silence; the
 * conversation so far stays until the sheet closes.
 */
class AssistantViewModel(application: Application) : AndroidViewModel(application) {

    private val settings = AppSettings(application)

    private val _status = MutableStateFlow<AssistantStatus>(AssistantStatus.Connecting)
    val status: StateFlow<AssistantStatus> = _status.asStateFlow()

    private val _turns = MutableStateFlow<List<AssistantTurn>>(emptyList())

    /** The conversation, oldest first. */
    val turns: StateFlow<List<AssistantTurn>> = _turns.asStateFlow()

    private val _level = MutableStateFlow(0f)

    /** How loud the user is right now, from 0 to 1. */
    val level: StateFlow<Float> = _level.asStateFlow()

    private val _assistantSpeaking = MutableStateFlow(false)

    /** Whether the assistant is answering aloud. */
    val assistantSpeaking: StateFlow<Boolean> = _assistantSpeaking.asStateFlow()

    private val _searching = MutableStateFlow(false)

    /**
     * Whether the assistant is looking for a song or video, from the moment it asks until it says
     * what it found.
     */
    val searching: StateFlow<Boolean> = _searching.asStateFlow()

    private val _finished = MutableStateFlow<AssistantEnd?>(null)

    /**
     * Set once the assistant has said goodbye, or what it is playing, and ended the conversation,
     * so its sheet can close and the song play.
     */
    val finished: StateFlow<AssistantEnd?> = _finished.asStateFlow()

    private val _downloads = Channel<AssistantDownload>(Channel.UNLIMITED)

    /** The downloads the assistant asks for, each once, to start. */
    val downloads: Flow<AssistantDownload> = _downloads.receiveAsFlow()

    private val _queues = Channel<AssistantQueue>(Channel.UNLIMITED)

    /** The songs the assistant asks to queue, each once, to add to the queue and complete. */
    val queues: Flow<AssistantQueue> = _queues.receiveAsFlow()

    private val _controls = Channel<AssistantControl>(Channel.UNLIMITED)

    /** What the assistant asks to do to what is playing, each once, to do and complete. */
    val controls: Flow<AssistantControl> = _controls.receiveAsFlow()

    private var session: Job? = null

    /** Whether the next words start a turn of their own, as after the assistant finished one. */
    private var turnEnded = true

    /** Connects and starts talking, unless already. */
    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun start() {
        if (session?.isActive == true) return
        _status.value = AssistantStatus.Connecting
        _finished.value = null
        session = viewModelScope.launch {
            val key = settings.assistantKey.first()
            if (key == null) {
                _status.value = AssistantStatus.Failed(AssistantStatus.Reason.KEY)
                return@launch
            }
            val connection = LiveConnection(key, INSTRUCTION)
            val speaker = LiveSpeaker()
            try {
                talk(connection, speaker)
                // Ended quietly: by the idle timeout, or by Gemini.
                _status.value = AssistantStatus.Paused
            } catch (e: LiveConnectionException) {
                Log.w(TAG, "The conversation failed", e)
                val reason = if (e.keyRejected) AssistantStatus.Reason.KEY else AssistantStatus.Reason.CONNECTION
                _status.value = AssistantStatus.Failed(reason)
            } catch (e: LiveMicrophoneException) {
                Log.w(TAG, "The microphone failed", e)
                _status.value = AssistantStatus.Failed(AssistantStatus.Reason.MICROPHONE)
            } finally {
                connection.close()
                speaker.release()
                turnEnded = true
                _level.value = 0f
                _searching.value = false
                _assistantSpeaking.value = false
            }
        }
    }

    /** Disconnects, keeping the conversation, as when the app leaves the screen. */
    fun pause() {
        session?.cancel()
        session = null
        _status.value = AssistantStatus.Paused
    }

    /** Disconnects and forgets the conversation, once the sheet has closed. */
    fun reset() {
        session?.cancel()
        session = null
        _turns.value = emptyList()
        _status.value = AssistantStatus.Connecting
        _finished.value = null
    }

    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    private suspend fun talk(connection: LiveConnection, speaker: LiveSpeaker) = coroutineScope {
        // The voice plays on its own thread, so writing it never holds up the words.
        val voice = Channel<ByteArray>(Channel.UNLIMITED)
        // The assistant is speaking for as long as voice is queued or playing; Gemini says its turn is
        // complete well before that, as it makes the voice faster than it plays.
        val queued = AtomicInteger(0)
        launch(Dispatchers.IO) {
            for (pcm in voice) {
                speaker.play(pcm)
                _assistantSpeaking.value = queued.updateAndGet { maxOf(0, it - 1) } > 0
            }
        }
        var lastHeard = SystemClock.elapsedRealtime()
        var listening: Job? = null
        var idleWatch: Job? = null
        var endCallId: String? = null
        var playCallId: String? = null
        var search: Job? = null
        // The song or video found, which plays once the assistant has said what it is.
        var playback: AssistantEnd? = null
        // Whether the assistant has finished its turn since the details of what plays went to it.
        val answered = MutableStateFlow(false)
        var ending: Job? = null

        /** Starts the [work] the call [id] asks for, in place of any before it. */
        fun startSearch(id: String?, work: suspend () -> Unit) {
            _searching.value = true
            search?.cancel()
            ending?.cancel()
            playback = null
            playCallId = id
            search = launch { work() }
        }

        /**
         * Looks up what the call [id] asks to play with [find], and tells the assistant through
         * [answer]; what was found plays once the assistant has said what it is.
         */
        fun lookUp(
            id: String?,
            answer: (id: String?, output: JsonObject?, error: String?) -> Unit,
            find: suspend () -> Lookup,
        ) {
            startSearch(id) {
                val found = find()
                if (found !is Lookup.Found) {
                    answer(id, null, (found as Lookup.Failed).reason)
                    return@startSearch
                }
                playback = found.end
                answered.value = false
                answer(id, found.output, null)
                withTimeoutOrNull(ANSWER_TIMEOUT) { answered.first { it } }
                ending = launch { endAfterSpeaking(found.end) }
            }
        }
        connection.events.collect { event ->
            when (event) {
                LiveEvent.Ready -> {
                    _status.value = AssistantStatus.Talking
                    lastHeard = SystemClock.elapsedRealtime()
                    listening = launch {
                        val meter = LevelMeter()
                        LiveMicrophone.listen().collect { pcm ->
                            val loudness = loudness(pcm)
                            _level.value = meter.normalize(loudness)
                            // The user speaking counts as the conversation going on.
                            if (loudness > SPEECH_LEVEL) lastHeard = SystemClock.elapsedRealtime()
                            connection.sendVoice(pcm)
                        }
                    }
                    idleWatch = launch {
                        while (isActive) {
                            delay(IDLE_CHECK)
                            if (SystemClock.elapsedRealtime() - lastHeard > IDLE_TIMEOUT.inWholeMilliseconds) {
                                connection.close()
                                break
                            }
                        }
                    }
                }
                is LiveEvent.AssistantText -> {
                    lastHeard = SystemClock.elapsedRealtime()
                    add(event.text)
                }
                is LiveEvent.Voice -> {
                    lastHeard = SystemClock.elapsedRealtime()
                    _searching.value = false
                    queued.incrementAndGet()
                    _assistantSpeaking.value = true
                    voice.trySend(event.pcm)
                }
                LiveEvent.TurnComplete -> {
                    turnEnded = true
                    answered.value = true
                }
                is LiveEvent.EndRequested -> {
                    ending?.cancel()
                    endCallId = event.id
                    ending = launch { endAfterSpeaking(playback) }
                }
                is LiveEvent.PlayRequested -> lookUp(event.id, connection::answerPlay) {
                    findSong(event.query, event.source)
                }
                is LiveEvent.ArtistRequested -> lookUp(event.id, connection::answerArtist) {
                    findArtist(event.query, event.radio)
                }
                is LiveEvent.QueueRequested -> startSearch(event.id) {
                    // Nothing plays in its place, so the conversation goes on once it is queued.
                    val found = findSong(event.query, event.source)
                    if (found !is Lookup.Found) {
                        connection.answerQueue(event.id, error = (found as Lookup.Failed).reason)
                        return@startSearch
                    }
                    val local = found.end.local?.let { it.songs[it.index] }
                    val request = AssistantQueue(found.end.song, local, event.next)
                    _queues.send(request)
                    if (withTimeoutOrNull(APP_TIMEOUT) { request.queued.await() } == true) {
                        val position = JsonPrimitive(if (event.next) "next" else "end of the queue")
                        connection.answerQueue(event.id, output = JsonObject(found.output + ("position" to position)))
                    } else {
                        connection.answerQueue(
                            event.id,
                            error = "Nothing is playing, so there is no queue to add to; play_music can play it now.",
                        )
                    }
                }
                is LiveEvent.VideoRequested -> lookUp(event.id, connection::answerVideo) {
                    if (event.onPhone) findLocalVideo(event.query) else findVideo(event.query)
                }
                is LiveEvent.ControlRequested -> launch {
                    // Done at once on the players; nothing is looked up.
                    val request = AssistantControl(event.action, event.seconds, event.speed)
                    _controls.send(request)
                    val result = withTimeoutOrNull(APP_TIMEOUT) { request.result.await() }
                        ?: ControlResult.Failed("The player didn't respond.")
                    when (result) {
                        is ControlResult.Done -> connection.answerControl(
                            event.id,
                            output = buildJsonObject {
                                put("done", event.action.value)
                                result.playing?.let { put("playing", it) }
                            },
                        )
                        is ControlResult.Failed -> connection.answerControl(event.id, error = result.reason)
                    }
                }
                is LiveEvent.DownloadRequested -> startSearch(event.id) {
                    // Nothing plays, so the conversation goes on once the download has started.
                    when (val found = findDownload(event.query, event.isVideo, event.asVideo)) {
                        is DownloadLookup.Found -> {
                            _downloads.send(found.download)
                            connection.answerDownload(event.id, output = found.output)
                        }
                        is DownloadLookup.Failed -> connection.answerDownload(event.id, error = found.reason)
                    }
                }
                is LiveEvent.Cancelled -> {
                    // The user spoke over the assistant, so the conversation goes on.
                    if (endCallId != null && endCallId in event.ids) {
                        ending?.cancel()
                        endCallId = null
                    }
                    if (playCallId != null && playCallId in event.ids) {
                        search?.cancel()
                        ending?.cancel()
                        playback = null
                        playCallId = null
                        _searching.value = false
                    }
                }
                LiveEvent.Interrupted -> {
                    // The user spoke over the goodbye or over what is about to play, perhaps to change it.
                    _searching.value = false
                    ending?.cancel()
                    // A song found is waiting for the assistant to say what it is; it no longer plays.
                    if (playback != null) search?.cancel()
                    playback = null
                    queued.set(0)
                    _assistantSpeaking.value = false
                    // Drops what was still to be said, then what is playing.
                    do {
                        val dropped = voice.tryReceive().isSuccess
                    } while (dropped)
                    speaker.clear()
                    turnEnded = true
                }
            }
        }
        listening?.cancel()
        idleWatch?.cancel()
        search?.cancel()
        ending?.cancel()
        voice.close()
    }

    /**
     * Ends the conversation once the assistant's last words have been heard in full, then a beat of
     * silence; the song in [playback] then plays.
     */
    private suspend fun endAfterSpeaking(playback: AssistantEnd?) {
        // Gemini makes the voice before it calls a tool or finishes, but it may not have played yet.
        delay(GOODBYE_GRACE)
        withTimeoutOrNull(GOODBYE_TIMEOUT) { _assistantSpeaking.first { !it } }
        delay(GOODBYE_TAIL)
        _finished.value = playback ?: AssistantEnd()
    }

    /** The best song for [query] from [source]. */
    private suspend fun findSong(query: String, source: PlaySource): Lookup = when (source) {
        PlaySource.PHONE -> findLocalSong(query)
        PlaySource.YOUTUBE -> findSong(query)
        // The user's own music first, then YouTube Music.
        PlaySource.ANY -> findLocalSong(query).takeIf { it is Lookup.Found } ?: findSong(query)
    }

    /** The best song on YouTube Music for [query]. */
    private suspend fun findSong(query: String): Lookup = try {
        val track = YouTubeMusic.search(query).tracks.firstOrNull()
        if (track == null) {
            Lookup.Failed("No song was found.")
        } else {
            Lookup.Found(AssistantEnd(song = track), songOutput(track.title, track.artists))
        }
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't search for a song", e)
        Lookup.Failed("The search failed.")
    }

    /** The best song on the phone for [query]; the rest of the music on the phone follows it. */
    private suspend fun findLocalSong(query: String): Lookup {
        val app = getApplication<Application>()
        if (ContextCompat.checkSelfPermission(app, LocalMedia.musicPermission) != PackageManager.PERMISSION_GRANTED) {
            return Lookup.Failed("The app isn't allowed to read the music on this phone.")
        }
        val songs = try {
            LocalMedia.music(app.contentResolver)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "Couldn't read the music on the phone", e)
            return Lookup.Failed("The music on this phone couldn't be read.")
        }
        val hit = SongSearch.search(songs, query, LocalSong::title, LocalSong::artist).firstOrNull()
            ?: return Lookup.Failed("No song on this phone matches.")
        val song = hit.song
        return Lookup.Found(AssistantEnd(local = LocalPlayback(songs, songs.indexOf(song))), songOutput(song.title, song.artist))
    }

    /**
     * The artist on YouTube Music named [name], and what their page's Shuffle button plays, or Mix
     * if [radio]. The artist is the one the song search links to under that name, or else the first
     * one it links to at all.
     */
    private suspend fun findArtist(name: String, radio: Boolean): Lookup = try {
        val links = YouTubeMusic.search(name).tracks.flatMap { it.artistLinks }
        val link = links.firstOrNull { it.name.equals(name.trim(), ignoreCase = true) } ?: links.firstOrNull()
        if (link == null) {
            Lookup.Failed("No artist was found.")
        } else {
            val artist = YouTubeMusic.artist(link.browseId)
            // Either button stands in for the other when an artist has only one.
            val watch = if (radio) artist.mix ?: artist.shuffle else artist.shuffle ?: artist.mix
            val tracks = watch?.let { YouTubeMusic.watch(it).tracks }.orEmpty()
            if (tracks.isEmpty()) {
                Lookup.Failed("${artist.name} has nothing to play.")
            } else {
                val output = buildJsonObject {
                    put("artist", artist.name)
                    put("playing", if (watch == artist.mix) "radio" else "shuffled songs")
                    put("firstSong", tracks.first().title)
                }
                Lookup.Found(AssistantEnd(tracks = tracks), output)
            }
        }
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't look up an artist", e)
        Lookup.Failed("The search failed.")
    }

    /** What the assistant is told of the song that plays. */
    private fun songOutput(title: String, artists: String?) = buildJsonObject {
        put("title", title)
        artists?.let { put("artists", it) }
    }

    /** The best video or live stream on YouTube for [query]. */
    private suspend fun findVideo(query: String): Lookup = try {
        val video = YouTube.search(query).videos.firstOrNull()
        if (video == null) {
            Lookup.Failed("No video was found.")
        } else {
            val output = buildJsonObject {
                put("title", video.title)
                video.channelName?.let { put("channel", it) }
                put("live", video.isLive)
            }
            Lookup.Found(AssistantEnd(video = video), output)
        }
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't search for a video", e)
        Lookup.Failed("The search failed.")
    }

    /**
     * The download for [query]: the best song on YouTube Music, or the best video on YouTube if
     * [isVideo], as a video if [asVideo] and as music otherwise. Live streams and songs without a
     * video are turned down here, so the assistant can say so instead of the download failing later.
     */
    private suspend fun findDownload(query: String, isVideo: Boolean, asVideo: Boolean): DownloadLookup = try {
        if (isVideo) {
            val video = YouTube.search(query).videos.firstOrNull()
            val id = video?.videoId
            when {
                video == null || id == null -> DownloadLookup.Failed("No video was found.")
                video.isLive -> DownloadLookup.Failed("\"${video.title}\" is a live stream, which can't be downloaded.")
                else -> DownloadLookup.Found(
                    download = if (asVideo) AssistantDownload.Video(id, video.title) else AssistantDownload.VideoAudio(id),
                    output = buildJsonObject {
                        put("title", video.title)
                        video.channelName?.let { put("channel", it) }
                        put("savedAs", if (asVideo) "video" else "music")
                    },
                )
            }
        } else {
            val track = YouTubeMusic.search(query).tracks.firstOrNull()
            when {
                track == null -> DownloadLookup.Failed("No song was found.")
                asVideo && YouTubeMusic.musicVideoId(track.videoId) == null ->
                    DownloadLookup.Failed("\"${track.title}\" is only audio and has no video; it can be downloaded as music.")
                else -> DownloadLookup.Found(
                    download = if (asVideo) AssistantDownload.SongVideo(track.videoId) else AssistantDownload.Song(track),
                    output = buildJsonObject {
                        put("title", track.title)
                        track.artists?.let { put("artists", it) }
                        put("savedAs", if (asVideo) "video" else "music")
                    },
                )
            }
        }
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.w(TAG, "Couldn't look up a download", e)
        DownloadLookup.Failed("The search failed.")
    }

    /** The best video file on the phone for [query], by its name. */
    private suspend fun findLocalVideo(query: String): Lookup {
        val app = getApplication<Application>()
        if (ContextCompat.checkSelfPermission(app, LocalMedia.videoPermission) != PackageManager.PERMISSION_GRANTED) {
            return Lookup.Failed("The app isn't allowed to read the videos on this phone.")
        }
        val videos = try {
            LocalMedia.videos(app.contentResolver)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "Couldn't read the videos on the phone", e)
            return Lookup.Failed("The videos on this phone couldn't be read.")
        }
        // A file has only its name to go by, so it is searched as a title without an artist.
        val video = SongSearch.search(videos, query, LocalVideo::title) { null }.firstOrNull()?.song
            ?: return Lookup.Failed("No video on this phone matches.")
        return Lookup.Found(AssistantEnd(localVideo = video), buildJsonObject { put("title", video.title) })
    }

    /** How loud 16-bit little-endian [pcm] is, from 0 to 1; speech sits well below full scale. */
    private fun loudness(pcm: ByteArray): Float {
        val samples = pcm.size / 2
        if (samples == 0) return 0f
        var sum = 0.0
        for (i in 0 until samples) {
            val sample = ((pcm[2 * i + 1].toInt() shl 8) or (pcm[2 * i].toInt() and 0xFF)).toShort().toInt()
            sum += sample.toDouble() * sample
        }
        val rms = kotlin.math.sqrt(sum / samples) / Short.MAX_VALUE
        // Square-rooted, so quiet speech moves the shape too.
        return kotlin.math.sqrt(rms * LOUDNESS_GAIN).toFloat().coerceIn(0f, 1f)
    }

    /** Adds words to the last turn if it is still going, or starts one. */
    private fun add(text: String) {
        _turns.update { turns ->
            val last = turns.lastOrNull()
            if (last != null && !turnEnded) {
                turns.dropLast(1) + AssistantTurn(last.text + text)
            } else {
                turnEnded = false
                turns + AssistantTurn(text.trimStart())
            }
        }
    }

    override fun onCleared() {
        session?.cancel()
    }

    private companion object {
        const val TAG = "AssistantViewModel"

        val IDLE_TIMEOUT = 20.seconds
        val IDLE_CHECK = 1.seconds

        /** Waits for the goodbye's voice to reach the speaker, then for it to play; and then a beat. */
        val GOODBYE_GRACE = 300.milliseconds
        val GOODBYE_TIMEOUT = 15.seconds
        val GOODBYE_TAIL = 1.seconds

        /** How long the assistant may take to say what plays, before the song plays anyway. */
        val ANSWER_TIMEOUT = 15.seconds

        /** How long the app may take to queue a song or control playback, before the assistant hears it couldn't. */
        val APP_TIMEOUT = 5.seconds

        /** Scales a speaking voice's level up to fill the range. */
        const val LOUDNESS_GAIN = 10.0

        /** The level above which the microphone is hearing speech rather than a room. */
        const val SPEECH_LEVEL = 0.3f

        /** For now the assistant talks, plays songs, artists and videos, queues, controls and downloads, and can end the conversation. */
        const val INSTRUCTION =
            "You are the voice assistant of Some, an Android app for YouTube, YouTube Music, and the " +
                "music and videos on the phone. Keep your replies short and natural, as in a spoken " +
                "conversation. Always reply in the language the user speaks. " +
                "When the user asks for a song, call play_music, and say nothing before its " +
                "result. Set its source only when the user has said where the song is: phone, or youtube. " +
                "Then say in a few words what is playing, with the title and artists it returns, " +
                "and nothing more: the app starts the song and closes once you are done, so don't call " +
                "end_conversation after it. If it returns an error, say you couldn't find it; and if the " +
                "source was phone, ask whether to look on YouTube Music, and call it again with the " +
                "source youtube only if the user agrees. " +
                "When the user asks for an artist or a band rather than a song, such as to play something " +
                "by them, call play_artist, and say nothing before its result; set its mode to radio only " +
                "when they ask for the artist's radio or mix, or for music like theirs. Then say in a few " +
                "words that the artist is playing, shuffled or as a radio, with the name it returns, and " +
                "nothing more: the app starts the music and closes once you are done. If it returns an " +
                "error, say you couldn't find them. " +
                "When the user asks to watch something, or for a video, a music video or a live stream, " +
                "call play_video instead, and say nothing before its result. Set its source to phone " +
                "only when the user has said the video is on the phone; otherwise leave it out, and " +
                "YouTube is searched. Then say in a few words what is playing, with the title, and the " +
                "channel if it returns one, and nothing more: the app starts the video and closes once " +
                "you are done. If it returns an error, say you couldn't find it; and if the source was " +
                "phone, ask whether to look on YouTube, and call it again without the source only if " +
                "the user agrees. " +
                "When the user asks to add a song to the queue, or to play one next or after this one, " +
                "call queue_music instead of play_music, and say nothing before its result; set next to " +
                "true only when they said next or after this one, and its source as for play_music. Then " +
                "say in a few words what was queued and where, and ask if there is anything else; the " +
                "conversation goes on, and the music carries on once it closes. If it returns that " +
                "nothing is playing, offer to play the song now instead. " +
                "When the user asks to skip, go back, shuffle, repeat, seek, go back to live, change the " +
                "speed or stop what is playing, call control_playback, and say nothing before its " +
                "result. Then say in a few words what was done, with what plays now if it returns it, " +
                "and ask if there is anything else; the conversation goes on, and what is playing carries " +
                "on once it closes, unless it was stopped. If it returns an error, say why in a few words. " +
                "When the user asks to download a song or a video, call download, and say nothing before " +
                "its result. Set its kind to song for songs and music, including a song's music video, " +
                "and to video for other videos. Set its format only when the user has said what to save " +
                "it as: music for the audio alone, video for the video. Then say in a few words what is " +
                "downloading and as what, and ask if there is anything else; the conversation goes on. " +
                "If it returns an error, say why in a few words; when a song has no video, offer to " +
                "download it as music instead. " +
                "You can't do anything else in the app yet, such as playing playlists or albums; if you " +
                "are asked to, say so briefly. " +
                "Call end_conversation only when the user's last turn clearly says they want to stop, leave " +
                "or say goodbye: then say a short, warm goodbye and call it in the same turn. Never end the " +
                "conversation on your own. Plans or suggestions inside the conversation are not goodbyes. " +
                "If the conversation seems to be winding down, ask whether they want to keep talking and " +
                "wait for the answer. If the user keeps talking after your goodbye, carry on and don't say " +
                "goodbye again unless they ask to stop."
    }
}
