package dev.odest.some.youtube

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.odest.some.core.Item
import dev.odest.some.core.Search
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Asks YouTube through the bridge, which the JVM's tests can't load. */
@RunWith(AndroidJUnit4::class)
class SharedCoreTest {

    @Test
    fun aSearchFindsVideosPageAfterPage() = runBlocking {
        val first = SharedCore.ask { search("nature documentary", Search.VIDEOS) }
        val videos = first.items.map { (it as Item.Video).video }
        assertTrue(videos.isNotEmpty() && videos.all { it.id.length == 11 && it.title.isNotBlank() })

        val second = SharedCore.ask { searchAfter(checkNotNull(first.next), Search.VIDEOS) }
        assertTrue(second.items.isNotEmpty() && second.items.first() != first.items.first())
    }

    @Test
    fun onlyAnOldVersionHasANewerOne() = runBlocking {
        val release = checkNotNull(SharedCore.ask { newer("0.1.0") })
        assertTrue(release.page.endsWith("/mobile-v${release.version}"))
        assertNull(SharedCore.ask { newer("999.0.0") })
    }
}
