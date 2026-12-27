package com.sieve.android.core

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Debug
import android.os.PowerManager
import android.widget.Toast
import androidx.core.content.FileProvider
import androidx.core.content.edit
import com.sieve.android.BuildConfig
import java.io.File
import java.io.FileOutputStream
import java.time.*
import java.time.format.DateTimeFormatter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

data class DailyLogFileInfo(
    val fileName: String,
    val dateLabel: String,
    val sizeKb: Long,
    val file: File,
    val byteCount: Long = file.length(),
)

// Archive only structured diagnostics. Raw engine messages may contain private traffic.
// Disabled for stable v1.0.0 release (kept as no-op on disk per project policy).
object FieldTestLogger {
    val isEnabled: Boolean = false

    private const val LOG_DIR_NAME = "field_logs"
    private const val META_PREF = "sieve_field_log_meta"
    private const val KEY_LAST_EXIT_TS = "last_exit_ts"
    private const val WHATSAPP_PKG = "com.whatsapp"
    private const val WHATSAPP_BUSINESS_PKG = "com.whatsapp.w4b"

    private val initialized = AtomicBoolean(false)
    private val writerLock = Any()
    private val writerExecutor by lazy {
        Executors.newSingleThreadScheduledExecutor { r ->
            Thread(r, "sieve-field-log-writer").apply { isDaemon = true }
        }
    }

    @Volatile
    private var appFilesDir: File? = null
    @Volatile
    private var lastStatusSnap: EngineStatusModel? = null
    @Volatile
    private var installed = LocalDate.now()
    private var activeFile: File? = null
    private var activeDay: LocalDate? = null
    @Volatile var writeFailed = false
        private set

    private val archiving = AtomicBoolean(false)

    fun startEngineArchive() {
        if (!isEnabled || !archiving.compareAndSet(false, true)) return
        SieveNative.nativeEnableFieldEvents()
        writerExecutor.scheduleWithFixedDelay({ drainEngine() }, 1, 1, TimeUnit.SECONDS)
    }

    private fun drainEngine() {
        if (!archiving.get()) return
        val dir = appFilesDir ?: return
        try {
            val batch = SieveNative.nativeDrainFieldEvents()
            if (batch.isEmpty()) return
            batch.lineSequence().filter { it.isNotBlank() }.groupBy { it.substring(1, 11) }
                .forEach { (_, lines) ->
                    val time = LocalDateTime.parse(lines.first().substring(1, 24).replace(' ', 'T'))
                    writeRawSync(dir, lines.joinToString("\n"), time)
                }
        } catch (_: Exception) {
            writeFailed = true
        }
    }

    fun init(context: Context) {
        if (!isEnabled) return
        if (!initialized.compareAndSet(false, true)) return
        val appCtx = context.applicationContext
        appFilesDir = appCtx.filesDir

        @Suppress("DEPRECATION")
        installed = runCatching {
            val millis = appCtx.packageManager.getPackageInfo(appCtx.packageName, 0).firstInstallTime
            Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()).toLocalDate()
        }.getOrDefault(LocalDate.now())
        enqueue {
            writeHeader(appCtx)
            recordHistoricalExitReasons(appCtx)
        }

