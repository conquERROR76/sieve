package com.sieve.android.core

import android.content.Context
import com.sieve.android.vpn.SieveVpnService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Saves settings and hands them to the VPN. Process-wide, because a change must survive rotation
 * and closing the screen. Each save writes the newest config, so saves cannot land out of order.
 */
object ConfigWriter {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Mutex()
    private var push: Job? = null

    /** Newest config, saved or not. The engine always gets this one. */
    @Volatile
    private var latest: AndroidConfigModel? = null

    /** Newest config that is not on disk yet. */
    @Volatile
    var pending: AndroidConfigModel? = null
        private set

    /** Main thread only. */
    fun submit(context: Context, config: AndroidConfigModel, rebuildTunnel: Boolean) {
        val app = context.applicationContext
        latest = config
        pending = config
        push?.cancel()
        scope.launch { save(app) }
        val job = scope.launch {
            // Debounced, so quick toggles reach the VPN once.
            if (!rebuildTunnel) delay(250L)
            save(app)
            if (SieveVpnService.isRunning) {
                if (rebuildTunnel) SieveVpnService.rebuildTunnel(app) else SieveVpnService.notifyConfigUpdated(app)
            } else if (SieveNative.ensureLoaded()) {
                lock.withLock { latest?.let { SieveNative.nativeUpdateConfig(it.toRustJson()) } }
            }
        }
        // A rebuild must not be dropped by the next small change.
        push = if (rebuildTunnel) null else job
    }

    private suspend fun save(app: Context) = lock.withLock {
        val newest = pending ?: return@withLock
        SievePrefs.save(app, newest)
        if (pending === newest) pending = null
    }
}
