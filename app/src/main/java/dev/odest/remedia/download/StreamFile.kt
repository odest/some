package dev.odest.remedia.download

import dev.odest.remedia.youtube.MusicAudioStream
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.IOException

/** How much each request asks for when YouTube doesn't set a limit. */
private const val DEFAULT_CHUNK_BYTES = 1L shl 20

private val httpClient by lazy { OkHttpClient() }

/** The body at [url], such as a cover image. Blocks, so call it off the main thread. */
internal fun fetchBytes(url: String): ByteArray =
    httpClient.newCall(Request.Builder().url(url).build()).execute().use { response ->
        if (!response.isSuccessful) throw IOException("$url answered HTTP ${response.code}")
        response.body.bytes()
    }

/**
 * Saves the whole stream to [file], in range requests no bigger than YouTube allows. Blocks, so
 * call it off the main thread.
 *
 * @param onProgress Called as bytes arrive, with how many have and how many there are in all.
 */
internal fun MusicAudioStream.saveTo(file: File, onProgress: (saved: Long, total: Long) -> Unit = { _, _ -> }) {
    val chunk = rangeChunkSizeBytes.takeIf { it > 0 } ?: DEFAULT_CHUNK_BYTES
    val buffer = ByteArray(64 * 1024)
    file.outputStream().buffered().use { out ->
        var saved = 0L
        var total: Long? = null
        while (total == null || saved < total) {
            val request = Request.Builder()
                .url(url)
                .apply { headers.forEach { (name, value) -> header(name, value) } }
                .header("Range", "bytes=$saved-${saved + chunk - 1}")
                .build()
            httpClient.newCall(request).execute().use { response ->
                if (response.code != 206) throw IOException("Audio request answered HTTP ${response.code}")
                // "bytes 0-1048575/3456789"
                val length = response.header("Content-Range")?.substringAfterLast('/')?.toLongOrNull()
                    ?: throw IOException("Audio response has no length")
                total = length
                val start = saved
                response.body.byteStream().use { input ->
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        out.write(buffer, 0, read)
                        saved += read
                        onProgress(saved, length)
                    }
                }
                if (saved == start) throw IOException("Audio response was empty")
            }
        }
    }
}
