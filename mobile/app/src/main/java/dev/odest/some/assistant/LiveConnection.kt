package dev.odest.some.assistant

import android.util.Base64
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import java.io.IOException
import java.util.concurrent.TimeUnit

/** Where a song may come from. */
internal enum class PlaySource {
    /** The music on the phone first, then YouTube Music. */
    ANY,

    /** Only the music on the phone. */
    PHONE,

    /** Only YouTube Music. */
    YOUTUBE,
}

/** What the assistant can do to what is playing, as the players' own controls do. */
enum class PlaybackAction(internal val value: String) {
    /** The music: the next song, or the previous one or the start of this one. */
    NEXT("next"),
    PREVIOUS("previous"),

    /** The music: shuffle on or off, and repeat off, the whole queue, or one song. */
    SHUFFLE_ON("shuffle_on"),
    SHUFFLE_OFF("shuffle_off"),
    REPEAT_OFF("repeat_off"),
    REPEAT_ALL("repeat_all"),
    REPEAT_ONE("repeat_one"),

    /** The video: forward or back by some seconds, to the live edge of a stream, or another speed. */
    SEEK("seek"),
    LIVE("live"),
    SPEED("speed"),

    /** Either: stays paused once the assistant closes, instead of playing on. */
    STOP("stop"),
}

/** What the Live API says during a conversation. */
internal sealed interface LiveEvent {
    /** The session is set up; the user's voice can go now. */
    data object Ready : LiveEvent

    /** More of what the assistant says, as it says it. */
    data class AssistantText(val text: String) : LiveEvent

    /** More of the assistant's voice, as 24 kHz mono 16-bit PCM. */
    class Voice(val pcm: ByteArray) : LiveEvent

    /** The assistant has finished its turn. */
    data object TurnComplete : LiveEvent

    /** The user spoke over the assistant, so what it was saying is dropped. */
    data object Interrupted : LiveEvent

    /**
     * The assistant says the conversation is over, after its goodbye. It waits for an answer that
     * is never sent; the conversation just ends, unless [Cancelled] says the user spoke again.
     */
    class EndRequested(val id: String?) : LiveEvent

    /**
     * The assistant asks for a song matching [query] to play, from [source]. It waits for
     * [LiveConnection.answerPlay] before it speaks again.
     */
    class PlayRequested(val id: String?, val query: String, val source: PlaySource) : LiveEvent

    /**
     * The assistant asks to play the artist named [query] on YouTube Music: their radio if [radio],
     * or else their songs shuffled, as the artist page's buttons do. It waits for
     * [LiveConnection.answerArtist] before it speaks again.
     */
    class ArtistRequested(val id: String?, val query: String, val radio: Boolean) : LiveEvent

    /**
     * The assistant asks for a video matching [query] to play: one on the phone if [onPhone], as
     * the user said, or else one on YouTube. It waits for [LiveConnection.answerVideo] before it
     * speaks again.
     */
    class VideoRequested(val id: String?, val query: String, val onPhone: Boolean) : LiveEvent

    /**
     * The assistant asks to download what matches [query]: a song on YouTube Music, or a video on
     * YouTube if [isVideo]; saved as a video if [asVideo], or else as music. It waits for
     * [LiveConnection.answerDownload] before it speaks again.
     */
    class DownloadRequested(val id: String?, val query: String, val isVideo: Boolean, val asVideo: Boolean) : LiveEvent

    /**
     * The assistant asks to queue a song matching [query], from [source]: right after the current
     * one if [next], or else at the end. It waits for [LiveConnection.answerQueue] before it speaks
     * again.
     */
    class QueueRequested(val id: String?, val query: String, val source: PlaySource, val next: Boolean) : LiveEvent

    /**
     * The assistant asks to do [action] to what is playing: seeking by [seconds], or playing at
     * [speed]. It waits for [LiveConnection.answerControl] before it speaks again.
     */
    class ControlRequested(val id: String?, val action: PlaybackAction, val seconds: Double?, val speed: Double?) :
        LiveEvent

