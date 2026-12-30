package com.sieve.android.core

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean

/** Keeps the APK download alive across rotation, with a single active attempt. */
class UpdateDownloadModel(app: Application) : AndroidViewModel(app) {
    var downloading by mutableStateOf(false)
        private set
    var bytes by mutableLongStateOf(0L)
        private set
    var total by mutableLongStateOf(0L)
        private set
    var apk by mutableStateOf<File?>(null)
        private set
    var error by mutableStateOf<String?>(null)
    var update by mutableStateOf<UpdateCheckResult?>(null)
    var installReady by mutableStateOf(false)

    var checking by mutableStateOf(false)
        private set

    private var cancelled = AtomicBoolean(false)

    fun check(lang: AppLang) {
        if (checking) return
        checking = true
        error = null
        viewModelScope.launch {
            try {
                val app = getApplication<Application>()
                update = withContext(Dispatchers.IO) {
                    UpdateChecker.checkForUpdateAndNotifyIfNeeded(app, lang = lang, force = true)
                        ?: UpdateChecker.checkForUpdate(app, lang = lang)
                }
            } finally {
                checking = false
            }
        }
    }

    fun start(update: UpdateCheckResult, lang: AppLang) {
        if (downloading) return
        val flag = AtomicBoolean(false)
        cancelled = flag
        downloading = true
        bytes = 0L
        total = update.apkSizeBytes
        apk = null
        error = null
        installReady = false
        viewModelScope.launch {
            val outcome = withContext(Dispatchers.IO) {
                UpdateChecker.downloadApkUpdate(
                    context = getApplication(),
                    result = update,
                    lang = lang,
                    isCancelled = flag::get,
                    onProgress = { done, size ->
                        viewModelScope.launch {
                            if (!flag.get()) {
                                bytes = done
                                if (size > 0L) total = size
                            }
                        }
                    },
                )
            }
            if (flag.get()) return@launch
            downloading = false
            when (outcome) {
                is ApkDownloadResult.Success -> {
                    apk = outcome.file
                    installReady = true
                }
                is ApkDownloadResult.Error -> error = outcome.message
                is ApkDownloadResult.Cancelled -> bytes = 0L
            }
        }
    }

    fun cancel() {
        cancelled.set(true)
        downloading = false
        bytes = 0L
    }

    override fun onCleared() = cancelled.set(true)
}
