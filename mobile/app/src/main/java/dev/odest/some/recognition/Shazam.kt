package dev.odest.some.recognition

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.TimeZone
import java.util.UUID
import java.util.concurrent.TimeUnit

/**
 * A song Shazam recognised.
 *
 * @property artist The artists, as Shazam names them for display.
 * @property coverUrl The album cover, or null if Shazam has none.
 */
data class RecognizedSong(val title: String, val artist: String, val coverUrl: String?)

/**
 * Asks Shazam which song a [ShazamSignature] belongs to, through the endpoint its own apps use.
 * It is not a public API: it needs no key or account, but isn't documented and may change. Only
 * the signature is sent, never the audio.
 */
object Shazam {

    private const val HOST = "amp.shazam.com"
    private const val LANGUAGE = "en-US"
    private const val COUNTRY = "US"

    /** Shazam's apps send these; without them the endpoint may refuse the request. */
    private const val PLATFORM = "IPHONE"
    private const val APP_VERSION = "14.1.0"
    private const val USER_AGENT =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36"

    private val JSON_TYPE = "application/json".toMediaType()

    private val client = OkHttpClient.Builder()
        .callTimeout(15, TimeUnit.SECONDS)
        .build()

    private val json = Json { ignoreUnknownKeys = true }

    /**
     * The song [signature] was made from, or null if Shazam doesn't know it.
     *
     * @throws IOException If Shazam can't be reached or answers with an error.
     */
    suspend fun identify(signature: ShazamSignature): RecognizedSong? = withContext(Dispatchers.IO) {
        val request = Request.Builder()
            .url(tagUrl())
            .header("X-Shazam-Platform", PLATFORM)
            .header("X-Shazam-AppVersion", APP_VERSION)
            .header("Accept-Language", LANGUAGE)
            .header("User-Agent", USER_AGENT)
            .post(requestBody(signature).toString().toRequestBody(JSON_TYPE))
            .build()
        client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) throw IOException("Shazam answered ${response.code}")
            parseTagResponse(response.body.string())
        }
    }

    /** A new tag each time, under random IDs as the apps use; Shazam ties nothing else to them. */
    private fun tagUrl(): HttpUrl = HttpUrl.Builder()
        .scheme("https")
        .host(HOST)
        .addPathSegments("discovery/v5/$LANGUAGE/$COUNTRY/iphone/-/tag")
        .addPathSegment(UUID.randomUUID().toString().uppercase())
        .addPathSegment(UUID.randomUUID().toString().uppercase())
        .addQueryParameter("sync", "true")
        .addQueryParameter("webv3", "true")
        .addQueryParameter("sampling", "true")
        .addQueryParameter("connected", "")
        .addQueryParameter("shazamapiversion", "v3")
        .addQueryParameter("sharehub", "true")
        .addQueryParameter("hubv5minorversion", "v5.1")
        .addQueryParameter("hidelb", "true")
        .addQueryParameter("video", "v3")
        .build()

    private fun requestBody(signature: ShazamSignature): JsonObject = buildJsonObject {
        put("timezone", TimeZone.getDefault().id)
        putJsonObject("signature") {
            put("uri", signature.toUri())
            put("samplems", signature.sampleCount * 1_000L / ShazamSignature.SAMPLE_RATE)
        }
        put("timestamp", System.currentTimeMillis())
        putJsonObject("context") {}
        putJsonObject("geolocation") {}
    }

    /**
     * The song in an answer from the tag endpoint, or null if it matched none. A match comes with
     * one track; there is no score, and no match comes as an empty list of matches.
     */
    internal fun parseTagResponse(body: String): RecognizedSong? {
        val response = json.decodeFromString<TagResponse>(body)
        if (response.matches.isEmpty()) return null
        val track = response.track ?: return null
        val title = track.title?.trim().orEmpty()
        val artist = track.subtitle?.trim().orEmpty()
        if (title.isEmpty() || artist.isEmpty()) return null
        return RecognizedSong(
            title = title,
            artist = artist,
            coverUrl = (track.images?.coverarthq ?: track.images?.coverart)?.takeIf { it.isNotBlank() },
        )
    }

    @Serializable
    private class TagResponse(val matches: List<JsonObject> = emptyList(), val track: Track? = null)

    @Serializable
    private class Track(val title: String? = null, val subtitle: String? = null, val images: Images? = null)

    @Serializable
    private class Images(val coverart: String? = null, val coverarthq: String? = null)
}
