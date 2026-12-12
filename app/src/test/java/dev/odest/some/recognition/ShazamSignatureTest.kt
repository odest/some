package dev.odest.some.recognition

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Base64
import java.util.zip.CRC32
import kotlin.math.abs

class ShazamSignatureTest {

    /**
     * Compares the signature of a synthetic tune with the one SongRec's own Rust code makes of it,
     * saved in `reference_signature.txt` by `make_reference_signature.py`. The FFTs differ in
     * precision, so a few weak peaks may differ; nearly all must be the same.
     */
    @Test
    fun matchesSongRec() {
        val reference = Decoded(readReference())
        val ours = Decoded(ShazamSignature.generate(SyntheticTune.samples()).toUri())

        assertEquals(reference.sampleCountField, ours.sampleCountField)
        for (band in 0 until BAND_COUNT) {
            val expected = reference.bands[band]
            val actual = ours.bands[band]
            val shared = expected.count { peak -> actual.any { it.isNear(peak) } }
            assertTrue("band $band: no peaks in the reference", expected.isNotEmpty())
            assertTrue(
                "band $band: only $shared of ${expected.size} reference peaks found, ${actual.size} in all",
                shared >= expected.size * MIN_SHARED_PEAKS && shared >= actual.size * MIN_SHARED_PEAKS,
            )
        }
    }

    @Test
    fun hasValidHeaderAndChecksum() {
        val samples = SyntheticTune.samples()
        val bytes = binaryOf(ShazamSignature.generate(samples).toUri())
        val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

        assertEquals(0xcafe2580.toInt(), buffer.getInt(0))
        assertEquals(bytes.size - 48, buffer.getInt(8))
        assertEquals(0x94119c00.toInt(), buffer.getInt(12))
        assertEquals(3 shl 27, buffer.getInt(28))
        assertEquals(bytes.size - 48, buffer.getInt(52))
        val crc = CRC32().apply { update(bytes, 8, bytes.size - 8) }
        assertEquals(crc.value.toInt(), buffer.getInt(4))
        assertEquals(0, bytes.size % 4)
    }

    @Test
    fun silenceHasNoPeaks() {
        val decoded = Decoded(ShazamSignature.generate(ShortArray(ShazamSignature.SAMPLE_RATE * 3)).toUri())
        assertTrue(decoded.bands.all { it.isEmpty() })
    }

    @Test
    fun longGapsBetweenPeaksSurviveEncoding() {
        val peaks = listOf(FrequencyPeak(2, 100, 2000), FrequencyPeak(300, 200, 2100), FrequencyPeak(1000, 300, 2200))
        val signature = ShazamSignature(SyntheticTune.SAMPLE_COUNT, listOf(peaks, emptyList(), emptyList(), emptyList()))
        val decoded = Decoded(signature.toUri())
        assertEquals(listOf(2, 300, 1000), decoded.bands[0].map { it.pass })
        assertEquals(listOf(2000, 2100, 2200), decoded.bands[0].map { it.bin })
        assertEquals(listOf(100, 200, 300), decoded.bands[0].map { it.magnitude })
    }

    private fun readReference(): String =
        checkNotNull(javaClass.getResource("/recognition/reference_signature.txt")) { "Reference signature missing" }
            .readText()
            .trim()

    private class Peak(val pass: Int, val magnitude: Int, val bin: Int) {
        /**
         * Whether it is [other] found again: at the same moment, and at nearly the same frequency
         * and loudness, which are interpolated from values the FFT's precision shifts a little.
         */
        fun isNear(other: Peak) = pass == other.pass &&
            abs(bin - other.bin) <= BIN_TOLERANCE &&
            abs(magnitude - other.magnitude) <= MAGNITUDE_TOLERANCE
    }

    /** A signature read back from its URI. */
    private class Decoded(uri: String) {
        val sampleCountField: Int
        val bands = List(BAND_COUNT) { ArrayList<Peak>() }

        init {
            val buffer = ByteBuffer.wrap(binaryOf(uri)).order(ByteOrder.LITTLE_ENDIAN)
            sampleCountField = buffer.getInt(40)
            buffer.position(56)
            while (buffer.remaining() > 0) {
                val band = buffer.getInt() - 0x60030040
                val length = buffer.getInt()
                val end = buffer.position() + length
                var pass = 0
                while (buffer.position() < end) {
                    val step = buffer.get().toInt() and 0xff
                    if (step == 0xff) {
                        pass = buffer.getInt()
                        continue
                    }
                    pass += step
                    val magnitude = buffer.getShort().toInt() and 0xffff
                    val bin = buffer.getShort().toInt() and 0xffff
                    bands[band] += Peak(pass, magnitude, bin)
                }
                buffer.position(end + (4 - length % 4) % 4)
            }
        }
    }

    private companion object {
        const val BAND_COUNT = 4

        /** The share of peaks both signatures must have in the same place. */
        const val MIN_SHARED_PEAKS = 0.9

        /** In 1/64ths of an FFT bin, so a sixteenth of a bin, about half a hertz. */
        const val BIN_TOLERANCE = 4
        const val MAGNITUDE_TOLERANCE = 16

        fun binaryOf(uri: String): ByteArray = Base64.getDecoder().decode(uri.substringAfter(','))
    }
}

/**
 * Ten seconds of three triangle-wave voices plucking new notes every quarter second, over a little
 * noise. Integer arithmetic only, so `make_reference_signature.py` makes exactly the same samples.
 */
private object SyntheticTune {
    const val SAMPLE_COUNT = ShazamSignature.SAMPLE_RATE * 10
    private const val NOTE_SAMPLES = 4_000
    private const val PHASE_STEP_PER_HZ = 268_435
    private val FREQUENCIES = intArrayOf(
        262, 294, 330, 349, 392, 440, 494, 523, 587, 659,
        698, 784, 880, 988, 1047, 1175, 1319, 1568, 1760, 2093,
    )

    fun samples(): ShortArray {
        var seed = 1L
        fun nextRandom(): Int {
            seed = (seed * 1_103_515_245L + 12_345L) and 0x7fff_ffffL
            return seed.toInt()
        }

        val phases = IntArray(3)
        val steps = IntArray(3)
        return ShortArray(SAMPLE_COUNT) { i ->
            if (i % NOTE_SAMPLES == 0) {
                for (voice in 0 until 3) steps[voice] = FREQUENCIES[nextRandom() % FREQUENCIES.size] * PHASE_STEP_PER_HZ
            }
            // Each note fades out, as a plucked string does, so no two moments sound the same.
            val fade = NOTE_SAMPLES - i % NOTE_SAMPLES
            var value = 0
            for (voice in 0 until 3) {
                phases[voice] += steps[voice]
                val position = phases[voice] ushr 16
                val triangle = (if (position < 32_768) position else 65_535 - position) - 16_384
                value += Math.floorDiv(triangle * fade, NOTE_SAMPLES * 8)
            }
            value += nextRandom() % 512 - 256
            value.coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt()).toShort()
        }
    }
}
