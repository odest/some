package dev.odest.some.recognition

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Base64
import java.util.Locale
import java.util.zip.CRC32
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.sin

/**
 * A peak in the spectrum of the audio: [frequencyBin] is the frequency in 1/64ths of an FFT bin,
 * [magnitude] its loudness, and [fftPass] the moment it happens, counted in steps of 128 samples.
 */
class FrequencyPeak(val fftPass: Int, val magnitude: Int, val frequencyBin: Int)

/**
 * The fingerprint Shazam recognises a song by: the peaks of the audio, sorted into four frequency
 * bands. [bands] holds the peaks of each band in order of time.
 *
 * Ported from SongRec (https://github.com/marin-m/SongRec, GPL-3.0+) through Audile's `songrecfp`
 * module (https://github.com/AudileTeam/Audile), which are both Rust. Follow their
 * `algorithm.rs` and `signature_format.rs` line by line when changing anything here; a small
 * numerical difference changes which peaks are found.
 */
class ShazamSignature(val sampleCount: Int, val bands: List<List<FrequencyPeak>>) {

    /** The signature as the `data:` URI that Shazam's tag endpoint takes. */
    fun toUri(): String = URI_PREFIX + Base64.getEncoder().encodeToString(toBinary())

    private fun toBinary(): ByteArray {
        val bandBlobs = bands.mapIndexedNotNull { band, peaks ->
            if (peaks.isEmpty()) null else band to encodePeaks(peaks)
        }
        val total = HEADER_SIZE + BODY_HEADER_SIZE +
            bandBlobs.sumOf { (_, blob) -> BAND_HEADER_SIZE + blob.size + paddingFor(blob.size) }

        val buffer = ByteBuffer.allocate(total).order(ByteOrder.LITTLE_ENDIAN)
        buffer.putInt(MAGIC_1)
        buffer.putInt(0) // CRC-32, written below
        buffer.putInt(total - HEADER_SIZE)
        buffer.putInt(MAGIC_2)
        repeat(3) { buffer.putInt(0) }
        buffer.putInt(SAMPLE_RATE_ID_16_KHZ shl 27)
        repeat(2) { buffer.putInt(0) }
        buffer.putInt(sampleCount + (SAMPLE_RATE * 0.24f).toInt())
        buffer.putInt(FIXED_VALUE)

        buffer.putInt(BODY_MAGIC)
        buffer.putInt(total - HEADER_SIZE)
        for ((band, blob) in bandBlobs) {
            buffer.putInt(BAND_MAGIC + band)
            buffer.putInt(blob.size)
            buffer.put(blob)
            repeat(paddingFor(blob.size)) { buffer.put(0) }
        }

        val bytes = buffer.array()
        val crc = CRC32()
        crc.update(bytes, CRC_START, bytes.size - CRC_START)
        buffer.putInt(CRC_OFFSET, crc.value.toInt())
        return bytes
    }

    private fun encodePeaks(peaks: List<FrequencyPeak>): ByteArray {
        val out = ByteBuffer.allocate(peaks.size * (PEAK_SIZE + PASS_JUMP_SIZE)).order(ByteOrder.LITTLE_ENDIAN)
        var pass = 0
        for (peak in peaks) {
            if (peak.fftPass - pass >= MAX_PASS_STEP) {
                // Too far from the last peak for one byte: write where we are in full.
                out.put(PASS_JUMP_MARKER.toByte())
                out.putInt(peak.fftPass)
                pass = peak.fftPass
            }
            out.put((peak.fftPass - pass).toByte())
            out.putShort(peak.magnitude.toShort())
            out.putShort(peak.frequencyBin.toShort())
            pass = peak.fftPass
        }
        return out.array().copyOf(out.position())
    }

    private fun paddingFor(size: Int) = (4 - size % 4) % 4

    companion object {
        const val SAMPLE_RATE = 16_000
        private const val URI_PREFIX = "data:audio/vnd.shazam.sig;base64,"

        private const val MAGIC_1 = 0xcafe2580.toInt()
        private const val MAGIC_2 = 0x94119c00.toInt()
        private const val BODY_MAGIC = 0x40000000
        private const val BAND_MAGIC = 0x60030040
        private const val FIXED_VALUE = (15 shl 19) + 0x40000
        private const val SAMPLE_RATE_ID_16_KHZ = 3

        private const val HEADER_SIZE = 48
        private const val BODY_HEADER_SIZE = 8
        private const val BAND_HEADER_SIZE = 8
        private const val CRC_OFFSET = 4
        private const val CRC_START = 8

        private const val PEAK_SIZE = 5
        private const val PASS_JUMP_SIZE = 5
        private const val MAX_PASS_STEP = 255
        private const val PASS_JUMP_MARKER = 0xff

        /**
         * Makes the signature of [samples], which must be 16 kHz mono audio. Shazam wants about
         * 12 seconds of it; picking those is up to the caller.
         */
        fun generate(samples: ShortArray): ShazamSignature = PeakFinder(samples).find()
    }
}

