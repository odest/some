package dev.odest.some.transfer

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.util.Log
import androidx.core.content.ContextCompat
import dev.odest.some.core.Arriving
import dev.odest.some.core.CoreException
import dev.odest.some.core.Nearby
import dev.odest.some.core.NearbyDevice
import dev.odest.some.core.NearbyOffer
import dev.odest.some.core.NearbyState
import dev.odest.some.core.OutgoingFile
import dev.odest.some.core.Sending
import dev.odest.some.core.Transfer
import dev.odest.some.core.TransferStage
import dev.odest.some.download.SharedFolder
import dev.odest.some.download.saveFile
import dev.odest.some.library.Syncing
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Whether this is over, however it ended. */
internal val Transfer.hasEnded: Boolean
    get() = stage != TransferStage.ASKING && stage != TransferStage.MOVING

/**
 * Files that go to the devices on the same network, and those that come from them.
 *
 * Others see the phone while the app is on screen, from the first time the tool is opened or [Syncing]
 * is turned on. What has begun goes on while the app is away, in [TransferService].
 */
internal object Transfers {

    /** The permission reaching other devices takes, or null before Android 17, which asks for none. */
    @SuppressLint("InlinedApi")
    val networkPermission: String? = if (Build.VERSION.SDK_INT >= 37) Manifest.permission.ACCESS_LOCAL_NETWORK else null

    /** How long the phone stays visible while files are picked in the system's screen for that. */
    private val PickingTime = 3.minutes

    /** The calls of the core wait, some of them for as long as a transfer takes. */
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** Files are saved apart from the other calls, so those don't wait for them. */
    private val saving = Dispatchers.IO.limitedParallelism(8)

    private val _state = MutableStateFlow(NearbyState(0, false, false, emptyList(), 0, emptyList(), false, null, emptyList(), emptyList()))
    val state: StateFlow<NearbyState> = _state.asStateFlow()

    private val _failed = MutableStateFlow(false)

    /** Whether the phone couldn't be put on the network. */
    val failed: StateFlow<Boolean> = _failed.asStateFlow()

    private val _saved = MutableStateFlow<Map<Long, Map<Int, SavedFile>>>(emptyMap())

    /** The files that came, by the ids of their transfers, and their places in these. */
    val saved: StateFlow<Map<Long, Map<Int, SavedFile>>> = _saved.asStateFlow()

    private val _news = MutableSharedFlow<Transfer>(extraBufferCapacity = 16)

    /** The transfers that were accepted, and those that have ended, while the app is on screen. */
    val news: SharedFlow<Transfer> = _news.asSharedFlow()

    private val _takenBack = MutableStateFlow<NearbyOffer?>(null)

    /** What was offered last, if that was taken back before the user answered. */
    val takenBack: StateFlow<NearbyOffer?> = _takenBack.asStateFlow()

    /** The id of the offer the user answered last, which goes away with that. */
    @Volatile
    private var answered: String? = null

    private val _missed = MutableSharedFlow<NearbyDevice>(extraBufferCapacity = 16)

    /** The devices that were gone when something was to be sent to them. */
    val missed: SharedFlow<NearbyDevice> = _missed.asSharedFlow()

    /** The id of the transfer whose page is open, or opens with the tool. */
    val opened = MutableStateFlow<Long?>(null)

    @Volatile
    private var nearby: Nearby? = null

    /** The ids of the devices that something is just being offered to. */
    private val beginning = ConcurrentHashMap.newKeySet<String>()

    /** What was sent from here, for what didn't arrive to be sent again. Each is freed once nobody has it anymore. */
    private class Sent(val files: List<Picked>, val sending: Sending)

    private val sent = ConcurrentHashMap<Long, Sent>()

    /** The ids of the transfers the user is done with, which the core can still tell of for a moment. */
    private val closed = ConcurrentHashMap.newKeySet<Long>()

    /** Whether somebody looks at the devices, also from before there is a [nearby]. */
    @Volatile
    private var looking = false

    /** Whether the app is on screen. */
    @Volatile
    private var onScreen = false
    private var picking = false
    private var leaving: Job? = null

    /** Whether others should see the phone, and how many times that was tried anew. */
    private data class Wanted(val visible: Boolean, val attempt: Int)

    private val wanted = MutableStateFlow(Wanted(visible = false, attempt = 0))
    private var following: Job? = null

