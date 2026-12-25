package dev.odest.some.ui.tools

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.odest.some.core.NearbyDevice
import dev.odest.some.transfer.PickedFile
import dev.odest.some.transfer.Transfers
import dev.odest.some.transfer.pickedFile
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

/** The files picked to be sent, which stay while the app is open, for another device to get them too. */
internal class TransferViewModel(application: Application) : AndroidViewModel(application) {

    private val _files = MutableStateFlow<List<PickedFile>>(emptyList())
    val files: StateFlow<List<PickedFile>> = _files.asStateFlow()

    private val _reading = MutableStateFlow(false)

    /** Whether it is still being found out how large what was picked is. */
    val reading: StateFlow<Boolean> = _reading.asStateFlow()

    private val _unreadable = Channel<Unit>(Channel.CONFLATED)

    /** Tells that something that was picked can't be sent. */
    val unreadable: Flow<Unit> = _unreadable.receiveAsFlow()

    /** The device that the files being picked are for, if it was chosen before them. */
    var device: NearbyDevice? = null

    /** Adds the files at [uris], each once, and sends them all if a [device] waits for them. */
    fun add(uris: List<Uri>) {
        val waiting = device
        device = null
        if (uris.isEmpty()) return
        viewModelScope.launch {
            _reading.value = true
            val resolver = getApplication<Application>().contentResolver
            val known = files.value.mapTo(HashSet()) { it.uri }
            val new = uris.distinct().filterNot { it in known }
            val read = withContext(Dispatchers.IO) { new.mapNotNull(resolver::pickedFile) }
            if (read.size < new.size) _unreadable.trySend(Unit)
            _files.update { it + read }
            _reading.value = false
            waiting?.let(::send)
        }
    }

    fun remove(file: PickedFile) = _files.update { it - file }

    fun clear() = _files.update { emptyList() }

    fun send(device: NearbyDevice) {
        if (files.value.isNotEmpty()) Transfers.send(getApplication(), device, files.value)
    }
}