/** Finds the peaks of 16 kHz mono audio. A port of `SignatureGenerator` in SongRec. */
private class PeakFinder(private val samples: ShortArray) {

    private val ring = ShortArray(FFT_SIZE)
    private var ringIndex = 0

    private val windowed = DoubleArray(FFT_SIZE)
    private val imaginary = DoubleArray(FFT_SIZE)

    // Both are ring buffers of RING_COUNT spectra; the index wraps around with `and RING_MASK`.
    private val spectra = Array(RING_COUNT) { FloatArray(BIN_COUNT) }
    private var spectraIndex = 0
    private val spread = Array(RING_COUNT) { FloatArray(BIN_COUNT) }
    private var spreadIndex = 0

    private var spreadDone = 0

    private val bands = List(BAND_COUNT) { ArrayList<FrequencyPeak>() }

    fun find(): ShazamSignature {
        val chunkCount = samples.size / CHUNK_SIZE
        for (chunk in 0 until chunkCount) {
            addChunk(chunk * CHUNK_SIZE)
            spreadLatestSpectrum()
            spreadDone++
            if (spreadDone >= PEAK_DELAY) findPeaks()
        }
        return ShazamSignature(samples.size, bands)
    }

    /** Takes in the next 128 samples and stores the spectrum of the last 2048. */
    private fun addChunk(from: Int) {
        samples.copyInto(ring, ringIndex, from, from + CHUNK_SIZE)
        ringIndex = (ringIndex + CHUNK_SIZE) and (FFT_SIZE - 1)

        // Oldest sample first, newest last, shaped by the Hanning window.
        for (i in 0 until FFT_SIZE) {
            windowed[i] = (ring[(i + ringIndex) and (FFT_SIZE - 1)].toFloat() * HANNING[i]).toDouble()
        }
        imaginary.fill(0.0)
        Fft.forward(windowed, imaginary)

        val spectrum = spectra[spectraIndex]
        for (bin in 0 until BIN_COUNT) {
            val power = (windowed[bin] * windowed[bin] + imaginary[bin] * imaginary[bin]).toFloat()
            spectrum[bin] = (power / POWER_SCALE).coerceAtLeast(MIN_POWER)
        }
        spectraIndex = (spectraIndex + 1) and RING_MASK
    }

    /** Smears the peaks of the newest spectrum over their neighbours in frequency and in time. */
    private fun spreadLatestSpectrum() {
        val latest = spectra[(spectraIndex - 1) and RING_MASK]
        val current = spread[spreadIndex]
        latest.copyInto(current)

        for (bin in 0..FREQUENCY_SPREAD_LAST) {
            current[bin] = maxOf(current[bin], current[bin + 1], current[bin + 2])
        }

        for (back in TIME_SPREAD_BACK) {
            val earlier = spread[(spreadIndex - back) and RING_MASK]
            for (bin in 0 until BIN_COUNT) {
                earlier[bin] = maxOf(earlier[bin], current[bin])
            }
        }
        spreadIndex = (spreadIndex + 1) and RING_MASK
    }

    /** Finds the peaks of the spectrum from 46 steps ago, which now has enough around it to judge. */
    private fun findPeaks() {
        val spectrum = spectra[(spectraIndex - PEAK_DELAY) and RING_MASK]
        val spreadAround = spread[(spreadIndex - SPREAD_DELAY) and RING_MASK]

        for (bin in FIRST_PEAK_BIN..LAST_PEAK_BIN) {
            val power = spectrum[bin]
            if (power < MIN_PEAK_POWER || power < spreadAround[bin - 1]) continue

            // A peak must stand above its neighbours in frequency...
            var strongestNeighbour = 0f
            for (offset in FREQUENCY_NEIGHBOURS) {
                strongestNeighbour = maxOf(strongestNeighbour, spreadAround[bin + offset])
            }
            if (power <= strongestNeighbour) continue

            // ...and in time.
            for (offset in TIME_NEIGHBOURS) {
                val other = spread[(spreadIndex + offset) and RING_MASK]
                strongestNeighbour = maxOf(strongestNeighbour, other[bin - 1])
            }
            if (power <= strongestNeighbour) continue

            storePeak(spectrum, bin)
        }
    }