    /** There once the phone was on the network. Not backed up, as two phones mustn't be the same device. */
    private fun folder(context: Context) = File(context.noBackupFilesDir, "nearby")

    fun mayUseNetwork(context: Context): Boolean =
        networkPermission.let { it == null || ContextCompat.checkSelfPermission(context, it) == PackageManager.PERMISSION_GRANTED }

    /** The app is on screen: others see the phone, if they have before. */
    fun appShown(context: Context) {
        onScreen = true
        leaving?.cancel()
        if (folder(context).isDirectory) join(context)
    }

    /** The app has left the screen, and the phone the network once nothing moves anymore. */
    fun appHidden() {
        onScreen = false
        val picks = picking
        leaving = scope.launch {
            if (picks) delay(PickingTime)
            wanted.update { it.copy(visible = false) }
        }
    }

    /** The system's screen for picking files opens or has closed, which isn't leaving the app. */
    fun picking(now: Boolean) {
        picking = now
    }

    /** Puts the phone on the network, for as long as the app is on screen, unless it isn't allowed to. */
    fun join(context: Context) {
        if (!mayUseNetwork(context)) return
        val app = context.applicationContext
        synchronized(this) {
            if (following == null) following = scope.launch { follow(app) }
        }
        wanted.update { Wanted(visible = true, attempt = if (_failed.value) it.attempt + 1 else it.attempt) }
    }

    /** Shows and hides the phone as [wanted] says, one after the other. */
    private suspend fun follow(context: Context) {
        val nearby = try {
            Nearby(folder(context).path, deviceName(context), maker)
        } catch (e: CoreException) {
            Log.e("Some", "No devices nearby", e)
            _failed.value = true
            synchronized(this) { following = null }
            return
        }
        this.nearby = nearby
        nearby.look(looking)
        Syncing.begin(context, nearby)
        scope.launch { watch(context, nearby) }
        // Without it, many phones don't hear what is said to every device.
        val multicast = context.getSystemService(WifiManager::class.java)?.createMulticastLock("some:nearby")
            ?.apply { setReferenceCounted(false) }
        wanted.collect { wanted ->
            if (wanted.visible) {
                multicast?.acquire()
                _failed.value = try {
                    nearby.show()
                    false
                } catch (e: CoreException) {
                    Log.e("Some", "Others can't see this phone", e)
                    true
                }
            } else {
                nearby.hide()
                multicast?.release()
            }
        }
    }

    /** Keeps [state] as the core has it. */
    private fun watch(context: Context, nearby: Nearby) {
        var next: NearbyState? = nearby.state()
        while (next != null) {
            publish(context, next)
            next = nearby.stateAfter(next.count)
        }
    }

    private fun publish(context: Context, state: NearbyState) {
        val next = state.copy(transfers = state.transfers.filter { it.id !in closed })
        val before = synchronized(this) {
            // Two threads can come with one at the same time.
            _state.value.also { if (next.count < it.count) return }.also { _state.value = next }
        }
        val offered = before.offer
        if (next.offer != null) {
            _takenBack.value = null
        } else if (offered != null && offered.id != answered && wanted.value.visible) {
            _takenBack.value = offered
        }
        next.transfers.filter { it.hasEnded }.forEach { transfer ->
            val was = before.transfers.firstOrNull { it.id == transfer.id }
            if (was?.hasEnded == true || transfer.stage == TransferStage.STOPPED_HERE) return@forEach
            if (onScreen) _news.tryEmit(transfer) else TransferNotifications(context).showEnded(transfer)
        }
    }

    /** Whether somebody looks at the devices, which are only searched for then. */
    fun look(looking: Boolean) {
        this.looking = looking
        scope.launch { nearby?.look(Transfers.looking) }
    }

    /** Looks for devices at every address of the network, also if some are there already. */
    fun refresh() {
        scope.launch { nearby?.refresh() }
    }

    /** Offers [files] to [device] and sends what it wants of them. That opens a page of its own. */
    fun send(context: Context, device: NearbyDevice, files: List<Picked>) {
        val app = context.applicationContext
        val nearby = nearby ?: return
        // A second tap can come before the first one's page is there.
        if (!beginning.add(device.id)) return
        scope.launch {
            val sending = nearby.send(device.id, files.map(::outgoing))
            if (sending == null) {
                beginning.remove(device.id)
                _missed.emit(device)
                return@launch
            }
            val id = sending.id()
            sent[id] = Sent(files, sending)
            publish(app, nearby.state())
            opened.value = id
            beginning.remove(device.id)
            send(app, files, sending)
        }
    }

