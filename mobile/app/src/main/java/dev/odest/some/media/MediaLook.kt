package dev.odest.some.media

import android.content.Context
import android.graphics.Bitmap
import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import androidx.core.graphics.scale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.sqrt

/** A frame of a video is at most this many times as wide as it is high. */
private const val WIDEST = 4

/** How much of a file is listened to at most, so a long one doesn't take minutes. */
private const val HEARD_SECONDS = 900.0

private const val CODEC_TIMEOUT_US = 10_000L
private const val LOUDNESS_INTERVAL_MS = 200L

/** Frames of the video at [uri] near [times], in seconds, each about [height] pixels high, with its place among them. */
internal fun framesOf(context: Context, uri: Uri, times: List<Double>, height: Int): Flow<IndexedValue<Bitmap>> = flow {
    val retriever = MediaMetadataRetriever()
    try {
        retriever.setDataSource(context, uri)
        times.forEachIndexed { index, second ->
            currentCoroutineContext().ensureActive()
            retriever.frameAt((second * 1_000_000).toLong(), height)?.let { emit(IndexedValue(index, it)) }
        }
    } finally {
        retriever.release()
    }
}.flowOn(Dispatchers.IO)

private fun MediaMetadataRetriever.frameAt(timeUs: Long, height: Int): Bitmap? {
    val option = MediaMetadataRetriever.OPTION_CLOSEST_SYNC
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
        // Fitted into that, so it keeps its proportions.
        return getScaledFrameAtTime(timeUs, option, height * WIDEST, height)
    }
    val frame = getFrameAtTime(timeUs, option) ?: return null
    return frame.scale((frame.width * height / frame.height).coerceAtLeast(1), height)
}

/**
 * How loud the sound of the file at [uri] is in each of [parts] parts of the same length, from 0 to 1,
 * where 1 is the loudest so far. It comes again and again as more of the file is known.
 */
internal fun loudnessOf(context: Context, uri: Uri, seconds: Double, parts: Int): Flow<FloatArray> = flow {
    val extractor = MediaExtractor()
    var codec: MediaCodec? = null
    try {
        extractor.setDataSource(context, uri, null)
        val track = (0 until extractor.trackCount).firstOrNull { extractor.getTrackFormat(it).isAudio } ?: return@flow
        extractor.selectTrack(track)
        val format = extractor.getTrackFormat(track)
        codec = MediaCodec.createDecoderByType(format.getString(MediaFormat.KEY_MIME)!!)
        codec.configure(format, null, null, 0)
        codec.start()

        val loudness = Loudness(seconds, parts)
        val info = MediaCodec.BufferInfo()
        var output = codec.outputFormat
        var fed = false
        var told = System.currentTimeMillis()
        while (true) {
            currentCoroutineContext().ensureActive()
            if (!fed) {
                val index = codec.dequeueInputBuffer(CODEC_TIMEOUT_US)
                if (index >= 0) {
                    val size = extractor.readSampleData(codec.getInputBuffer(index)!!, 0)
                    fed = size < 0
                    val flags = if (fed) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0
                    codec.queueInputBuffer(index, 0, size.coerceAtLeast(0), extractor.sampleTime.coerceAtLeast(0), flags)
                    extractor.advance()
                }
            }
            val index = codec.dequeueOutputBuffer(info, CODEC_TIMEOUT_US)
            if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) output = codec.outputFormat
            if (index < 0) continue
            codec.getOutputBuffer(index)?.let { loudness.add(it, info, output) }
            codec.releaseOutputBuffer(index, false)
            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
            // Enough of this part of a long file is known, so the next one follows.
            loudness.skipFrom(info.presentationTimeUs)?.let { next ->
                extractor.seekTo(next, MediaExtractor.SEEK_TO_CLOSEST_SYNC)
                codec.flush()
                fed = false
            }
            if (System.currentTimeMillis() - told > LOUDNESS_INTERVAL_MS) {
                emit(loudness.soFar())
                told = System.currentTimeMillis()
            }
        }
        emit(loudness.soFar())
    } finally {
        codec?.release()
        extractor.release()
    }
}.flowOn(Dispatchers.IO)

private val MediaFormat.isAudio get() = getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true

/** Gathers how loud the [parts] parts of a file are that is [seconds] long. */
private class Loudness(seconds: Double, private val parts: Int) {
    private val partUs = (seconds * 1_000_000 / parts).coerceAtLeast(1.0)
    private val enoughUs = HEARD_SECONDS * 1_000_000 / parts
    private val squares = DoubleArray(parts)
    private val counts = LongArray(parts)

    /** How much of each part was heard, in microseconds. */
    private val heard = DoubleArray(parts)

    private fun partAt(timeUs: Double) = (timeUs / partUs).toInt().coerceIn(0, parts - 1)

    fun add(sound: ByteBuffer, info: MediaCodec.BufferInfo, format: MediaFormat) {
        val channels = format.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
        val frameUs = 1_000_000.0 / format.getInteger(MediaFormat.KEY_SAMPLE_RATE)
        val encoding =
            if (format.containsKey(MediaFormat.KEY_PCM_ENCODING)) format.getInteger(MediaFormat.KEY_PCM_ENCODING)
            else AudioFormat.ENCODING_PCM_16BIT
        sound.order(ByteOrder.nativeOrder())
        val samples = when (encoding) {
            AudioFormat.ENCODING_PCM_FLOAT -> FloatArray(info.size / Float.SIZE_BYTES).also(sound.asFloatBuffer()::get)
            AudioFormat.ENCODING_PCM_16BIT -> {
                val shorts = ShortArray(info.size / Short.SIZE_BYTES).also(sound.asShortBuffer()::get)
                FloatArray(shorts.size) { shorts[it] / 32_768f }
            }
            else -> return
        }
        for (frame in 0 until samples.size / channels) {
            val part = partAt(info.presentationTimeUs + frame * frameUs)
            // One channel says enough.
            val sample = samples[frame * channels].toDouble()
            squares[part] += sample * sample
            counts[part]++
            heard[part] += frameUs
        }
    }

    /** Where to go on once enough of what is at [timeUs] was heard, or null to stay there. */
    fun skipFrom(timeUs: Long): Long? {
        val part = partAt(timeUs.toDouble())
        val next = (part + 1) * partUs
        if (part == parts - 1 || heard[part] < enoughUs || partUs < enoughUs * 2) return null
        return next.toLong()
    }

    fun soFar(): FloatArray {
        val means = FloatArray(parts) { if (counts[it] > 0) sqrt(squares[it] / counts[it]).toFloat() else 0f }
        val loudest = means.max().takeIf { it > 0 } ?: 1f
        return FloatArray(parts) { means[it] / loudest }
    }
}
