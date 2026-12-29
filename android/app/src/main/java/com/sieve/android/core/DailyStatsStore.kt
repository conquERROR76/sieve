package com.sieve.android.core

import android.content.Context
import androidx.core.content.edit
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

data class DailyStatPoint(
    val dateKey: String,
    val dayLabel: String,
    val tlsBypassed: Long,
    val adsBlocked: Long,
)

object DailyStatsStore {
    private const val PREF = "sieve_daily_stats_v1"
    private const val KEY_MAP = "days_json"
    private var lastSessionTls = 0L
    private var lastSessionAds = 0L

    @Synchronized
    fun recordTotals(context: Context, sessionTls: Long, sessionAds: Long) {
        val deltaTls = if (sessionTls >= lastSessionTls) sessionTls - lastSessionTls else sessionTls
        val deltaAds = if (sessionAds >= lastSessionAds) sessionAds - lastSessionAds else sessionAds
        lastSessionTls = sessionTls
        lastSessionAds = sessionAds
        if (deltaTls <= 0L && deltaAds <= 0L) return

        val prefs = context.getSharedPreferences(PREF, Context.MODE_PRIVATE)
        val root = try {
            JSONObject(prefs.getString(KEY_MAP, "{}") ?: "{}")
        } catch (_: Throwable) {
            JSONObject()
        }

        val today = todayKey()
        val entry = root.optJSONObject(today) ?: JSONObject()
        entry.put("tls", entry.optLong("tls", 0L) + deltaTls)
        entry.put("ads", entry.optLong("ads", 0L) + deltaAds)
        root.put(today, entry)

        val keys = root.keys().asSequence().toList().sorted()
        if (keys.size > 14) {
            keys.take(keys.size - 14).forEach { root.remove(it) }
        }
        prefs.edit { putString(KEY_MAP, root.toString()) }
    }

    fun loadLast7Days(context: Context, lang: AppLang): List<DailyStatPoint> {
        val prefs = context.getSharedPreferences(PREF, Context.MODE_PRIVATE)
        val root = try {
            JSONObject(prefs.getString(KEY_MAP, "{}") ?: "{}")
        } catch (_: Throwable) {
            JSONObject()
        }
        val keyFmt = SimpleDateFormat("yyyy-MM-dd", Locale.US)
        val locale = when (lang) {
            AppLang.EN -> Locale.US
            AppLang.AR -> Locale.forLanguageTag("ar")
            AppLang.RU -> Locale.forLanguageTag("ru-RU")
            AppLang.TR -> Locale.forLanguageTag("tr-TR")
            else -> Locale.forLanguageTag(lang.code.replace('_', '-'))
        }
        val dayFmt = SimpleDateFormat("EE", locale)
        val cal = Calendar.getInstance()
        cal.add(Calendar.DAY_OF_YEAR, -6)

        return buildList {
            for (i in 0 until 7) {
                val key = keyFmt.format(cal.time)
                val rawLbl = dayFmt.format(cal.time)
                val lbl = if (lang == AppLang.AR) rawLbl.take(5) else rawLbl.take(3)
                val obj = root.optJSONObject(key)
                add(
                    DailyStatPoint(
                        dateKey = key,
                        dayLabel = lbl,
                        tlsBypassed = obj?.optLong("tls", 0L) ?: 0L,
                        adsBlocked = obj?.optLong("ads", 0L) ?: 0L,
                    )
                )
                cal.add(Calendar.DAY_OF_YEAR, 1)
            }
        }
    }

    fun loadLast7Days(context: Context, isEnglish: Boolean): List<DailyStatPoint> =
        loadLast7Days(context, if (isEnglish) AppLang.EN else AppLang.TR)

    private fun todayKey(): String {
        return SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Calendar.getInstance().time)
    }
}