    /** Waits for what the other side wants, and sends that, one file after the other. */
    private fun send(app: Context, files: List<Picked>, sending: Sending) {
        TransferService.start(app)
        for (index in sending.answer()) {
            if (!sending.send(index, app.descriptor(files[index]))) break
        }
    }

    /** Offers the file at [index] of the transfer [id] once more, which didn't arrive. */
    fun sendAgain(context: Context, id: Long, index: Int) {
        val app = context.applicationContext
        val before = sent[id] ?: return
        scope.launch {
            val sending = before.sending.again(index) ?: return@launch
            // It can have been closed meanwhile.
            if (sent.replace(id, Sent(before.files, sending)) != null) send(app, before.files, sending)
        }
    }

    /** What the transfer [id] sends, by its places in there, or null for one that receives. */
    fun sentWith(id: Long): List<Picked>? = sent[id]?.files

    private fun outgoing(picked: Picked) = when (picked) {
        is PickedFile -> OutgoingFile(picked.name, picked.size, picked.modified, null)
        is PickedText -> OutgoingFile("", 0, null, picked.text)
    }

    /** What [file] is read from, or null if it is gone, or a text, which nobody asks for by itself. */
    private fun Context.descriptor(file: Picked): Int? = try {
        (file as? PickedFile)?.let { contentResolver.openFileDescriptor(it.uri, "r")?.detachFd() }
    } catch (e: Exception) {
        // Whatever the app that has it threw
        Log.w("Some", "A file can't be sent", e)
        null
    }

    /** Takes the files of [offer] and saves them, several at a time. */
    fun accept(context: Context, offer: NearbyOffer) {
        val app = context.applicationContext
        val nearby = nearby ?: return
        answered = offer.id
        scope.launch {
            // Taken back meanwhile, if there is none.
            val receiving = nearby.accept(offer.id) ?: return@launch
            receiving.use {
                publish(app, nearby.state())
                TransferService.start(app)
                val id = receiving.id()
                state.value.transfers.firstOrNull { it.id == id && !it.hasEnded }?.let(_news::tryEmit)
                val folders = ReceivedFolders(Environment.getExternalStoragePublicDirectory(SharedFolder.DOWNLOADS.path))
                coroutineScope {
                    while (true) {
                        val arriving = receiving.next() ?: break
                        launch(saving) { arriving.use { save(app, id, it, folders) } }
                    }
                }
            }
        }
    }

    private suspend fun save(context: Context, id: Long, file: Arriving, folders: ReceivedFolders) {
        val path = file.name().split('/')
        val name = path.last()
        val type = mimeType(name)
        // A folder stays together among the downloads, whatever is in it.
        val isInFolder = path.size > 1
        val folder = if (isInFolder) SharedFolder.DOWNLOADS else sharedFolder(type)
        val saved = try {
            val within = if (isInFolder) (listOf(folders.nameOf(path.first())) + path.subList(1, path.size - 1)).joinToString("/") else null
            val uri = saveFile(context, folder, name, type, within) { file.write(it.detachFd()) }
            val index = file.index()
            val saved = uri?.let { SavedFile(it, name, listOfNotNull(folder.path, within).joinToString("/")) }
            if (saved != null) _saved.update { it + (id to it[id].orEmpty() + (index to saved)) }
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // Including what MediaStore throws for a name or a kind it doesn't want
            Log.w("Some", "A file wasn't saved", e)
            false
        }
        file.end(saved)
    }

    fun refuse(offer: NearbyOffer) {
        answered = offer.id
        scope.launch { nearby?.refuse(offer.id) }
    }

    /** Closes the offer that was [takenBack], which was read. */
    fun closeOffer() {
        _takenBack.value = null
    }

    /** Closes the text [id], which was read. */
    fun closeText(id: String) {
        scope.launch { nearby?.closeText(id) }
    }

    fun stop(id: Long) {
        scope.launch { nearby?.stop(id) }
    }

    /** Leaves the transfer [id] out for good, and stops it if it still goes on. */
    fun close(id: Long) {
        closed += id
        opened.compareAndSet(id, null)
        _state.update { state -> state.copy(transfers = state.transfers.filterNot { it.id == id }) }
        sent -= id
        _saved.update { it - id }
        scope.launch {
            nearby?.stop(id)
            nearby?.forget(id)
        }
    }
}
