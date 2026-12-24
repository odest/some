package dev.odest.some.download

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException
import java.util.concurrent.TimeUnit

private val httpClient by lazy {
    OkHttpClient.Builder()
        // A network switch can stall a connection for good; these end it so it can be retried.
        .connectTimeout(30, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()
}

/** The body at [url], such as a cover image. */
internal suspend fun fetchBytes(url: String): ByteArray = withContext(Dispatchers.IO) {
    httpClient.newCall(Request.Builder().url(url).build()).execute().use { response ->
        if (!response.isSuccessful) throw IOException("$url answered HTTP ${response.code}")
        response.body.bytes()
    }
}