    /** Gemini withdraws the calls with these [ids], as the user spoke over the assistant. */
    class Cancelled(val ids: List<String>) : LiveEvent
}

/**
 * The conversation ended other than by [LiveConnection.close].
 *
 * @property keyRejected Whether Gemini turned the API key down, rather than the connection failing.
 */
internal class LiveConnectionException(val keyRejected: Boolean, message: String, cause: Throwable? = null) :
    IOException(message, cause)

/**
 * A conversation with Gemini over the Live API's WebSocket: the user's voice goes in as it is
 * recorded, and the assistant's voice and words come back in [events].
 *
 * It connects at once. [events] ends when the conversation does: normally after [close] or when
 * Gemini ends it, with a [LiveConnectionException] otherwise.
 */
internal class LiveConnection(key: String, instruction: String) {

    private val channel = Channel<LiveEvent>(Channel.UNLIMITED)

    val events: Flow<LiveEvent> = channel.receiveAsFlow()

    private val socket: WebSocket

    init {
        val url = URL.toHttpUrl().newBuilder().addQueryParameter("key", key).build()
        socket = client.newWebSocket(Request.Builder().url(url).build(), Listener(setup(instruction)))
    }

    /** Sends a chunk of the user's voice, 16 kHz mono 16-bit PCM. */
    fun sendVoice(pcm: ByteArray) {
        val message = buildJsonObject {
            putJsonObject("realtimeInput") {
                putJsonObject("audio") {
                    put("data", Base64.encodeToString(pcm, Base64.NO_WRAP))
                    put("mimeType", "audio/pcm;rate=${LiveMicrophone.SAMPLE_RATE}")
                }
            }
        }
        socket.send(message.toString())
    }

    /**
     * Answers the play call [id] with what happened: [output] when a song was found, or [error]
     * when not, for the assistant to tell the user.
     */
    fun answerPlay(id: String?, output: JsonObject? = null, error: String? = null) =
        answer(PLAY_MUSIC, id, output, error)

    /**
     * Answers the video call [id] with what happened: [output] when a video was found, or [error]
     * when not, for the assistant to tell the user.
     */
    fun answerVideo(id: String?, output: JsonObject? = null, error: String? = null) =
        answer(PLAY_VIDEO, id, output, error)

    /**
     * Answers the artist call [id] with what happened: [output] when the artist was found, or
     * [error] when not, for the assistant to tell the user.
     */
    fun answerArtist(id: String?, output: JsonObject? = null, error: String? = null) =
        answer(PLAY_ARTIST, id, output, error)

    /**
     * Answers the download call [id] with what happened: [output] when the download started, or
     * [error] when not, for the assistant to tell the user.
     */
    fun answerDownload(id: String?, output: JsonObject? = null, error: String? = null) =
        answer(DOWNLOAD, id, output, error)

    /**
     * Answers the queue call [id] with what happened: [output] when the song was queued, or
     * [error] when not, for the assistant to tell the user.
     */
    fun answerQueue(id: String?, output: JsonObject? = null, error: String? = null) =
        answer(QUEUE_MUSIC, id, output, error)

    /**
     * Answers the control call [id] with what happened: [output] when it was done, or [error] when
     * not, for the assistant to tell the user.
     */
    fun answerControl(id: String?, output: JsonObject? = null, error: String? = null) =
        answer(CONTROL_PLAYBACK, id, output, error)

    private fun answer(name: String, id: String?, output: JsonObject?, error: String?) {
        val message = buildJsonObject {
            putJsonObject("toolResponse") {
                putJsonArray("functionResponses") {
                    add(
                        buildJsonObject {
                            if (id != null) put("id", id)
                            put("name", name)
                            putJsonObject("response") {
                                if (output != null) put("output", output)
                                if (error != null) put("error", error)
                            }
                        },
                    )
                }
            }
        }
        socket.send(message.toString())
    }

    /** Ends the conversation; [events] then ends normally. */
    fun close() {
        socket.close(NORMAL_CLOSURE, null)
    }

