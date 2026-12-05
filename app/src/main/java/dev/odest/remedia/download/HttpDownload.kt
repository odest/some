package dev.odest.remedia.download

import dev.odest.remedia.youtube.MusicAudioStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.TimeUnit

/** A file on YouTube's servers to download: its URL and the headers it must be fetched with. */
internal class RemoteFile(
    val url: String,
    val headers: Map<String, String> = emptyMap(),
    /** The most one request may ask for; YouTube refuses or throttles bigger ranges. */
    val chunkBytes: Long = DEFAULT_CHUNK_BYTES,
)

/** YouTube answered 403: its stream URLs expire, so the stream must be looked up again. */
internal class ExpiredUrlException(url: String) : IOException("$url has expired")

/** One request's worth, as NewPipe's downloader also asks for small blocks. */
private const val DEFAULT_CHUNK_BYTES = 1L shl 20

/** How often a failed request is tried again before the download fails. */
private const val CHUNK_ATTEMPTS = 3

private val httpClient by lazy {
    OkHttpClient.Builder()
        // A network switch can stall a connection for good; these end it so it can be retried.
        .connectTimeout(30, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()
}

internal fun MusicAudioStream.toRemoteFile() = RemoteFile(
    url = url,
    headers = headers,
    chunkBytes = rangeChunkSizeBytes.takeIf { it > 0 } ?: DEFAULT_CHUNK_BYTES,
)

/**
 * Downloads [remote] into [file] in range requests, continuing after the bytes [file] already
 * holds, so a download interrupted part way resumes. A request that fails is tried again from
 * where it stopped; a 403 ends the download with [ExpiredUrlException], for the caller to look
 * the stream up again and resume.
 *
 * @param onProgress Called as bytes arrive, with how many [file] has and how many there are in all.
 */
internal suspend fun RemoteFile.downloadTo(file: File, onProgress: (saved: Long, total: Long) -> Unit = { _, _ -> }) =
    withContext(Dispatchers.IO) {
        val buffer = ByteArray(64 * 1024)
        var saved = if (file.exists()) file.length() else 0L
        var total: Long? = null
        var failures = 0
        FileOutputStream(file, /* append = */ true).use { out ->
            while (total.let { it == null || saved < it }) {
                val request = Request.Builder()
                    .url(url)
                    .apply { headers.forEach { (name, value) -> header(name, value) } }
                    .header("Range", "bytes=$saved-${saved + chunkBytes - 1}")
                    .build()
                try {
                    httpClient.newCall(request).execute().use { response ->
                        when (response.code) {
                            206 -> Unit
                            403 -> throw ExpiredUrlException(url)
                            // The file already holds every byte: a finished download being resumed.
                            416 -> if (saved > 0) return@withContext else throw IOException("$url answered HTTP 416")
                            else -> throw IOException("$url answered HTTP ${response.code} to a range request")
                        }
                        // "bytes 0-1048575/3456789"
                        val length = response.header("Content-Range")?.substringAfterLast('/')?.toLongOrNull()
                            ?: throw IOException("$url didn't say how long it is")
                        total = length
                        val start = saved
                        response.body.byteStream().use { input ->
                            while (true) {
                                coroutineContext.ensureActive()
                                val read = input.read(buffer)
                                if (read < 0) break
                                out.write(buffer, 0, read)
                                saved += read
                                onProgress(saved, length)
                            }
                        }
                        if (saved == start && saved < length) throw IOException("$url sent nothing")
                    }
                    failures = 0
                } catch (e: ExpiredUrlException) {
                    throw e
                } catch (e: IOException) {
                    // Keeps what arrived; the next attempt asks for the rest.
                    out.flush()
                    if (++failures >= CHUNK_ATTEMPTS) throw e
                    delay(1_000L * failures)
                }
            }
        }
    }

/** The body at [url], such as a cover image. */
internal suspend fun fetchBytes(url: String): ByteArray = withContext(Dispatchers.IO) {
    httpClient.newCall(Request.Builder().url(url).build()).execute().use { response ->
        if (!response.isSuccessful) throw IOException("$url answered HTTP ${response.code}")
        response.body.bytes()
    }
}
