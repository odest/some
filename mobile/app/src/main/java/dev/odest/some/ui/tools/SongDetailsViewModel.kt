package dev.odest.some.ui.tools

import android.app.Application
import android.content.IntentSender
import android.net.Uri
import android.util.Log
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.core.MediaException
import dev.odest.some.core.SongCover
import dev.odest.some.core.SongDetails
import dev.odest.some.library.CoverRevisions
import dev.odest.some.library.LocalSong
import dev.odest.some.library.MusicPlaylists
import dev.odest.some.media.Access
import dev.odest.some.media.MediaFailure
import dev.odest.some.media.MediaTrouble
import dev.odest.some.media.MediaTroubleException
import dev.odest.some.media.SongCorrections
import dev.odest.some.media.SongFile
import dev.odest.some.media.accessTo
import dev.odest.some.media.coverFrom
import dev.odest.some.media.isFull
import dev.odest.some.media.readSong
import dev.odest.some.music.LikedSongs
import dev.odest.some.music.toLikedSong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Runs what writes the file of the song with a media ID anew, so that whatever plays it copes with that. */
internal typealias SongRewrite = suspend (mediaId: String, rewrite: suspend () -> LocalSong?) -> Unit

/**
 * The song that is corrected.
 *
 * @property change What becomes of its cover once it is saved.
 */
internal data class SongSheet(
    val song: SongFile,
    val change: SongCover = SongCover.Keep,
    val saving: Boolean = false,
    val failure: MediaFailure? = null,
) {
    /** The cover it will have, or null for none. */
    val cover: ByteArray?
        get() = when (change) {
            is SongCover.Keep -> song.cover
            is SongCover.Remove -> null
            is SongCover.Replace -> change.picture
        }
}

/** Where a song is corrected: what it says about itself, as it is typed, and its cover. */
internal class SongDetailsViewModel(application: Application) : AndroidViewModel(application) {
    private val _sheet = MutableStateFlow<SongSheet?>(null)

    /** The open song, or null while none is. */
    val sheet: StateFlow<SongSheet?> = _sheet.asStateFlow()

    val title = TextFieldState()
    val artist = TextFieldState()
    val album = TextFieldState()
    val albumArtist = TextFieldState()
    val year = TextFieldState()
    val track = TextFieldState()

    private val _opening = MutableStateFlow(false)

    /** Whether a song is being read. */
    val opening: StateFlow<Boolean> = _opening.asStateFlow()

    private val _news = Channel<SongNews>(Channel.BUFFERED)

    /** What there is to tell or to ask the user. */
    val news: Flow<SongNews> = _news.receiveAsFlow()

    private var openJob: Job? = null
    private var coverJob: Job? = null
    private var answer: CompletableDeferred<Boolean>? = null

    /** Opens the song at [uri]. */
    fun open(uri: Uri) {
        openJob?.cancel()
        openJob = viewModelScope.launch {
            _opening.value = true
            try {
                val song = readSong(getApplication(), uri)
                val details = song.details
                title.setTextAndPlaceCursorAtEnd(details.title.orEmpty())
                artist.setTextAndPlaceCursorAtEnd(details.artist.orEmpty())
                album.setTextAndPlaceCursorAtEnd(details.album.orEmpty())
                albumArtist.setTextAndPlaceCursorAtEnd(details.albumArtist.orEmpty())
                year.setTextAndPlaceCursorAtEnd(details.year?.toString().orEmpty())
                track.setTextAndPlaceCursorAtEnd(details.track?.toString().orEmpty())
                _sheet.value = SongSheet(song)
            } catch (e: MediaTroubleException) {
                _news.trySend(SongNews.Trouble(e.trouble))
            } finally {
                _opening.value = false
            }
        }
    }

    /** Leaves the open song as it is, for another one to be chosen. */
    fun close() {
        coverJob?.cancel()
        _sheet.value = null
    }

    /** The page is gone. What isn't saved is still there when it comes back. */
    fun hide() {
        openJob?.cancel()
        if (!isChanged() && _sheet.value?.saving != true) close()
    }

    /** What is typed. */
    private fun typed(): SongDetails {
        fun TextFieldState.typed() = text.trim().toString().ifEmpty { null }
        fun TextFieldState.number() = typed()?.toIntOrNull()?.takeIf { it > 0 }
        return SongDetails(
            title = title.typed(),
            artist = artist.typed(),
            album = album.typed(),
            albumArtist = albumArtist.typed(),
            year = year.number(),
            track = track.number(),
        )
    }

    /** Whether there is something to save. */
    fun isChanged(): Boolean {
        val sheet = _sheet.value ?: return false
        return sheet.change !is SongCover.Keep || typed() != sheet.song.details
    }

