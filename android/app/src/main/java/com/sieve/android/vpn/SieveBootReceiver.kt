package com.sieve.android.vpn

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.util.Log
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.SievePrefs

class SieveBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val action = intent.action ?: return
        if (action != Intent.ACTION_BOOT_COMPLETED) {
            return
        }
        val cfg = SievePrefs.load(context)
        val prepared = VpnService.prepare(context) == null
        FieldTestLogger.logEvent("BOOT", "BOOT_COMPLETED autoStart=${cfg.bootAutoStart} vpnPrepared=$prepared")
        if (!cfg.bootAutoStart) return

        // Start VPN automatically if user previously granted VPN permission
        if (prepared) {
            Log.i("SieveBootReceiver", "Boot completed -> auto-starting Sieve VPN")
            SieveVpnService.start(context)
        }
    }
}
