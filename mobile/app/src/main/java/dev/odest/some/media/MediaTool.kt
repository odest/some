package dev.odest.some.media

import dev.odest.some.core.MediaAbout

/** What can be made of a song or a video of the user. */
internal enum class MediaTool(val takesSongs: Boolean, val takesVideos: Boolean) {
    /** A part of it. */
    CUT(takesSongs = true, takesVideos = true),

    /** The sound of a video. */
    SOUND(takesSongs = false, takesVideos = true),

    /** A video without its sound. */
    SILENT(takesSongs = false, takesVideos = true),

    /** No new file, but what a song says about itself. */
    DETAILS(takesSongs = true, takesVideos = false),
    ;

    /** Whether a file named [name] looks as if it could be opened. What is in it decides in the end. */
    fun takes(name: String): Boolean {
        val ending = name.substringAfterLast('.', "").lowercase()
        return when (this) {
            DETAILS -> ending in SONGS || ending in CORRECTED
            CUT -> ending in SONGS || ending in MADE || ending in VIDEOS
            SOUND, SILENT -> ending in VIDEOS
        }
    }

    /** Why nothing can be made of a file with this in it, or null if something can. */
    fun refuses(about: MediaAbout): MediaTrouble? = when {
        takesSongs -> null
        !about.pictures -> MediaTrouble.SONG
        about.sounds.isEmpty() -> MediaTrouble.SILENT
        else -> null
    }

    private companion object {
        val VIDEOS = setOf("mp4", "m4v", "mov", "3gp", "mkv", "webm")
        val SONGS = setOf("mp3", "m4a", "m4b", "opus", "flac", "wav")

        // Of these a new file can't be made, or they can't be corrected.
        val CORRECTED = setOf("ogg", "oga", "aac", "aif", "aiff")
        val MADE = setOf("mka")
    }
}