    /** Makes the picture at [uri] the cover. */
    fun pickCover(uri: Uri) {
        val song = _sheet.value?.takeIf { !it.saving }?.song ?: return
        coverJob?.cancel()
        coverJob = viewModelScope.launch {
            val picture = coverFrom(getApplication(), uri)
            if (picture == null) _news.trySend(SongNews.NoCover)
            else _sheet.update { if (it?.song == song && !it.saving) it.copy(change = SongCover.Replace(picture), failure = null) else it }
        }
    }

    /** Saves the cover, as it will be, as a picture at [uri]. */
    fun saveCover(uri: Uri) {
        val cover = _sheet.value?.cover ?: return
        viewModelScope.launch {
            val news = try {
                withContext(Dispatchers.IO) {
                    val out = getApplication<Application>().contentResolver.openOutputStream(uri, "wt")
                    checkNotNull(out) { "$uri can't be opened" }.use { it.write(cover) }
                }
                SongNews.CoverSaved
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Whatever the app that has the folder threw
                Log.w(TAG, "A cover wasn't saved", e)
                SongNews.CoverNotSaved(if (e.isFull) MediaFailure.FULL else MediaFailure.OTHER)
            }
            _news.trySend(news)
        }
    }

    /** Takes the cover off. */
    fun removeCover() {
        coverJob?.cancel()
        _sheet.update {
            if (it == null || it.saving) return@update it
            it.copy(change = if (it.song.cover == null) SongCover.Keep else SongCover.Remove, failure = null)
        }
    }

    /** Writes what was corrected into the song. */
    fun save(rewrite: SongRewrite) {
        val sheet = _sheet.value?.takeIf { !it.saving && isChanged() } ?: return
        val song = sheet.song
        val details = typed()
        coverJob?.cancel()
        _sheet.value = sheet.copy(saving = true, failure = null)
        fun tell(change: SongSheet.() -> SongSheet) = _sheet.update { if (it?.song == song) it.change() else it }
        viewModelScope.launch {
            try {
                val uri = access(song)
                if (uri == null) {
                    tell { copy(saving = false) }
                    return@launch
                }
                // Whoever leaves the page now still finds it done.
                withContext(NonCancellable) { write(song, uri, details, sheet.change, rewrite) }
                _news.trySend(SongNews.Saved)
                if (_sheet.value?.song == song) close()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Whatever the core, the storage or another app made of it
                Log.w(TAG, "A song wasn't corrected", e)
                tell { copy(saving = false, failure = if (e is MediaException.Full || e.isFull) MediaFailure.FULL else MediaFailure.OTHER) }
            }
        }
    }

    /** Where [song] can be written, or null if the user doesn't want that. */
    private suspend fun access(song: SongFile): Uri? {
        repeat(2) {
            when (val access = accessTo(getApplication(), song)) {
                is Access.Allowed -> return access.uri
                is Access.Denied -> throw SecurityException("${song.uri} can't be written")
                is Access.Asks -> {
                    val answer = CompletableDeferred<Boolean>().also { answer = it }
                    _news.send(SongNews.Question(access.question))
                    if (!answer.await()) return null
                }
            }
        }
        throw SecurityException("${song.uri} still can't be written")
    }

    /** The user has answered the system's question whether the song may be changed. */
    fun answer(allowed: Boolean) {
        answer?.complete(allowed)
    }

    private suspend fun write(song: SongFile, uri: Uri, details: SongDetails, cover: SongCover, rewrite: SongRewrite) {
        val context = getApplication<Application>()
        val media = song.media
        if (media == null) {
            SongCorrections.correct(context, song, uri, details, cover)
            return
        }
        rewrite(media.toString()) {
            SongCorrections.correct(context, song, uri, details, cover)?.also { corrected ->
                if (cover !is SongCover.Keep) CoverRevisions.changed(corrected.id)
                corrected.toLikedSong()?.let {
                    LikedSongs(context).replace(it)
                    MusicPlaylists(context).replaceEverywhere(it)
                }
            }
        }
    }

    private companion object {
        const val TAG = "SongDetails"
    }
}

/** What the page has to tell or to ask the user. */
internal sealed interface SongNews {
    /** A song can't be opened. */
    class Trouble(val trouble: MediaTrouble) : SongNews

    /** A picture can't be read. */
    data object NoCover : SongNews

    data object CoverSaved : SongNews

    class CoverNotSaved(val failure: MediaFailure) : SongNews

    data object Saved : SongNews

    /** The system asks whether the app may change the song. The answer goes to [SongDetailsViewModel.answer]. */
    class Question(val question: IntentSender) : SongNews
}
