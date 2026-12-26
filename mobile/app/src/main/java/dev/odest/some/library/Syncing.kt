package dev.odest.some.library

import android.content.Context
import dev.odest.some.core.DeviceSync
import dev.odest.some.core.Nearby
import dev.odest.some.core.SyncState
import dev.odest.some.transfer.Transfers
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** Whether a device is being added, or wants to be. */
internal val SyncState.isPairing: Boolean
    get() = adding || pairing != null

/**
 * Having the same library on the user's devices. They sync while Some is on screen on both, on the
 * network that [Transfers] puts the phone on.
 */
internal object Syncing {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** What the user does goes to the core one after the other. */
    private val asked = Dispatchers.IO.limitedParallelism(1)

    private val _state = MutableStateFlow(SyncState(0, false, emptyList(), false, emptyList(), null))

    /** Nothing is synced before the phone was ever on the network. */
    val state: StateFlow<SyncState> = _state.asStateFlow()

    private val sync = MutableStateFlow<DeviceSync?>(null)

    /** Begins to sync over [nearby], once the phone is among the devices there. */
    fun begin(context: Context, nearby: Nearby) {
        val sync = SharedLibrary.syncOver(context, nearby)
        this.sync.value = sync
        scope.launch {
            var next: SyncState? = sync.state()
            while (next != null) {
                _state.value = next
                next = sync.stateAfter(next.count)
            }
        }
    }

    private fun ask(what: DeviceSync.() -> Unit) {
        scope.launch(asked) { sync.filterNotNull().first().what() }
    }

    /** Whether the paired devices get the same. If there are none, one is to be added first. */
    fun turn(context: Context, on: Boolean) {
        if (on) Transfers.join(context)
        ask { turn(on) }
    }

    /** Begins to look for a device to add. */
    fun add(context: Context) {
        Transfers.join(context)
        ask { add(true) }
    }

    /** Ends adding a device along with the pairing, whoever has asked. */
    fun leave() = ask { add(false) }

    fun pair(id: String) = ask { pair(id) }

    /** Says that both devices show the same code. */
    fun agree() = ask { agree() }

    fun unpair(id: String) = ask { unpair(id) }

    /** Has the device [id] synced without waiting for a change. */
    fun now(id: String) = ask { sync(id) }

    /** Whether somebody looks at the paired devices. */
    fun look(looking: Boolean) {
        scope.launch(asked) { sync.value?.look(looking) }
    }
}
