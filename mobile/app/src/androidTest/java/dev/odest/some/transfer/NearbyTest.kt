package dev.odest.some.transfer

import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.Nearby
import dev.odest.some.core.NearbyState
import dev.odest.some.core.OutgoingFile
import dev.odest.some.core.TransferStage
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.random.Random

/** Exchanges files through the bridge, which the JVM's tests can't load, between two devices that are both this one. */
@RunWith(AndroidJUnit4::class)
class NearbyTest {

    private val folder = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "nearby-test")
    private val one by lazy { Nearby(File(folder, "one").path, "One", "Test") }
    private val other by lazy { Nearby(File(folder, "other").path, "Other", "Test") }

    @Before
    fun show() {
        folder.mkdirs()
        listOf(one, other).forEach { it.show(); it.look(true) }
    }

    @After
    fun remove() {
        listOf(one, other).forEach { it.hide(); it.finish(); it.close() }
        folder.deleteRecursively()
    }

    @Test
    fun filesArriveAsTheyWere() {
        val sent = mapOf("a large one.bin" to Random.nextBytes(5_000_000), "empty" to ByteArray(0))
        val files = sent.map { (name, bytes) -> File(folder, name).apply { writeBytes(bytes) } }
        val received = File(folder, "received").apply { mkdirs() }

        val device = one.until { state -> state.devices.any { it.name == "Other" } }.devices.first { it.name == "Other" }
        val sending = checkNotNull(one.send(device.id, files.map { OutgoingFile(it.name, it.length(), it.lastModified(), null) }))
        val answering = thread {
            sending.answer().forEach { index ->
                val file = ParcelFileDescriptor.open(files[index], ParcelFileDescriptor.MODE_READ_ONLY)
                sending.send(index, file.detachFd())
            }
        }

        val offer = checkNotNull(other.until { it.offer != null }.offer)
        assertEquals("One", offer.from.name)
        assertEquals(5_000_000L, offer.size)
        val receiving = checkNotNull(other.accept(offer.id))
        while (true) {
            val arriving = receiving.next() ?: break
            val mode = ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_READ_WRITE
            arriving.write(ParcelFileDescriptor.open(File(received, arriving.name()), mode).detachFd())
            arriving.end(true)
        }
        answering.join()

        sent.forEach { (name, bytes) -> assertArrayEquals(bytes, File(received, name).readBytes()) }
        listOf(one, other).forEach { nearby ->
            val transfer = nearby.state().transfers.single()
            assertEquals(TransferStage.DONE, transfer.stage)
            assertEquals(2, transfer.arrived)
        }
    }

    @Test
    fun aTextIsShownUntilItIsClosed() {
        val device = one.until { state -> state.devices.any { it.name == "Other" } }.devices.first { it.name == "Other" }
        val sending = checkNotNull(one.send(device.id, listOf(OutgoingFile("", 0, null, "Hello"))))
        assertEquals(emptyList<Int>(), sending.answer())
        assertEquals(TransferStage.DONE, one.state().transfers.single().stage)
        val text = other.state().texts.single()
        assertEquals("Hello", text.text)
        assertEquals("One", text.from.name)
        other.closeText(text.id)
        assertTrue(other.state().texts.isEmpty())
    }

    @Test
    fun waitingForTheStateEnds() {
        val waiting = thread {
            var state: NearbyState? = one.state()
            while (state != null) state = one.stateAfter(state.count)
        }
        one.finish()
        waiting.join(TimeUnit.SECONDS.toMillis(10))
        assertTrue(!waiting.isAlive)
        assertNull(one.stateAfter(one.state().count))
    }

    private fun Nearby.until(wanted: (NearbyState) -> Boolean): NearbyState {
        val end = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (System.nanoTime() < end) {
            state().takeIf(wanted)?.let { return it }
            Thread.sleep(50)
        }
        error("It stays ${state()}")
    }
}
