package dev.odest.some.assistant

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException
import java.util.concurrent.TimeUnit

/** What checking a Gemini API key found. */
enum class KeyCheckResult {
    VALID,

    /** Gemini turned the key down: it is wrong, revoked, or can't use the Gemini API. */
    INVALID,

    /** Gemini couldn't be reached. */
    OFFLINE,

    /** Gemini answered, but not whether the key works, as when it is busy. */
    FAILED,
}

/** Checks Gemini API keys before they are kept. */
object GeminiKey {

    /** Lists a single model: the lightest request that needs a working key, and free of quota. */
    private const val CHECK_URL = "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1"

    private val client = OkHttpClient.Builder()
        .callTimeout(15, TimeUnit.SECONDS)
        .build()

    suspend fun check(key: String): KeyCheckResult = withContext(Dispatchers.IO) {
        // In a header rather than the URL, so it stays out of logs that keep URLs.
        val request = Request.Builder()
            .url(CHECK_URL)
            .header("x-goog-api-key", key)
            .build()
        try {
            client.newCall(request).execute().use { response ->
                when (response.code) {
                    in 200..299 -> KeyCheckResult.VALID
                    // A wrong key is a 400 (API_KEY_INVALID); a key without access, 401 or 403.
                    400, 401, 403 -> KeyCheckResult.INVALID
                    else -> KeyCheckResult.FAILED
                }
            }
        } catch (_: IOException) {
            KeyCheckResult.OFFLINE
        }
    }
}
