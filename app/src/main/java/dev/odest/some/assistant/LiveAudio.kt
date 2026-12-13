package dev.odest.some.assistant

import android.Manifest
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import androidx.annotation.RequiresPermission
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import java.io.IOException

/** The microphone couldn't be opened or read, such as while another app holds it. */
class LiveMicrophoneException(message: String) : IOException(message)

/**
 * The user's voice for the Live API: 16 kHz mono 16-bit little-endian PCM, as it takes it.
 *
 * Recorded as for a call, so Android takes the assistant's own voice out of it; otherwise the
 * microphone would hear the assistant and the model would take that for the user.
 */
internal object LiveMicrophone {

    const val SAMPLE_RATE = 16_000

    private const val CHANNEL = AudioFormat.CHANNEL_IN_MONO
    private const val ENCODING = AudioFormat.ENCODING_PCM_16BIT

    /** A twentieth of a second per chunk: short enough that the model hears the user at once. */
    private const val CHUNK_BYTES = SAMPLE_RATE / 20 * Short.SIZE_BYTES

    /** Room for a second, so a busy moment doesn't lose any. */
    private const val BUFFER_BYTES = SAMPLE_RATE * Short.SIZE_BYTES

    /**
     * Records while collected, in chunks of PCM bytes, and stops once collection stops.
     *
     * @throws LiveMicrophoneException If the microphone can't be opened or read.
     */
    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun listen(): Flow<ByteArray> = flow {
        val minBuffer = AudioRecord.getMinBufferSize(SAMPLE_RATE, CHANNEL, ENCODING)
        if (minBuffer <= 0) throw LiveMicrophoneException("Can't record at $SAMPLE_RATE Hz ($minBuffer)")
        val record = AudioRecord(
            MediaRecorder.AudioSource.VOICE_COMMUNICATION,
            SAMPLE_RATE,
            CHANNEL,
            ENCODING,
            maxOf(minBuffer, BUFFER_BYTES),
        )
        // Most devices cancel the echo for this source by themselves; this makes sure where it can.
        val echoCanceler = if (AcousticEchoCanceler.isAvailable()) {
            AcousticEchoCanceler.create(record.audioSessionId)?.apply { enabled = true }
        } else {
            null
        }
        try {
            if (record.state != AudioRecord.STATE_INITIALIZED) throw LiveMicrophoneException("Couldn't open the microphone")
            record.startRecording()
            if (record.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
                throw LiveMicrophoneException("Couldn't start recording")
            }
            while (true) {
                val chunk = ByteArray(CHUNK_BYTES)
                var filled = 0
                while (filled < chunk.size) {
                    val read = record.read(chunk, filled, chunk.size - filled)
                    if (read < 0) throw LiveMicrophoneException("Couldn't read the microphone ($read)")
                    filled += read
                }
                emit(chunk)
            }
        } finally {
            echoCanceler?.release()
            record.release()
        }
    }.flowOn(Dispatchers.IO)
}

/**
 * Plays the assistant's voice as it arrives: 24 kHz mono 16-bit little-endian PCM, as the Live API
 * sends it. Each chunk queues after the one before.
 */
internal class LiveSpeaker {

    private val track = AudioTrack.Builder()
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_ASSISTANT)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build(),
        )
        .setAudioFormat(
            AudioFormat.Builder()
                .setSampleRate(SAMPLE_RATE)
                .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .build(),
        )
        .setBufferSizeInBytes(
            maxOf(
                AudioTrack.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT),
                SAMPLE_RATE * Short.SIZE_BYTES,
            ),
        )
        .setTransferMode(AudioTrack.MODE_STREAM)
        .build()

    /** Queues [pcm] to play; blocks while the buffer is full, so call it off the main thread. */
    fun play(pcm: ByteArray) {
        if (track.playState != AudioTrack.PLAYSTATE_PLAYING) track.play()
        track.write(pcm, 0, pcm.size)
    }

    /** Stops at once and drops what is queued, as when the user talks over the assistant. */
    fun clear() {
        track.pause()
        track.flush()
    }

    fun release() {
        track.release()
    }

    private companion object {
        const val SAMPLE_RATE = 24_000
    }
}
