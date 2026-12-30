package com.sieve.android.widget

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import com.sieve.android.MainActivity
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.vpn.SieveVpnService

class SieveWidgetToggleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != SieveWidgetProvider.ACTION_TOGGLE) return
        FieldTestLogger.logEvent("WIDGET", "toggle wasRunning=${SieveVpnService.isRunning}")
        if (SieveVpnService.isRunning) {
            SieveVpnService.stop(context)
        } else if (VpnService.prepare(context) == null) {
            SieveVpnService.start(context)
        } else {
            val launch = Intent(context, MainActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                putExtra("auto_start_vpn", true)
            }
            runCatching { context.startActivity(launch) }
        }
        SieveWidgetProvider.updateAllWidgets(context)
    }
}
