package com.sieve.android.vpn

import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import androidx.core.service.quicksettings.PendingIntentActivityWrapper
import androidx.core.service.quicksettings.TileServiceCompat
import com.sieve.android.MainActivity
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.SieveStrings

class SieveTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        refreshTile()
    }

    override fun onClick() {
        super.onClick()
        FieldTestLogger.logEvent("TILE", "onClick wasRunning=${SieveVpnService.isRunning}")
        if (SieveVpnService.isRunning) {
            SieveVpnService.stop(this)
            refreshTile(forceState = false)
            return
        }

        val prepareIntent = VpnService.prepare(this)
        if (prepareIntent == null) {
            SieveVpnService.start(this)
            refreshTile(forceState = true)
        } else {
            val launchIntent = Intent(this, MainActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                putExtra("auto_start_vpn", true)
            }
            val wrapper = PendingIntentActivityWrapper(
                this,
                2001,
                launchIntent,
                PendingIntent.FLAG_UPDATE_CURRENT,
                false
            )
            TileServiceCompat.startActivityAndCollapse(this, wrapper)
        }
    }

    private fun refreshTile(forceState: Boolean? = null) {
        val tile = qsTile ?: return
        val active = forceState ?: SieveVpnService.isRunning
        val lang = try {
            SieveStrings.resolveLang(SievePrefs.load(this).language)
        } catch (_: Throwable) {
            com.sieve.android.core.AppLang.TR
        }
        tile.state = if (active) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.label = "Sieve NetTools"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = if (active) {
                lang.pick("Koruma Açık", "Protection On", "الحماية مفعّلة", "Защита активна")
            } else {
                lang.pick("Kapalı", "Off", "متوقف", "Выкл")
            }
        }
        tile.updateTile()
    }
}
