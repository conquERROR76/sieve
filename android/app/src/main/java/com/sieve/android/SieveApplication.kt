package com.sieve.android

import android.app.Application
import com.sieve.android.core.FieldTestLogger

class SieveApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        FieldTestLogger.init(this)
        // Update checks are optional: a broken WorkManager database must never stop the app or VPN.
        runCatching { com.sieve.android.core.UpdateCheckWorker.schedule(this) }
            .onFailure { android.util.Log.w("SieveApplication", "Update check not scheduled", it) }
    }
}