    private inner class Listener(private val setup: String) : WebSocketListener() {

        override fun onOpen(webSocket: WebSocket, response: Response) {
            webSocket.send(setup)
        }

        override fun onMessage(webSocket: WebSocket, text: String) = read(text)

        // Gemini sends its messages as binary frames as well as text ones, both holding JSON.
        override fun onMessage(webSocket: WebSocket, bytes: ByteString) = read(bytes.utf8())

        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
            webSocket.close(NORMAL_CLOSURE, null)
            if (code == NORMAL_CLOSURE) {
                channel.close()
            } else {
                channel.close(LiveConnectionException(keyRejected = reason.isKeyRejection(), "Closed with $code: $reason"))
            }
        }

        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
            channel.close()
        }

        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
            val code = response?.code
            channel.close(LiveConnectionException(keyRejected = code in KEY_REJECTED_CODES, "Failed (${code ?: "no response"})", t))
        }
    }

    private fun read(message: String) {
        val json = runCatching { Json.parseToJsonElement(message).jsonObject }.getOrNull() ?: return
        if ("setupComplete" in json) channel.trySend(LiveEvent.Ready)
        (json["toolCall"] as? JsonObject)?.get("functionCalls")?.jsonArray?.forEach { call ->
            val function = call.jsonObject
            val id = function["id"]?.jsonPrimitive?.content
            when (function["name"]?.jsonPrimitive?.content) {
                END_CONVERSATION -> channel.trySend(LiveEvent.EndRequested(id))
                PLAY_MUSIC -> {
                    val args = function["args"] as? JsonObject
                    val query = args?.get("query")?.jsonPrimitive?.content
                    // Without a query there is nothing to search for; the assistant hears so.
                    if (query.isNullOrBlank()) {
                        answerPlay(id, error = "No query was given.")
                    } else {
                        channel.trySend(LiveEvent.PlayRequested(id, query, args.source()))
                    }
                }
                PLAY_ARTIST -> {
                    val args = function["args"] as? JsonObject
                    val query = args?.get("artist")?.jsonPrimitive?.content
                    val radio = args?.get("mode")?.jsonPrimitive?.content == MODE_RADIO
                    if (query.isNullOrBlank()) {
                        answerArtist(id, error = "No artist was given.")
                    } else {
                        channel.trySend(LiveEvent.ArtistRequested(id, query, radio))
                    }
                }
                QUEUE_MUSIC -> {
                    val args = function["args"] as? JsonObject
                    val query = args?.get("query")?.jsonPrimitive?.content
                    val next = args?.get("next")?.jsonPrimitive?.booleanOrNull == true
                    if (query.isNullOrBlank()) {
                        answerQueue(id, error = "No query was given.")
                    } else {
                        channel.trySend(LiveEvent.QueueRequested(id, query, args.source(), next))
                    }
                }
                PLAY_VIDEO -> {
                    val args = function["args"] as? JsonObject
                    val query = args?.get("query")?.jsonPrimitive?.content
                    val onPhone = args?.get("source")?.jsonPrimitive?.content == SOURCE_PHONE
                    if (query.isNullOrBlank()) {
                        answerVideo(id, error = "No query was given.")
                    } else {
                        channel.trySend(LiveEvent.VideoRequested(id, query, onPhone))
                    }
                }
                CONTROL_PLAYBACK -> {
                    val args = function["args"] as? JsonObject
                    val value = args?.get("action")?.jsonPrimitive?.content
                    val action = PlaybackAction.entries.firstOrNull { it.value == value }
                    if (action == null) {
                        answerControl(id, error = "No known action was given.")
                    } else {
                        val seconds = args?.get("seconds")?.jsonPrimitive?.doubleOrNull
                        val speed = args?.get("speed")?.jsonPrimitive?.doubleOrNull
                        channel.trySend(LiveEvent.ControlRequested(id, action, seconds, speed))
                    }
                }
                DOWNLOAD -> {
                    val args = function["args"] as? JsonObject
                    val query = args?.get("query")?.jsonPrimitive?.content
                    val isVideo = args?.get("kind")?.jsonPrimitive?.content == KIND_VIDEO
                    // Saved as what it is, unless the user asked otherwise.
                    val asVideo = when (args?.get("format")?.jsonPrimitive?.content) {
                        FORMAT_VIDEO -> true
                        FORMAT_MUSIC -> false
                        else -> isVideo
                    }
                    if (query.isNullOrBlank()) {
                        answerDownload(id, error = "No query was given.")
                    } else {
                        channel.trySend(LiveEvent.DownloadRequested(id, query, isVideo, asVideo))
                    }
                }
            }
        }
        (json["toolCallCancellation"] as? JsonObject)?.get("ids")?.jsonArray?.let { ids ->
            channel.trySend(LiveEvent.Cancelled(ids.map { it.jsonPrimitive.content }))
        }
        val content = json["serverContent"] as? JsonObject ?: return
        if (content.flag("interrupted")) channel.trySend(LiveEvent.Interrupted)
        content.text("outputTranscription")?.let { channel.trySend(LiveEvent.AssistantText(it)) }
        (content["modelTurn"] as? JsonObject)?.get("parts")?.jsonArray?.forEach { part ->
            val data = (part.jsonObject["inlineData"] as? JsonObject)?.get("data")?.jsonPrimitive?.content
            if (data != null) channel.trySend(LiveEvent.Voice(Base64.decode(data, Base64.DEFAULT)))
        }
        if (content.flag("turnComplete")) channel.trySend(LiveEvent.TurnComplete)
    }

    private companion object {
        const val URL =
            "https://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent"
        const val MODEL = "models/gemini-4-live"
        const val NORMAL_CLOSURE = 1000

        /** The tool the assistant calls to end the conversation, once it has said goodbye. */
        const val END_CONVERSATION = "end_conversation"

        /** The tool the assistant calls to play a song. */
        const val PLAY_MUSIC = "play_music"

        /** The tool the assistant calls to play an artist, shuffled or as a radio. */
        const val PLAY_ARTIST = "play_artist"

        /** The values of its `mode`. */
        const val MODE_SHUFFLE = "shuffle"
        const val MODE_RADIO = "radio"

        /** The tool the assistant calls to play a video, from YouTube or the phone. */
        const val PLAY_VIDEO = "play_video"

        /** The tool the assistant calls to control what is playing. */
        const val CONTROL_PLAYBACK = "control_playback"

        /** The tool the assistant calls to queue a song, next or at the end. */
        const val QUEUE_MUSIC = "queue_music"

        /** The tool the assistant calls to download a song or a video. */
        const val DOWNLOAD = "download"

        /** The values of its `kind`, what to look for, and its `format`, what to save it as. */
        const val KIND_SONG = "song"
        const val KIND_VIDEO = "video"
        const val FORMAT_MUSIC = "music"
        const val FORMAT_VIDEO = "video"

        /** The values of its `source`: where to look, when the user has said. */
        const val SOURCE_PHONE = "phone"
        const val SOURCE_YOUTUBE = "youtube"

        /** The handshake's answers when the key is wrong or can't use the Live API. */
        val KEY_REJECTED_CODES = setOf(400, 401, 403)

        val client: OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            // The connection stays open while the user is quiet.
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .build()

        /** The first message: the model, a spoken answer, its words written out, and the tools it may call. */
        fun setup(instruction: String) = buildJsonObject {
            putJsonObject("setup") {
                put("model", MODEL)
                putJsonObject("generationConfig") {
                    putJsonArray("responseModalities") { add("AUDIO") }
                }
                putJsonObject("systemInstruction") {
                    putJsonArray("parts") {
                        add(buildJsonObject { put("text", instruction) })
                    }
                }
                putJsonObject("outputAudioTranscription") {}
                putJsonArray("tools") {
                    add(
                        buildJsonObject {
                            putJsonArray("functionDeclarations") {
                                add(
                                    buildJsonObject {
                                        put("name", END_CONVERSATION)
                                        put("description", END_CONVERSATION_DESCRIPTION)
                                        // Blocking, so the assistant says nothing after the call.
                                        put("behavior", "BLOCKING")
                                    },
                                )
                                add(playTool())
                                add(artistTool())
                                add(videoTool())
                                add(downloadTool())
                                add(queueTool())
                                add(controlTool())
                            }
                        },
                    )
                }
            }
        }.toString()

        const val END_CONVERSATION_DESCRIPTION =
            "Ends the voice conversation and closes the assistant. Call it only after you have said a " +
                "short goodbye, right after the user's last turn clearly said they want to stop, leave or " +
                "say goodbye."

        /** The tool that plays a song: what to search for, and where when the user has said. */
        fun playTool() = buildJsonObject {
            put("name", PLAY_MUSIC)
            put("description", PLAY_MUSIC_DESCRIPTION)
            // Blocking, so the assistant says what plays only once it is found.
            put("behavior", "BLOCKING")
            putJsonObject("parameters") {
                put("type", "OBJECT")
                putJsonObject("properties") {
                    putJsonObject("query") {
                        put("type", "STRING")
                        put("description", PLAY_MUSIC_QUERY_DESCRIPTION)
                    }
                    putJsonObject("source") {
                        put("type", "STRING")
                        putJsonArray("enum") {
                            add(SOURCE_PHONE)
                            add(SOURCE_YOUTUBE)
                        }
                        put("description", PLAY_MUSIC_SOURCE_DESCRIPTION)
                    }
                }
                putJsonArray("required") { add("query") }
            }
        }

        /** The tool that plays an artist: who, and whether shuffled or as a radio. */
        fun artistTool() = buildJsonObject {
            put("name", PLAY_ARTIST)
            put("description", PLAY_ARTIST_DESCRIPTION)
            // Blocking, so the assistant says what plays only once it is found.
            put("behavior", "BLOCKING")
            putJsonObject("parameters") {
                put("type", "OBJECT")
                putJsonObject("properties") {
                    putJsonObject("artist") {
                        put("type", "STRING")
                        put("description", PLAY_ARTIST_NAME_DESCRIPTION)
                    }
                    putJsonObject("mode") {
                        put("type", "STRING")
                        putJsonArray("enum") {
                            add(MODE_SHUFFLE)
                            add(MODE_RADIO)
                        }
                        put("description", PLAY_ARTIST_MODE_DESCRIPTION)
                    }
                }
                putJsonArray("required") { add("artist") }
            }
        }

        const val PLAY_ARTIST_DESCRIPTION =
            "Plays an artist from YouTube Music, as their page's buttons do: their songs shuffled, or " +
                "their radio, songs by them and artists like them. Returns the artist's name as YouTube " +
                "Music spells it and what plays, or an error if no such artist was found."

        const val PLAY_ARTIST_NAME_DESCRIPTION =
            "The artist's or band's name, as the user said it. Keep it as it is spelled, not translated."

        const val PLAY_ARTIST_MODE_DESCRIPTION =
            "'radio' when the user asks for the artist's radio or mix, or for music like theirs; " +
                "otherwise leave it out, and their songs play shuffled."

        /** The tool that plays a video: what to search for, and whether on the phone. */
        fun videoTool() = buildJsonObject {
            put("name", PLAY_VIDEO)
            put("description", PLAY_VIDEO_DESCRIPTION)
            // Blocking, so the assistant says what plays only once it is found.
            put("behavior", "BLOCKING")
            putJsonObject("parameters") {
                put("type", "OBJECT")
                putJsonObject("properties") {
                    putJsonObject("query") {
                        put("type", "STRING")
                        put("description", PLAY_VIDEO_QUERY_DESCRIPTION)
                    }
                    putJsonObject("source") {
                        put("type", "STRING")
                        putJsonArray("enum") {
                            add(SOURCE_PHONE)
                            add(SOURCE_YOUTUBE)
                        }
                        put("description", PLAY_VIDEO_SOURCE_DESCRIPTION)
                    }
                }
                putJsonArray("required") { add("query") }
            }
        }

        /** The tool that controls what is playing: what to do, and by how much. */
        fun controlTool() = buildJsonObject {
            put("name", CONTROL_PLAYBACK)
            put("description", CONTROL_PLAYBACK_DESCRIPTION)
            // Blocking, so the assistant says what was done only once it is.
            put("behavior", "BLOCKING")
            putJsonObject("parameters") {
                put("type", "OBJECT")
                putJsonObject("properties") {
                    putJsonObject("action") {
                        put("type", "STRING")
                        putJsonArray("enum") { PlaybackAction.entries.forEach { add(it.value) } }
                        put("description", CONTROL_ACTION_DESCRIPTION)
                    }
                    putJsonObject("seconds") {
                        put("type", "NUMBER")
                        put("description", CONTROL_SECONDS_DESCRIPTION)
                    }
                    putJsonObject("speed") {
                        put("type", "NUMBER")
                        put("description", CONTROL_SPEED_DESCRIPTION)
                    }
                }
                putJsonArray("required") { add("action") }
            }
        }

        const val CONTROL_PLAYBACK_DESCRIPTION =
            "Controls what is playing, as the player's buttons do: the music, or the video when one is " +
                "open. Everything stays paused while you talk and plays on once you close, unless the " +
                "action is stop. Returns what is playing after it, or an error if it can't be done."

        const val CONTROL_ACTION_DESCRIPTION =
            "For music: 'next' song, 'previous' song or back to the start of this one, 'shuffle_on', " +
                "'shuffle_off', 'repeat_off', 'repeat_all' for the queue, 'repeat_one' for this song. For " +
                "a video: 'seek' forward or back, 'live' back to the live edge of a live stream, 'speed' " +
                "to play faster or slower. For either: 'stop', when the user wants it to stay stopped."

        const val CONTROL_SECONDS_DESCRIPTION =
            "For seek: how many seconds to go forward, or back when negative, such as 30 or -600."

        const val CONTROL_SPEED_DESCRIPTION =
            "For speed: one of 0.25, 0.5, 1, 1.25, 1.5, 2 and 3; 1 is normal speed."

        /** The tool that queues a song: what to search for, where, and whether next or at the end. */
        fun queueTool() = buildJsonObject {
            put("name", QUEUE_MUSIC)
            put("description", QUEUE_MUSIC_DESCRIPTION)
            // Blocking, so the assistant says what was queued only once it is.
            put("behavior", "BLOCKING")
            putJsonObject("parameters") {
                put("type", "OBJECT")
                putJsonObject("properties") {
                    putJsonObject("query") {
                        put("type", "STRING")
                        put("description", PLAY_MUSIC_QUERY_DESCRIPTION)
                    }
                    putJsonObject("source") {
                        put("type", "STRING")
                        putJsonArray("enum") {
                            add(SOURCE_PHONE)
                            add(SOURCE_YOUTUBE)
                        }
                        put("description", PLAY_MUSIC_SOURCE_DESCRIPTION)
                    }
                    putJsonObject("next") {
                        put("type", "BOOLEAN")
                        put("description", QUEUE_MUSIC_NEXT_DESCRIPTION)
                    }
                }
                putJsonArray("required") { add("query") }
            }
        }

        const val QUEUE_MUSIC_DESCRIPTION =
            "Adds a song to the queue of the music playing, without interrupting it: the best match " +
                "for the search among the music on the phone, or if there is none, on YouTube Music. " +
                "Returns the title and artists of the song queued and where, or an error if none was " +
                "found or nothing is playing, as there is then no queue."

        const val QUEUE_MUSIC_NEXT_DESCRIPTION =
            "True to play it right after the current song, when the user says next or after this " +
                "one; otherwise leave it out, and it goes to the end of the queue."

        /** The tool that downloads: what to search for, whether a song or a video, and as what. */
        fun downloadTool() = buildJsonObject {
            put("name", DOWNLOAD)
            put("description", DOWNLOAD_DESCRIPTION)
            // Blocking, so the assistant says what downloads only once it is found.
            put("behavior", "BLOCKING")
            putJsonObject("parameters") {
                put("type", "OBJECT")
                putJsonObject("properties") {
                    putJsonObject("query") {
                        put("type", "STRING")
                        put("description", DOWNLOAD_QUERY_DESCRIPTION)
                    }
                    putJsonObject("kind") {
                        put("type", "STRING")
                        putJsonArray("enum") {
                            add(KIND_SONG)
                            add(KIND_VIDEO)
                        }
                        put("description", DOWNLOAD_KIND_DESCRIPTION)
                    }
                    putJsonObject("format") {
                        put("type", "STRING")
                        putJsonArray("enum") {
                            add(FORMAT_MUSIC)
                            add(FORMAT_VIDEO)
                        }
                        put("description", DOWNLOAD_FORMAT_DESCRIPTION)
                    }
                }
                putJsonArray("required") {
                    add("query")
                    add("kind")
                }
            }
        }

        const val DOWNLOAD_DESCRIPTION =
            "Downloads the best match for the search to the phone: a song from YouTube Music, or a " +
                "video from YouTube, saved as music or as a video. Returns the title, with the artists or " +
                "channel, of what started downloading, or an error if nothing was found or it can't be " +
                "downloaded as asked: live streams can't be downloaded, and a song that is only audio " +
                "has no video."

        const val DOWNLOAD_QUERY_DESCRIPTION =
            "What to search for, as the user asked for it: a song's title and artist, or a video's " +
                "title, channel or topic. Keep names as they are spelled, not translated."

        const val DOWNLOAD_KIND_DESCRIPTION =
            "What the user is looking for: 'song' for a song or music, found on YouTube Music, " +
                "including asking for a song's music video; 'video' for any other video on YouTube."

        const val DOWNLOAD_FORMAT_DESCRIPTION =
            "What to save it as, only when the user has said: 'music' for the audio alone, 'video' for " +
                "the video, as for a song's music video. Otherwise leave it out: a song is saved as " +
                "music and a video as a video."

        const val PLAY_VIDEO_DESCRIPTION =
            "Plays a video in the video player: the best match for the search on YouTube, videos and " +
                "live streams, or among the video files on the phone when the source is 'phone'. " +
                "Returns the title of the video that plays, with its channel and whether it is live for " +
                "YouTube, or an error if none was found."

        const val PLAY_VIDEO_SOURCE_DESCRIPTION =
            "Set it to 'phone' only when the user has said the video is on the phone: a file, a " +
                "download, or a film or video of their own. Otherwise leave it out, and YouTube is " +
                "searched."

        const val PLAY_VIDEO_QUERY_DESCRIPTION =
            "What to search for, as the user asked for it: the video's title, its channel, its " +
                "topic, or a mix; on the phone, words of the file's name. Keep names as they are " +
                "spelled, not translated."

        const val PLAY_MUSIC_DESCRIPTION =
            "Plays a song, followed by songs like it: the best match for the search among the music on " +
                "the phone, or if there is none, on YouTube Music. Returns the title and artists of the " +
                "song that plays, or an error if none was found."

        const val PLAY_MUSIC_SOURCE_DESCRIPTION =
            "Set it only when the user has said where the song is: 'phone' if it is on the phone, " +
                "downloaded or their own music, 'youtube' if it is on YouTube or YouTube Music. Otherwise " +
                "leave it out."

        const val PLAY_MUSIC_QUERY_DESCRIPTION =
            "What to search for, as the user asked for it: a song's title, its artist, or both, the " +
                "title first. Keep the names as they are spelled, not translated."

        /** Where the user said a song is, from a call's `source`. */
        fun JsonObject?.source() = when (this?.get("source")?.jsonPrimitive?.content) {
            SOURCE_PHONE -> PlaySource.PHONE
            SOURCE_YOUTUBE -> PlaySource.YOUTUBE
            else -> PlaySource.ANY
        }

        fun JsonObject.flag(name: String) = this[name]?.jsonPrimitive?.booleanOrNull == true

        fun JsonObject.text(name: String) =
            (this[name] as? JsonObject)?.get("text")?.jsonPrimitive?.content?.takeIf { it.isNotEmpty() }

        /** Whether Gemini closed the connection over the API key. */
        fun String.isKeyRejection() = contains("API key", ignoreCase = true)
    }
}