    private fun storePeak(spectrum: FloatArray, bin: Int) {
        val magnitude = magnitudeOf(spectrum[bin])
        val before = magnitudeOf(spectrum[bin - 1])
        val after = magnitudeOf(spectrum[bin + 1])

        // Fits a parabola through the three bins to place the peak between them.
        val curve = magnitude * 2f - before - after
        val shift = (after - before) * 32f / curve
        val frequencyBin = ((bin * 64) + shift.toInt()) and 0xFFFF

        val frequencyHz = (frequencyBin.toFloat() * HZ_PER_BIN).toInt()
        val band = when (frequencyHz) {
            in 250..519 -> 0
            in 520..1449 -> 1
            in 1450..3499 -> 2
            in 3500..5500 -> 3
            else -> return
        }
        bands[band].add(
            FrequencyPeak(
                fftPass = spreadDone - PEAK_DELAY,
                magnitude = magnitude.toInt().coerceIn(0, 0xFFFF),
                frequencyBin = frequencyBin,
            ),
        )
    }

    private fun magnitudeOf(power: Float) = ln(power).coerceAtLeast(MIN_PEAK_POWER) * 1477.3f + 6144f

    private companion object {
        const val FFT_SIZE = 2048
        const val BIN_COUNT = FFT_SIZE / 2 + 1
        const val CHUNK_SIZE = 128
        const val RING_COUNT = 256
        const val RING_MASK = RING_COUNT - 1
        const val BAND_COUNT = 4

        const val POWER_SCALE = (1 shl 17).toFloat()
        const val MIN_POWER = 0.0000000001f
        const val MIN_PEAK_POWER = 1f / 64f
        const val HZ_PER_BIN = 16000f / 2f / 1024f / 64f

        const val FREQUENCY_SPREAD_LAST = 1022
        val TIME_SPREAD_BACK = intArrayOf(1, 3, 6)

        const val PEAK_DELAY = 46
        const val SPREAD_DELAY = 49
        const val FIRST_PEAK_BIN = 10
        const val LAST_PEAK_BIN = 1014
        val FREQUENCY_NEIGHBOURS = intArrayOf(-10, -7, -4, -3, 1, 2, 5, 8)
        val TIME_NEIGHBOURS = intArrayOf(-53, -45, 165, 172, 179, 186, 193, 200, 214, 221, 228, 235, 242, 249)

        /**
         * SongRec's table is the Hanning window of 2050 points without its zero ends, rounded to five
         * significant digits. Rounding the same way gives its values back.
         */
        val HANNING = FloatArray(FFT_SIZE) { i ->
            val window = sin(PI * (i + 1) / (FFT_SIZE + 1)).let { it * it }
            String.format(Locale.ROOT, "%.4e", window).toFloat()
        }
    }
}

/**
 * A forward FFT of 2048 points, in place. Only the power of the result is used, so the sign doesn't matter.
 *
 * SongRec uses a single-precision real FFT; this one works in double precision, so a few weak peaks
 * near a threshold come out differently. Shazam matches on the rest all the same.
 */
private object Fft {
    private const val SIZE = 2048
    private const val LOG_SIZE = 11

    private val cosines = DoubleArray(SIZE / 2) { cos(2 * PI * it / SIZE) }
    private val sines = DoubleArray(SIZE / 2) { sin(2 * PI * it / SIZE) }
    private val reversed = IntArray(SIZE) { Integer.reverse(it) ushr (Int.SIZE_BITS - LOG_SIZE) }

    fun forward(real: DoubleArray, imaginary: DoubleArray) {
        for (i in 0 until SIZE) {
            val j = reversed[i]
            if (j > i) {
                real[i] = real[j].also { real[j] = real[i] }
                imaginary[i] = imaginary[j].also { imaginary[j] = imaginary[i] }
            }
        }
        var length = 2
        while (length <= SIZE) {
            val half = length / 2
            val step = SIZE / length
            for (start in 0 until SIZE step length) {
                for (k in 0 until half) {
                    val twiddleRe = cosines[k * step]
                    val twiddleIm = sines[k * step]
                    val a = start + k
                    val b = a + half
                    val re = real[b] * twiddleRe + imaginary[b] * twiddleIm
                    val im = imaginary[b] * twiddleRe - real[b] * twiddleIm
                    real[b] = real[a] - re
                    imaginary[b] = imaginary[a] - im
                    real[a] += re
                    imaginary[a] += im
                }
            }
            length *= 2
        }
    }
}
