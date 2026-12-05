package dev.odest.remedia.download

import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import java.io.File
import java.io.FileDescriptor
import java.io.IOException
import java.nio.ByteBuffer

/** Room for one sample when the stream doesn't say how big its biggest is. */
private const val DEFAULT_SAMPLE_BUFFER_BYTES = 4 shl 20

/**
 * Muxes YouTube's separate [video] and [audio] files into one MP4 written to [output], copying
 * the samples as they are, without converting either. The two tracks are interleaved by time,
 * as players read them best.
 */
internal suspend fun muxVideo(video: File, audio: File, output: FileDescriptor) {
    val videoInput = MediaExtractor()
    val audioInput = MediaExtractor()
    val muxer = MediaMuxer(output, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
    try {
        videoInput.setDataSource(video.path)
        audioInput.setDataSource(audio.path)
        val tracks = listOf(
            Track(videoInput, muxer, "video/"),
            Track(audioInput, muxer, "audio/"),
        )
        val buffer = ByteBuffer.allocate(tracks.maxOf { it.maxSampleBytes })
        val info = MediaCodec.BufferInfo()
        muxer.start()
        while (true) {
            currentCoroutineContext().ensureActive()
            // The track whose next sample comes first in time, until both run out.
            val track = tracks.filter { !it.done }.minByOrNull { it.input.sampleTime } ?: break
            val size = track.input.readSampleData(buffer, 0)
            if (size < 0) {
                track.done = true
                continue
            }
            val keyFrame = track.input.sampleFlags and MediaExtractor.SAMPLE_FLAG_SYNC != 0
            info.set(0, size, track.input.sampleTime, if (keyFrame) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
            muxer.writeSampleData(track.outputIndex, buffer, info)
            track.input.advance()
        }
        muxer.stop()
    } finally {
        // stop() throws if nothing was written; release() frees the muxer either way.
        muxer.release()
        videoInput.release()
        audioInput.release()
    }
}

/** One input track and where it goes in the muxer. */
private class Track(val input: MediaExtractor, muxer: MediaMuxer, mimePrefix: String) {
    val outputIndex: Int
    val maxSampleBytes: Int
    var done = false

    init {
        val index = (0 until input.trackCount).firstOrNull {
            input.getTrackFormat(it).getString(MediaFormat.KEY_MIME).orEmpty().startsWith(mimePrefix)
        } ?: throw IOException("No $mimePrefix track to mux")
        input.selectTrack(index)
        val format = input.getTrackFormat(index)
        maxSampleBytes = if (format.containsKey(MediaFormat.KEY_MAX_INPUT_SIZE)) {
            maxOf(format.getInteger(MediaFormat.KEY_MAX_INPUT_SIZE), DEFAULT_SAMPLE_BUFFER_BYTES)
        } else {
            DEFAULT_SAMPLE_BUFFER_BYTES
        }
        outputIndex = muxer.addTrack(format)
    }
}
