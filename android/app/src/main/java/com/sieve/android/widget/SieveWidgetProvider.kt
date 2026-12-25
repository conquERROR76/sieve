package com.sieve.android.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import com.sieve.android.MainActivity
import com.sieve.android.R
import com.sieve.android.core.CompactStatsModel
import com.sieve.android.core.SieveNative
import com.sieve.android.vpn.SieveVpnService

class SieveWidgetProvider : AppWidgetProvider() {

    companion object {
        const val ACTION_TOGGLE = "com.sieve.android.widget.INTERNAL_TOGGLE"

        fun updateAllWidgets(context: Context) {
            val mgr = AppWidgetManager.getInstance(context)
            val ids = mgr.getAppWidgetIds(ComponentName(context, SieveWidgetProvider::class.java))
            if (ids.isEmpty()) return

            val stats = if (SieveVpnService.isRunning && SieveNative.ensureLoaded()) {
                CompactStatsModel.fromJson(SieveNative.nativeGetCompactStatsJson())
            } else {
                CompactStatsModel(running = SieveVpnService.isRunning)
            }
            val active = stats.running || SieveVpnService.isRunning

            for (id in ids) {
                val views = RemoteViews(context.packageName, R.layout.sieve_widget)
                views.setTextViewText(
                    R.id.widget_status,
                    context.getString(if (active) R.string.widget_status_active else R.string.widget_status_idle)
                )
                views.setTextViewText(
                    R.id.widget_counters,
                    if (active) "${stats.bypassedCount} TLS • ${stats.adsBlocked} Ad"
                    else context.getString(R.string.widget_subtitle_idle)
                )
                views.setTextViewText(
                    R.id.widget_btn,
                    context.getString(if (active) R.string.widget_btn_stop else R.string.widget_btn_connect)
                )
                views.setInt(
                    R.id.widget_btn,
                    "setBackgroundResource",
                    if (active) R.drawable.widget_btn_active else R.drawable.widget_btn_idle
                )

                // Targets non-exported SieveWidgetToggleReceiver so external apps cannot toggle VPN
                val toggleIntent = Intent(context, SieveWidgetToggleReceiver::class.java).apply {
                    action = ACTION_TOGGLE
                }
                val togglePi = PendingIntent.getBroadcast(
                    context,
                    3001,
                    toggleIntent,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
                views.setOnClickPendingIntent(R.id.widget_btn, togglePi)

                val openIntent = Intent(context, MainActivity::class.java).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
                }
                val openPi = PendingIntent.getActivity(
                    context,
                    3002,
                    openIntent,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
                views.setOnClickPendingIntent(R.id.widget_root, openPi)

                mgr.updateAppWidget(id, views)
            }
        }
    }

    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        updateAllWidgets(context)
    }
}
