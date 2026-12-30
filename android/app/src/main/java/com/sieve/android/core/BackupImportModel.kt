package com.sieve.android.core

import android.app.Application
import android.net.Uri
import android.widget.Toast
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream

/** Reads the chosen backup off the main thread (it may be a slow cloud file) and across rotation. */
class BackupImportModel(app: Application) : AndroidViewModel(app) {
    var json by mutableStateOf<String?>(null)

    private var job: Job? = null

    fun read(uri: Uri) {
        val app = getApplication<Application>()
        job?.cancel() // the last chosen file wins
        json = null
        job = viewModelScope.launch {
            val (lang, raw) = withContext(Dispatchers.IO) {
                SieveStrings.resolveLang(SievePrefs.load(app).language) to runCatching { readCapped(app, uri) }.getOrNull()
            }
            if (!raw.isNullOrBlank()) {
                json = raw
            } else {
                Toast.makeText(
                    app,
                    lang.pick(
                        "Geçersiz veya çok büyük JSON dosyası.",
                        "Invalid or oversized JSON file.",
                        "ملف JSON غير صالح أو كبير جداً.",
                        "Некорректный или слишком большой JSON-файл."
                    ),
                    Toast.LENGTH_SHORT
                ).show()
            }
        }
    }

    private fun readCapped(app: Application, uri: Uri): String? =
        app.contentResolver.openInputStream(uri)?.use { input ->
            val out = ByteArrayOutputStream()
            val buf = ByteArray(8192)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                if (out.size() + n > 512 * 1024) return null
                out.write(buf, 0, n)
            }
            String(out.toByteArray(), Charsets.UTF_8)
        }
}
