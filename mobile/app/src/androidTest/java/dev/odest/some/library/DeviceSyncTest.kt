package dev.odest.some.library

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.odest.some.core.DeviceLink
import dev.odest.some.core.DeviceSync
import dev.odest.some.core.KeptList
import dev.odest.some.core.Nearby
import dev.odest.some.core.PairingStep
import dev.odest.some.core.UserLibrary
import dev.odest.some.music.LikedSong
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.TimeUnit

/** Syncs through the bridge, which the JVM's tests can't load, between two devices that are both this one. */
@RunWith(AndroidJUnit4::class)
class DeviceSyncTest {

    private val folder = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "sync-test")
    private val one by lazy { Device("One") }
    private val other by lazy { Device("Other") }

    private inner class Device(val name: String) : AutoCloseable {
        val library = UserLibrary(File(folder, "$name/library.db").path)
        val nearby = Nearby(File(folder, "$name/nearby").path, name, "Test")
        val sync = DeviceSync(library, nearby)

        fun like(id: String) =
            library.keepSongs(KeptList.LikedSongs, listOf(LikedSong("ytmusic:$id", "Example", null).toKept()))

        fun liked(): Set<String> = library.songs(KeptList.LikedSongs).map { it.toLikedSong().id }.toSet()

        fun step(): PairingStep? = sync.state().pairing?.step

        override fun close() {
            nearby.hide()
            sync.close()
            nearby.finish()
            nearby.close()
            library.close()
        }
    }

    @Before
    fun show() {
        listOf("One", "Other").forEach { File(folder, it).mkdirs() }
        listOf(one, other).forEach { it.nearby.show() }
    }

    @After
    fun remove() {
        listOf(one, other).forEach { it.close() }
        folder.deleteRecursively()
    }

    @Test
    fun pairedDevicesKeepTheSame() {
        one.like("aaaaaaaaaaa")
        other.like("bbbbbbbbbbb")

        one.sync.add(true)
        until { one.sync.state().around.any { it.name == other.name } }
        one.sync.pair(one.sync.state().around.first { it.name == other.name }.id)
        until { one.step() is PairingStep.Compare && other.step() is PairingStep.Compare }
        assertEquals(one.step(), other.step())
        one.sync.agree()
        other.sync.agree()

        val both = setOf("ytmusic:aaaaaaaaaaa", "ytmusic:bbbbbbbbbbb")
        until { one.liked() == both && other.liked() == both }
        until { listOf(one, other).all { it.sync.state().devices.single().link == DeviceLink.HERE } }

        other.library.take(listOf(KeptList.LikedSongs), listOf("aaaaaaaaaaa"))
        until { one.liked() == setOf("ytmusic:bbbbbbbbbbb") }

        one.sync.unpair(one.sync.state().devices.single().id)
        until { listOf(one, other).all { it.sync.state().devices.isEmpty() } }
        assertTrue(listOf(one, other).none { it.liked().isEmpty() })
    }

    private fun until(wanted: () -> Boolean) {
        val end = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (!wanted()) {
            check(System.nanoTime() < end) { "It stays ${one.sync.state()} and ${other.sync.state()}" }
            Thread.sleep(50)
        }
    }
}
