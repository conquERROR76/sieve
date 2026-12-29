package com.sieve.android

import android.app.Application
import com.sieve.android.core.FieldTestLogger

class SieveApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        FieldTestLogger.init(this)
        com.sieve.android.core.UpdateCheckWorker.schedule(this)
    }
}
