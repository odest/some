package dev.odest.some.transfer

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class ReceivedFoldersTest {

    @get:Rule
    val downloads = TemporaryFolder()

    @Test
    fun aFolderThatCameIsANewOne() {
        downloads.newFolder("Example")
        val folders = ReceivedFolders(downloads.root)
        assertEquals("Example (2)", folders.nameOf("Example"))
        downloads.newFolder("Example (2)")
        assertEquals("Example (2)", folders.nameOf("Example"))
        assertEquals("Other", folders.nameOf("Other"))
        assertEquals("Example (3)", ReceivedFolders(downloads.root).nameOf("Example"))
    }
}
