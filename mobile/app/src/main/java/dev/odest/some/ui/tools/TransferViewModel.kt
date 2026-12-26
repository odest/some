package dev.odest.some.ui.tools

import android.app.Application
import android.content.ClipData
import android.content.ContentResolver
import android.net.Uri
import androidx.annotation.StringRes
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.R
import dev.odest.some.core.NearbyDevice
import dev.odest.some.core.Transfer
import dev.odest.some.core.TransferStage
import dev.odest.some.transfer.Found
import dev.odest.some.transfer.Picked
import dev.odest.some.transfer.PickedFile
import dev.odest.some.transfer.PickedText
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.filesIn
import dev.odest.some.transfer.pasted
import dev.odest.some.transfer.pickedFiles
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What is picked to be sent, which stays while the app is open, for another device to get it too. */
internal class TransferViewModel(application: Application) : AndroidViewModel(application) {

    private val _picked = MutableStateFlow<List<Picked>>(emptyList())
    val picked: StateFlow<List<Picked>> = _picked.asStateFlow()

    private val _reading = MutableStateFlow(0)

    /** How often it is still being found out what is in what was picked. */
    val reading: StateFlow<Int> = _reading.asStateFlow()

    private val _troubles = Channel<Int>(Channel.CONFLATED)

    /** Why something isn't picked, as texts. */
    val troubles: Flow<Int> = _troubles.receiveAsFlow()

    /** The device that was tapped without anything picked. What is picked next goes there right away. */
    var waiting: NearbyDevice? = null

    fun addFiles(uris: List<Uri>) = add(uris.isNotEmpty(), R.string.transfer_no_files) { pickedFiles(uris) }

    /** Adds all that is in the folder [tree]. */
    fun addFolder(tree: Uri?) = add(tree != null, R.string.transfer_no_files) { filesIn(checkNotNull(tree)) }

    /** Adds what was copied last. */
    fun paste(clip: ClipData?) = add(isPicked = true, R.string.transfer_nothing_copied) {
        clip?.let { getApplication<Application>().pasted(it) } ?: Found(emptyList())
    }

    /**
     * Adds what [find] gives, each file once, or says that there is [nothing].
     *
     * @param isPicked False if the user went back without picking anything.
     */
    private fun add(isPicked: Boolean, @StringRes nothing: Int, find: ContentResolver.() -> Found) {
        val device = waiting
        waiting = null
        if (!isPicked) return
        viewModelScope.launch {
            _reading.update { it + 1 }
            val found = withContext(Dispatchers.IO) { getApplication<Application>().contentResolver.find() }
            _reading.update { it - 1 }
            when {
                found.misses -> _troubles.trySend(R.string.transfer_unreadable)
                found.picked.isEmpty() -> _troubles.trySend(nothing)
            }
            if (found.picked.isEmpty()) return@launch
            _picked.update { picked ->
                val known = picked.mapNotNullTo(HashSet()) { (it as? PickedFile)?.uri }
                picked + found.picked.filter { it !is PickedFile || known.add(it.uri) }
            }
            device?.let(::send)
        }
    }

    /** Adds [text], or puts it in the place of [before]. */
    fun write(text: String, before: PickedText?) {
        val written = PickedText(text)
        _picked.update { picked ->
            if (picked.any { it == before }) picked.map { if (it == before) written else it } else picked + written
        }
        waiting?.let(::send)
        waiting = null
    }

    fun remove(picked: Picked) = _picked.update { it - picked }

    fun clear() = _picked.update { emptyList() }

    fun send(device: NearbyDevice) {
        if (picked.value.isNotEmpty()) Transfers.send(getApplication(), device, picked.value)
    }

    /** Leaves [transfer], and stops it if it goes on. What it has sent as a whole isn't picked anymore. */
    fun finish(transfer: Transfer) {
        if (transfer.stage == TransferStage.DONE && transfer.failed == 0) {
            val sent = Transfers.sentWith(transfer.id).orEmpty().toSet()
            _picked.update { it - sent }
        }
        Transfers.close(transfer.id)
    }
}
