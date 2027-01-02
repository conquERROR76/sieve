package com.sieve.android.core

import android.content.Context
import androidx.work.*
import com.sieve.android.BuildConfig
import java.util.concurrent.TimeUnit

class UpdateCheckWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
    override fun doWork(): Result {
        if (BuildConfig.IS_PLAY_STORE) return Result.success()
        val context = applicationContext
        val lang = SieveStrings.resolveLang(SievePrefs.load(context).language)
        val sieve = runCatching { UpdateChecker.checkForUpdateAndNotifyIfNeeded(context, lang) }
        val discord = runCatching { DiscordApkManager.notifyUpdate(context, lang) }
        val sieveFailed = sieve.isFailure || sieve.getOrNull()?.let { it.latestVersion.isNullOrBlank() } == true
        // Resume the two-hour schedule even when a third-party mirror stays offline.
        return if ((sieveFailed || discord.getOrNull() != true) && runAttemptCount < 2) {
            Result.retry()
        } else Result.success()
    }

    companion object {
        fun schedule(context: Context) {
            val request = PeriodicWorkRequestBuilder<UpdateCheckWorker>(2, TimeUnit.HOURS)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15, TimeUnit.MINUTES)
                .build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(
                "sieve-updates", ExistingPeriodicWorkPolicy.UPDATE, request
            )
        }
    }
}
