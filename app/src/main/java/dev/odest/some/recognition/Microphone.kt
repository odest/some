package dev.odest.some.recognition

import android.Manifest
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import androidx.annotation.RequiresPermission
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import java.io.IOException

/** The microphone couldn't be opened or read, such as while another app holds it. */
class MicrophoneException(message: String) : IOException(message)

/**
 * The sound around the phone, through its microphone, as the 16 kHz mono 16-bit audio signatures
 * are made from. Android converts from whatever the microphone records at; every device supports
 * recording at 16 kHz.
 */
internal object Microphone {

    private const val CHANNEL = AudioFormat.CHANNEL_IN_MONO
    private const val ENCODING = AudioFormat.ENCODING_PCM_16BIT

    /** A tenth of a second, in samples: how much each chunk holds. */
    private const val CHUNK_SAMPLES = ShazamSignature.SAMPLE_RATE / 10

    /** Room for a second of audio, so a busy moment doesn't lose any. */
    private const val BUFFER_BYTES = ShazamSignature.SAMPLE_RATE * Short.SIZE_BYTES

    /**
     * Records while collected, in chunks of a tenth of a second, and stops once collection stops.
     *
     * @throws MicrophoneException If the microphone can't be opened or read.
     */
    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun listen(): Flow<ShortArray> = flow {
        val minBuffer = AudioRecord.getMinBufferSize(ShazamSignature.SAMPLE_RATE, CHANNEL, ENCODING)
        if (minBuffer <= 0) throw MicrophoneException("Can't record at ${ShazamSignature.SAMPLE_RATE} Hz ($minBuffer)")
        val record = AudioRecord(
            MediaRecorder.AudioSource.MIC,
            ShazamSignature.SAMPLE_RATE,
            CHANNEL,
            ENCODING,
            maxOf(minBuffer, BUFFER_BYTES),
        )
        try {
            if (record.state != AudioRecord.STATE_INITIALIZED) throw MicrophoneException("Couldn't open the microphone")
            record.startRecording()
            if (record.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
                throw MicrophoneException("Couldn't start recording")
            }
            while (true) {
                val chunk = ShortArray(CHUNK_SAMPLES)
                var filled = 0
                while (filled < chunk.size) {
                    val read = record.read(chunk, filled, chunk.size - filled)
                    if (read < 0) throw MicrophoneException("Couldn't read the microphone ($read)")
                    filled += read
                }
                emit(chunk)
            }
        } finally {
            record.release()
        }
    }.flowOn(Dispatchers.IO)
}