        // Install chained crash handler writing synchronously before process exits
        val prevHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            try {
                val stack = throwable.stackTrace.take(24).joinToString("\n") {
                    "${it.className}.${it.methodName}:${it.lineNumber}"
                }
                drainEngine()
                writeRawSync(
                    appCtx.filesDir,
                    formatLine("CRASH", "${throwable.javaClass.name}\n$stack")
                )
            } catch (_: Throwable) {
            }
            prevHandler?.uncaughtException(thread, throwable)
        }
    }

    fun logEvent(tag: String, message: String) {
        if (!isEnabled) return
        val clean = sanitizeLine(message)
        val now = LocalDateTime.now()
        val line = formatLine(tag, clean)
        val dirRoot = appFilesDir ?: return
        enqueue {
            writeRawSync(dirRoot, line, now)
        }
    }

    fun logConfigSnapshot(tag: String, cfg: AndroidConfigModel) {
        if (!isEnabled) return
        val customDohSummary = cfg.customDohUrl.isNotBlank()
        val tunnelSummary = cfg.upstreamTunnelEnabled
        val msg = "op=${cfg.operationMode} isp=${cfg.ispPreset}(wifi=${cfg.wifiIspPreset},mob=${cfg.mobileIspPreset}) " +
            "bypass=${cfg.bypassMode} doh=${cfg.dohProvider}(custom=$customDohSummary) " +
            "adblock=${cfg.adBlockEnabled}(wl=${cfg.adblockWhitelist.size},bl=${cfg.adblockCustomBlock.size}) " +
            "kyk=${cfg.kykMode}(auto=${cfg.autoKykDetect}) quic=${cfg.blockQuic} ipv6=${cfg.ipv6Enabled} " +
            "route=${cfg.appRoutingMode}(excl=${cfg.excludedPackages.size},incl=${cfg.includedPackages.size}) " +
            "packs=${cfg.enabledPackIds.size} customDom=${cfg.customDomains.size} " +
            "wifiShield=${cfg.publicWifiShieldEnabled}(bankDns=${cfg.bankSafeDnsEnabled},strictHttp=${cfg.strictHttpsPublicWifi}) " +
            "tunnel=$tunnelSummary hotspot=${cfg.hotspotProxyEnabled}:${cfg.hotspotProxyPort} " +
            "boot=${cfg.bootAutoStart} notifStats=${cfg.liveNotificationStats}"
        logEvent(tag, msg)
    }

    fun logHeartbeat(
        context: Context,
        status: EngineStatusModel,
        transport: String,
        autoKyk: Boolean,
    ) {
        if (!isEnabled) return
        lastStatusSnap = status
        val rt = Runtime.getRuntime()
        val javaUsedMb = (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024)
        val nativeMb = Debug.getNativeHeapAllocatedSize() / (1024 * 1024)
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val ignoringBatt = try {
            pm?.isIgnoringBatteryOptimizations(context.packageName) == true
        } catch (_: Throwable) {
            false
        }
        val msg = "running=${status.running} transport=$transport autoKyk=$autoKyk " +
            "conns=${status.activeConnections} tls=${status.bypassedCount} ads=${status.adsBlocked} " +
            "threats=${status.threatsBlocked} dns=${status.dnsQueries} learned=${status.learnedStrategies} " +
            "avgLat=${status.avgLatencyMs}ms tx=${status.txBytes}B rx=${status.rxBytes}B " +
            "javaHeap=${javaUsedMb}MB nativeHeap=${nativeMb}MB battExempt=$ignoringBatt " +
            "hotspot=${status.hotspotProxyRunning}:${status.hotspotProxyPort} tunnel=${status.upstreamTunnelActive}"
        logEvent("HEARTBEAT", msg)
    }

    fun logUserMarker(
        context: Context,
        category: String,
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
        transport: String,
        autoKyk: Boolean,
    ) {
        if (!isEnabled) return
        val dirRoot = appFilesDir ?: context.applicationContext.filesDir
        val effStatus = status ?: lastStatusSnap
        val cleanCat = category
        val rt = Runtime.getRuntime()
        val javaUsedMb = (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024)
        val nativeMb = Debug.getNativeHeapAllocatedSize() / (1024 * 1024)
        val block = buildString {
            appendLine("========== USER MARKER ==========")
            appendLine(formatLine("MARKER", "category=\"$cleanCat\""))
            appendLine(formatLine("MARKER", "transport=$transport autoKyk=$autoKyk javaHeap=${javaUsedMb}MB nativeHeap=${nativeMb}MB"))
            if (effStatus != null) {
                appendLine(
                    formatLine(
                        "MARKER",
                        "status running=${effStatus.running} conns=${effStatus.activeConnections} " +
                            "tls=${effStatus.bypassedCount} ads=${effStatus.adsBlocked} threats=${effStatus.threatsBlocked} " +
                            "dns=${effStatus.dnsQueries} avgLat=${effStatus.avgLatencyMs}ms tx=${effStatus.txBytes} rx=${effStatus.rxBytes}"
                    )
                )
            }
            appendLine(formatLine("MARKER", "cfg op=${cfg.operationMode} isp=${cfg.ispPreset} bypass=${cfg.bypassMode} doh=${cfg.dohProvider} kyk=${cfg.kykMode} ipv6=${cfg.ipv6Enabled} route=${cfg.appRoutingMode}"))
            append("=================================")
        }
        enqueueAndFlush {
            writeRawSync(dirRoot, block)
        }
    }

    fun listDailyLogs(context: Context): List<DailyLogFileInfo> {
        if (!isEnabled) return emptyList()
        flushPending()
        val dir = ensureLogDir(context.filesDir)
        val files = dir.listFiles { f ->
            isDaily(f)
        } ?: return emptyList()
        return files
            .sortedByDescending { it.lastModified() }
            .map { f ->
                val dateLbl = f.name.removePrefix("sieve-").removeSuffix(".txt")
                val kb = ((f.length() + 1023L) / 1024L).coerceAtLeast(if (f.length() > 0) 1L else 0L)
                DailyLogFileInfo(f.name, dateLbl, kb, f)
            }
    }

    fun totalLogSizeKb(context: Context): Long {
        if (!isEnabled) return 0L
        val dir = File(context.filesDir, LOG_DIR_NAME)
        val files = dir.listFiles { f ->
            isDaily(f)
        } ?: return 0L
        val totalBytes = files.sumOf { it.length() }
        return if (totalBytes == 0L) 0L else ((totalBytes + 1023L) / 1024L)
    }

    const val PAGE_BYTES = 16384L

    fun readPage(file: File, page: Int): String {
        if (!isEnabled || !isDaily(file)) return ""
        return runCatching {
            java.io.RandomAccessFile(file, "r").use { input ->
                fun boundary(offset: Long): Long {
                    input.seek(offset)
                    while (input.filePointer < input.length()) {
                        val pos = input.filePointer
                        if (input.read() and 192 != 128) return pos
                    }
                    return input.length()
                }
                val start = boundary(page * PAGE_BYTES)
                val end = boundary((page + 1L) * PAGE_BYTES)
                input.seek(start)
                String(ByteArray((end - start).toInt()).also { input.readFully(it) }, Charsets.UTF_8)
            }
        }.getOrDefault("Okunamadı")
    }

    fun buildMergedReportFile(
        context: Context,
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
    ): File {
        check(isEnabled)
        flushPending()
        val dir = ensureLogDir(context.filesDir)
        val out = File.createTempFile("sieve-report-", ".txt", ensureLogDir(context.cacheDir))
        val dailyFiles = dir.listFiles { isDaily(it) && !it.name.startsWith("sieve-") }
            ?.sortedBy { it.lastModified() }.orEmpty()

        FileOutputStream(out, false).bufferedWriter(Charsets.UTF_8).use { w ->
            w.appendLine("############################################################")
            w.appendLine("# Sieve Android Field-Test (Beta) Raporu")
            w.appendLine("# Oluşturulma: ${timestampStr()}")
            w.appendLine("# Sürüm: ${BuildConfig.VERSION_NAME} (code=${BuildConfig.VERSION_CODE})")
            w.appendLine("# Cihaz: ${Build.MANUFACTURER} ${Build.MODEL} | Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
            w.appendLine("# ABI: ${Build.SUPPORTED_ABIS.joinToString(",")}")
            w.appendLine("# Gizlilik: [direct] ve [bank_safe] alan adları ile tüm URL sırları maskelenmiştir.")
            w.appendLine("# Gün sayısı: ${dailyFiles.size}")
            w.appendLine("# Config: op=${cfg.operationMode} isp=${cfg.ispPreset} bypass=${cfg.bypassMode} doh=${cfg.dohProvider} kyk=${cfg.kykMode} ipv6=${cfg.ipv6Enabled} route=${cfg.appRoutingMode} adblock=${cfg.adBlockEnabled}")
            if (status != null) {
                w.appendLine("# Anlık Durum: running=${status.running} tls=${status.bypassedCount} ads=${status.adsBlocked} threats=${status.threatsBlocked} dns=${status.dnsQueries} conns=${status.activeConnections} avgLat=${status.avgLatencyMs}ms")
            }
            w.appendLine("############################################################")
            w.appendLine()
            for (f in dailyFiles) {
                w.appendLine("==================== ${f.name} (${f.length()} B) ====================")
                f.bufferedReader(Charsets.UTF_8).use { reader -> reader.copyTo(w) }
                w.appendLine()
            }
        }
        return out
    }

    fun snapshot(context: Context, source: File): File {
        check(isEnabled && daily.matches(source.name) && source.parentFile == File(context.filesDir, LOG_DIR_NAME))
        flushPending()
        val out = File.createTempFile(source.nameWithoutExtension + "-", ".txt", ensureLogDir(context.cacheDir))
        source.inputStream().use { input ->
            out.outputStream().use { output -> input.copyTo(output) }
        }
        return out
    }

    fun shareLogFile(context: Context, file: File, preferWhatsApp: Boolean) {
        if (!isEnabled) return
        if (!file.isFile || file.parentFile != File(context.cacheDir, LOG_DIR_NAME)) {
            Toast.makeText(context, "Paylaşılacak log dosyası bulunamadı.", Toast.LENGTH_SHORT).show()
            return
        }
        try {
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                file
            )
            val baseIntent = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(Intent.EXTRA_SUBJECT, "Sieve Beta Test Log - ${file.name}")
                putExtra(
                    Intent.EXTRA_TEXT,
                    "Sieve Android Beta saha testi log dosyası (${file.name}). Alan adları gizlenmiştir."
                )
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            if (preferWhatsApp) {
                val waPkg = findInstalledPackage(context, listOf(WHATSAPP_PKG, WHATSAPP_BUSINESS_PKG))
                if (waPkg != null) {
                    val waIntent = Intent(baseIntent).apply { setPackage(waPkg) }
                    context.startActivity(waIntent)
                    return
                }
            }
            context.startActivity(Intent.createChooser(baseIntent, "Sieve Log Dosyasını Paylaş"))
        } catch (t: Throwable) {
            try {
                val uri = FileProvider.getUriForFile(
                    context,
                    "${context.packageName}.fileprovider",
                    file
                )
                val fallback = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_STREAM, uri)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                context.startActivity(Intent.createChooser(fallback, "Sieve Log Dosyasını Paylaş"))
            } catch (_: Throwable) {
                Toast.makeText(context, "Paylaşım açılamadı: ${t.message}", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun clearAllLogs(context: Context) {
        if (!isEnabled) return
        enqueueAndFlush {
            drainEngine()
            listOf(context.filesDir, context.cacheDir).flatMap { File(it, LOG_DIR_NAME).listFiles().orEmpty().toList() }.forEach { f ->
                if (f.isFile) {
                    try { f.delete() } catch (_: Throwable) {}
                }
            }
            activeFile = null
            writeRawSync(
                context.filesDir,
                formatLine("LOG", "Günlük loglar kullanıcı tarafından temizlendi.")
            )
        }
    }

    private val sensitive = Regex("""(?i)\S*(?:://|@|\.[a-z]{2,}\b|\d+\.\d+\.\d+|:[\da-f]*:)\S*|(?:authorization|password|token|secret|ssid|domain|localDns)\s*[:=].*""")
    internal fun sanitizeLine(raw: String): String =
        sensitive.replace(raw.take(4096).replace('\n', ' ').replace('\r', ' '), "[private]")

    private fun writeHeader(context: Context) {
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val battExempt = try {
            pm?.isIgnoringBatteryOptimizations(context.packageName) == true
        } catch (_: Throwable) {
            false
        }
        val header = buildString {
            appendLine("---------- APP START ----------")
            appendLine(
                formatLine(
                    "DEVICE",
                    "${Build.MANUFACTURER} ${Build.MODEL} | Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}) | " +
                        "ABI=${Build.SUPPORTED_ABIS.joinToString(",")} | app=${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}) | " +
                        "pkg=${context.packageName} | locale=${Locale.getDefault()} | battExempt=$battExempt"
                )
            )
        }
        writeRawSync(context.filesDir, header.trimEnd())
    }

    private fun recordHistoricalExitReasons(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        try {
            val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager ?: return
            val prefs = context.getSharedPreferences(META_PREF, Context.MODE_PRIVATE)
            val lastSeenTs = prefs.getLong(KEY_LAST_EXIT_TS, 0L)
            val reasons = am.getHistoricalProcessExitReasons(context.packageName, 0, 5)
            var newestTs = lastSeenTs
            for (info in reasons.sortedBy { it.timestamp }) {
                if (info.timestamp <= lastSeenTs) continue
                newestTs = maxOf(newestTs, info.timestamp)
                val tsFmt = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date(info.timestamp))
                val reasonName = exitReasonName(info.reason)
                val desc = "[private]"
                val pssMb = info.pss / 1024L
                val rssMb = info.rss / 1024L
                writeRawSync(
                    context.filesDir,
                    formatLine(
                        "EXIT_INFO",
                        "prevExitAt=$tsFmt reason=$reasonName(${info.reason}) status=${info.status} " +
                            "importance=${info.importance} pss=${pssMb}MB rss=${rssMb}MB desc=\"$desc\""
                    )
                )
            }
            if (newestTs > lastSeenTs) {
                prefs.edit { putLong(KEY_LAST_EXIT_TS, newestTs) }
            }
        } catch (_: Throwable) {
        }
    }

    private fun exitReasonName(code: Int): String = when (code) {
        1 -> "EXIT_SELF"
        2 -> "SIGNALED"
        3 -> "LOW_MEMORY"
        4 -> "APP_CRASH"
        5 -> "APP_CRASH_NATIVE"
        6 -> "ANR"
        7 -> "INITIALIZATION_FAILURE"
        8 -> "PERMISSION_CHANGE"
        9 -> "EXCESSIVE_RESOURCE_USAGE"
        10 -> "USER_REQUESTED"
        11 -> "USER_STOPPED"
        12 -> "DEPENDENCY_DIED"
        13 -> "OTHER"
        else -> "REASON_$code"
    }

    private fun findInstalledPackage(context: Context, candidates: List<String>): String? {
        val pm = context.packageManager
        for (pkg in candidates) {
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    pm.getPackageInfo(pkg, PackageManager.PackageInfoFlags.of(0))
                } else {
                    @Suppress("DEPRECATION")
                    pm.getPackageInfo(pkg, 0)
                }
                return pkg
            } catch (_: Throwable) {
            }
        }
        return null
    }

    private fun ensureLogDir(filesDir: File): File {
        val dir = File(filesDir, LOG_DIR_NAME)
        if (!dir.exists()) dir.mkdirs()
        return dir
    }

    private val dayFormat = DateTimeFormatter.ofPattern("dd.MM.yyyy", Locale.ROOT)
    private val timeFormat = DateTimeFormatter.ofPattern("HH.mm", Locale.ROOT)
    private val legacy = Regex("""sieve-\d{4}-\d\d-\d\d\.txt""")
    private val daily = Regex("""\d\d\.\d\d\.\d{4}-\d\d\.\d\d-\d+\.gün-.+\.txt""")
    private fun isDaily(file: File) = file.isFile && (legacy.matches(file.name) || daily.matches(file.name))

    internal fun archiveName(first: LocalDate, now: LocalDateTime, model: String): String {
        val day = (now.toLocalDate().toEpochDay() - first.toEpochDay()).coerceAtLeast(0) + 1
        val safe = model.replace(Regex("[^A-Za-z0-9 _-]"), "_").take(64).ifBlank { "Android" }
        return "${now.format(dayFormat)}-${now.format(timeFormat)}-$day.gün-$safe.txt"
    }

    private fun writeRawSync(filesDir: File, content: String, now: LocalDateTime = LocalDateTime.now()) {
        synchronized(writerLock) {
            try {
                val date = now.toLocalDate()
                if (activeDay != date || activeFile == null) {
                    val dir = ensureLogDir(filesDir)
                    activeFile = dir.listFiles()?.firstOrNull {
                        it.name.startsWith(now.format(dayFormat) + "-") && isDaily(it)
                    } ?: File(dir, archiveName(installed, now, Build.MODEL))
                    activeDay = date
                }
                appendBytes(checkNotNull(activeFile), content + "\n")
                writeFailed = false
            } catch (_: java.io.IOException) {
                writeFailed = true
            }
        }
    }

    private fun appendBytes(file: File, text: String) {
        FileOutputStream(file, true).use { fos ->
            fos.write(text.toByteArray(Charsets.UTF_8))
        }
    }

    private fun enqueue(task: () -> Unit) {
        try {
            writerExecutor.execute {
                try { task() } catch (_: Throwable) {}
            }
        } catch (_: Throwable) {
        }
    }

    private fun enqueueAndFlush(task: () -> Unit) {
        try {
            writerExecutor.submit {
                try { task() } catch (_: Throwable) {}
            }.get(2, TimeUnit.SECONDS)
        } catch (_: Throwable) {
            // The queued task can still finish after a timeout. Do not run it twice.
        }
    }

    private fun flushPending() {
        try {
            writerExecutor.submit { drainEngine() }.get(2, TimeUnit.SECONDS)
        } catch (_: Throwable) {
        }
    }

    private fun formatLine(tag: String, message: String): String {
        return "[${timestampStr()}] [$tag] $message"
    }

    private fun timestampStr(): String =
        SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS", Locale.US).format(Date())


}
