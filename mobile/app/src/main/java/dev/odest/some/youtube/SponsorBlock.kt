package dev.odest.some.youtube

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException
import java.security.MessageDigest
import java.util.concurrent.TimeUnit

/**
 * A part of a video that SponsorBlock's users marked to skip, such as a sponsor read.
 *
 * @property category What it is, which the player names once it is skipped.
 */
data class SkipSegment(val startMs: Long, val endMs: Long, val category: Category) {
    enum class Category(val apiName: String) {
        SPONSOR("sponsor"),
        SELF_PROMOTION("selfpromo"),
        INTERACTION("interaction"),
    }
}

/**
 * Fetches the segments to skip in YouTube videos from SponsorBlock. Only the sponsor, self-promotion
 * and interaction reminder segments are asked for.
 *
 * The request names the video only by the first characters of its ID's SHA-256 hash, so the
 * server doesn't learn which video is watched; the answer covers every video sharing them, and the
 * ones for this video are picked out here.
 */
object SponsorBlock {

    private const val API_URL = "https://sponsor.ajay.app/api/skipSegments"

    /** How many characters of the hash to send; SponsorBlock's documentation suggests 4. */
    private const val HASH_PREFIX_LENGTH = 4

    private val client = OkHttpClient.Builder()
        .callTimeout(10, TimeUnit.SECONDS)
        .build()

    private val json = Json { ignoreUnknownKeys = true }

    /** The segments to skip in the video [videoId], in order and not overlapping; empty if it has none. */
    suspend fun skipSegments(videoId: String): List<SkipSegment> = withContext(Dispatchers.IO) {
        val url = API_URL.toHttpUrl().newBuilder()
            .addPathSegment(hashPrefix(videoId))
            .addQueryParameter("categories", SkipSegment.Category.entries.joinToString(",", "[", "]") { "\"${it.apiName}\"" })
            .addQueryParameter("actionTypes", "[\"skip\"]")
            .build()
        client.newCall(Request.Builder().url(url).build()).execute().use { response ->
            // SponsorBlock answers 404 when no video sharing the prefix has segments.
            if (response.code == 404) return@withContext emptyList()
            if (!response.isSuccessful) throw IOException("SponsorBlock answered ${response.code}")
            parseSkipSegments(response.body.string(), videoId)
        }
    }

    private fun hashPrefix(videoId: String): String =
        MessageDigest.getInstance("SHA-256")
            .digest(videoId.toByteArray())
            .joinToString("") { "%02x".format(it) }
            .take(HASH_PREFIX_LENGTH)

    /**
     * The segments of [videoId] in a SponsorBlock answer, which lists every video sharing its hash
     * prefix. Segments that overlap or touch become one, so skipping one doesn't land inside the
     * next.
     */
    internal fun parseSkipSegments(body: String, videoId: String): List<SkipSegment> {
        val segments = json.decodeFromString<List<VideoSegments>>(body)
            .filter { it.videoID == videoId }
            .flatMap { it.segments }
            .filter { it.actionType == "skip" && it.segment.size == 2 }
            .mapNotNull { segment ->
                val category = SkipSegment.Category.entries.firstOrNull { it.apiName == segment.category }
                    ?: return@mapNotNull null
                val startMs = (segment.segment[0] * 1_000).toLong()
                val endMs = (segment.segment[1] * 1_000).toLong()
                if (endMs > startMs) SkipSegment(startMs, endMs, category) else null
            }
            .sortedBy { it.startMs }
        return segments.fold(mutableListOf()) { merged, segment ->
            val last = merged.lastOrNull()
            if (last != null && segment.startMs <= last.endMs) {
                merged[merged.lastIndex] = last.copy(endMs = maxOf(last.endMs, segment.endMs))
            } else {
                merged += segment
            }
            merged
        }
    }

    @Serializable
    private class VideoSegments(val videoID: String, val segments: List<Segment>)

    @Serializable
    private class Segment(val segment: List<Double>, val category: String, val actionType: String)
}
