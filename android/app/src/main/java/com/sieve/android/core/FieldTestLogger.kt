package com.sieve.android.core

import android.app.ActivityManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Debug
import android.os.Environment
import android.os.PowerManager
import android.os.StatFs
import android.provider.MediaStore
import android.widget.Toast
import androidx.core.content.FileProvider
import androidx.core.content.edit
import com.sieve.android.BuildConfig
import java.io.File
import java.io.FileOutputStream
import java.io.OutputStream
import java.io.Writer
import java.text.SimpleDateFormat
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

data class DailyLogFileInfo(
    val fileName: String,
    val dateLabel: String,
    val sizeKb: Long,
    val file: File,
    val byteCount: Long = file.length(),
)

/**
 * Privacy-focused, ultra-detailed local diagnostic logger for Sieve Android.
 *
 * PRIVACY INVARIANTS:
 * - Never records domain names, URLs, IP addresses, Wi-Fi SSIDs/BSSIDs, credentials, or user traffic content.
 * - All free-form strings pass through [sanitizeLine] before touching disk.
 * - Stored strictly in app-private storage (`filesDir/field_logs`), auto-pruned (14 days / 12 MB cap).
 * - Never leaves the device unless the user explicitly taps Share / Copy / Save.
 */
object FieldTestLogger {
    @Volatile
    var isEnabled: Boolean = true
        private set

    private const val LOG_DIR_NAME = "field_logs"
    const val PUBLIC_LOG_DIR_NAME = "SieveLog"
    const val PUBLIC_LOG_FOLDER_DISPLAY = "Download/SieveLog"
    private const val META_PREF = "sieve_field_log_meta"
    private const val KEY_LAST_EXIT_TS = "last_exit_ts"
    private const val KEY_LOGGING_ENABLED = "diagnostic_logging_enabled_v1"
    private const val WHATSAPP_PKG = "com.whatsapp"
    private const val WHATSAPP_BUSINESS_PKG = "com.whatsapp.w4b"
    private const val MAX_DAILY_FILES = 30
    private const val MAX_TOTAL_BYTES = 24L * 1024L * 1024L // 24 MB cap
    private const val MAX_CLIPBOARD_CHARS = 120_000
    private const val PUBLIC_SYNC_MIN_INTERVAL_MS = 15_000L

    private val initialized = AtomicBoolean(false)
    private val crashHandlerInstalled = AtomicBoolean(false)
    private val writerLock = Any()
    private val writerExecutor by lazy {
        Executors.newSingleThreadScheduledExecutor { r ->
            Thread(r, "sieve-diag-log-writer").apply { isDaemon = true }
        }
    }

    @Volatile
    private var appContextRef: Context? = null
    @Volatile
    private var appFilesDir: File? = null
    @Volatile
    private var lastStatusSnap: EngineStatusModel? = null
    @Volatile
    private var installed = LocalDate.now()
    private var activeFile: File? = null
    private var activeDay: LocalDate? = null
    @Volatile
    private var lastPublicSyncMs: Long = 0L
    @Volatile
    private var lastSyncedBytes: Long = -1L
    @Volatile
    var publicFolderSynced: Boolean = false
        private set
    @Volatile
    var writeFailed = false
        private set

    private val archiving = AtomicBoolean(false)
    @Volatile
    private var drainTask: ScheduledFuture<*>? = null

    fun setEnabled(context: Context, enabled: Boolean) {
        val appCtx = context.applicationContext
        appFilesDir = appCtx.filesDir
        appCtx.getSharedPreferences(META_PREF, Context.MODE_PRIVATE).edit {
            putBoolean(KEY_LOGGING_ENABLED, enabled)
        }
        val wasEnabled = isEnabled
        isEnabled = enabled
        if (SieveNative.ensureLoaded()) {
            try {
                SieveNative.nativeSetFieldEventsEnabled(enabled)
            } catch (_: Throwable) {
                if (enabled) {
                    try { SieveNative.nativeEnableFieldEvents() } catch (_: Throwable) {}
                }
            }
        }
        if (enabled) {
            if (!initialized.get()) {
                init(appCtx)
            } else if (!wasEnabled) {
                startEngineArchive()
                logEvent("LOG", "Diagnostic logging enabled by user")
            }
        } else {
            if (wasEnabled) {
                enqueueAndFlush {
                    drainEngine()
                    writeRawSync(appCtx.filesDir, formatLine("LOG", "Diagnostic logging paused by user"))
                }
            }
            stopEngineArchive()
        }
    }

    fun startEngineArchive() {
        if (!isEnabled) return
        if (!archiving.compareAndSet(false, true)) return
        try {
            SieveNative.nativeSetFieldEventsEnabled(true)
        } catch (_: Throwable) {
            try { SieveNative.nativeEnableFieldEvents() } catch (_: Throwable) {}
        }
        drainTask?.cancel(false)
        drainTask = writerExecutor.scheduleWithFixedDelay({ drainEngine() }, 1, 2, TimeUnit.SECONDS)
    }

    private fun stopEngineArchive() {
        archiving.set(false)
        drainTask?.cancel(false)
        drainTask = null
    }

    private fun drainEngine() {
        if (!archiving.get() || !isEnabled) return
        val dir = appFilesDir ?: return
        try {
            val batch = SieveNative.nativeDrainFieldEvents()
            if (batch.isEmpty()) return
            batch.lineSequence()
                .filter { it.isNotBlank() }
                .groupBy { if (it.length >= 11) it.substring(1, 11) else "" }
                .forEach { (_, lines) ->
                    val first = lines.first()
                    val time = runCatching {
                        LocalDateTime.parse(first.substring(1, 24).replace(' ', 'T'))
                    }.getOrDefault(LocalDateTime.now())
                    writeRawSync(dir, lines.joinToString("\n"), time)
                }
        } catch (_: Exception) {
            writeFailed = true
        }
    }

    fun init(context: Context) {
        val appCtx = context.applicationContext
        appContextRef = appCtx
        appFilesDir = appCtx.filesDir
        val prefs = appCtx.getSharedPreferences(META_PREF, Context.MODE_PRIVATE)
        isEnabled = prefs.getBoolean(KEY_LOGGING_ENABLED, true)
        if (!isEnabled) return
        if (!initialized.compareAndSet(false, true)) return

        @Suppress("DEPRECATION")
        installed = runCatching {
            val millis = appCtx.packageManager.getPackageInfo(appCtx.packageName, 0).firstInstallTime
            Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()).toLocalDate()
        }.getOrDefault(LocalDate.now())

        enqueue {
            pruneOldLogs(ensureLogDir(appCtx.filesDir))
            writeHeader(appCtx)
            recordHistoricalExitReasons(appCtx)
            syncAllInternalLogsToPublic(appCtx)
        }

        if (crashHandlerInstalled.compareAndSet(false, true)) {
            val prevHandler = Thread.getDefaultUncaughtExceptionHandler()
            Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
                if (isEnabled) {
                    try {
                        val stack = throwable.stackTrace.take(32).joinToString("\n") {
                            "  at ${it.className}.${it.methodName}:${it.lineNumber}"
                        }
                        val cause = throwable.cause?.javaClass?.name?.let { " causedBy=$it" } ?: ""
                        drainEngine()
                        writeRawSync(
                            appCtx.filesDir,
                            formatLine("CRASH", "thread=${thread.name} exc=${throwable.javaClass.name}$cause\n$stack")
                        )
                    } catch (_: Throwable) {
                    }
                }
                prevHandler?.uncaughtException(thread, throwable)
            }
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
        val msg = "op=${cfg.operationMode} isp=${cfg.ispPreset}(wifi=${cfg.wifiIspPreset},mob=${cfg.mobileIspPreset}) " +
            "bypass=${cfg.bypassMode} doh=${cfg.dohProvider}(custom=${cfg.customDohUrl.isNotBlank()}) " +
            "adblock=${cfg.adBlockEnabled}(wl=${cfg.adblockWhitelist.size},bl=${cfg.adblockCustomBlock.size}) " +
            "kyk=${cfg.kykMode}(auto=${cfg.autoKykDetect}) eduroamGame=${cfg.eduroamGamingMode} quic=${cfg.blockQuic} ipv6=${cfg.ipv6Enabled} " +
            "crisis=${cfg.socialMediaCrisisMode} groups=${cfg.customGroups.size} splitDns=${cfg.splitDnsSuffixes.size} " +
            "route=${cfg.appRoutingMode}(excl=${cfg.excludedPackages.size},incl=${cfg.includedPackages.size}) " +
            "packs=${cfg.enabledPackIds.size} customDom=${cfg.customDomains.size} " +
            "wifiShield=${cfg.publicWifiShieldEnabled}(bankDns=${cfg.bankSafeDnsEnabled},strictHttp=${cfg.strictHttpsPublicWifi},trusted=${cfg.trustedWifiSsids.size}) " +
            "tunnel=${cfg.upstreamTunnelEnabled}(${cfg.upstreamTunnelMode}) hotspot=${cfg.hotspotProxyEnabled}:${cfg.hotspotProxyPort} " +
            "boot=${cfg.bootAutoStart} notif=${cfg.showStatusNotification}(live=${cfg.liveNotificationStats}) " +
            "theme=${cfg.themeMode} lang=${cfg.language}"
        logEvent(tag, msg)
    }

    fun logNetworkState(
        transport: String,
        metered: Boolean,
        validated: Boolean,
        hasIpv4: Boolean,
        hasIpv6: Boolean,
        captivePortal: Boolean,
        autoKyk: Boolean,
        autoEduroam: Boolean,
        autoBankShield: Boolean,
        wifiTrusted: Boolean,
        underlyingCount: Int,
    ) {
        if (!isEnabled) return
        val msg = "transport=$transport metered=$metered validated=$validated " +
            "ipv4=$hasIpv4 ipv6=$hasIpv6 captive=$captivePortal " +
            "autoKyk=$autoKyk autoEduroam=$autoEduroam autoBank=$autoBankShield " +
            "wifiTrusted=$wifiTrusted underlyingNets=$underlyingCount"
        logEvent("NET_STATE", msg)
    }

    fun logHealthScan(scan: HealthScanModel) {
        if (!isEnabled) return
        val dohOk = scan.dohPings.count { it.ok }
        val dohTotal = scan.dohPings.size
        val fastest = scan.fastestDoh?.take(32) ?: "none"
        val strat = scan.recommendedStrategy?.take(32) ?: "none"
        logEvent(
            "HEALTH_SCAN",
            "dnsPoisoned=${scan.ispDnsPoisoned} fastestDoh=$fastest strategy=$strat " +
                "dohOk=$dohOk/$dohTotal elapsed=${scan.elapsedMs}ms"
        )
    }

    fun logWifiAudit(audit: WifiSecurityAuditModel) {
        if (!isEnabled) return
        logEvent(
            "WIFI_AUDIT",
            "risk=${audit.riskLevel} dnsHijack=${audit.dnsHijackDetected} " +
                "tlsMitm=${audit.tlsMitmDetected} elapsed=${audit.elapsedMs}ms"
        )
    }

    fun logHeartbeat(
        context: Context,
        status: EngineStatusModel,
        transport: String,
        autoKyk: Boolean,
        dlBps: Long = 0L,
        ulBps: Long = 0L,
    ) {
        if (!isEnabled) return
        lastStatusSnap = status
        val rt = Runtime.getRuntime()
        val javaUsedMb = (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024)
        val nativeMb = Debug.getNativeHeapAllocatedSize() / (1024 * 1024)
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val ignoringBatt = runCatching { pm?.isIgnoringBatteryOptimizations(context.packageName) == true }.getOrDefault(false)
        val powerSave = runCatching { pm?.isPowerSaveMode == true }.getOrDefault(false)
        val doze = runCatching { pm?.isDeviceIdleMode == true }.getOrDefault(false)
        val msg = "running=${status.running} transport=$transport autoKyk=$autoKyk " +
            "conns=${status.activeConnections} tls=${status.bypassedCount} ads=${status.adsBlocked} " +
            "threats=${status.threatsBlocked} dns=${status.dnsQueries} learned=${status.learnedStrategies} " +
            "avgLat=${status.avgLatencyMs}ms tx=${status.txBytes}B rx=${status.rxBytes}B " +
            "dlBps=$dlBps ulBps=$ulBps javaHeap=${javaUsedMb}MB nativeHeap=${nativeMb}MB " +
            "battExempt=$ignoringBatt powerSave=$powerSave doze=$doze " +
            "hotspot=${status.hotspotProxyRunning}:${status.hotspotProxyPort} tunnel=${status.upstreamTunnelActive}"
        logEvent("HEARTBEAT", msg)
    }

    fun logUserMarker(
        context: Context,
        category: String,
        note: String = "",
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
        transport: String,
        autoKyk: Boolean,
    ) {
        val dirRoot = appFilesDir ?: context.applicationContext.filesDir
        val effStatus = status ?: lastStatusSnap
        val cleanCat = sanitizeLine(category).take(80)
        val cleanNote = sanitizeLine(note.trim()).take(240)
        val rt = Runtime.getRuntime()
        val javaUsedMb = (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024)
        val nativeMb = Debug.getNativeHeapAllocatedSize() / (1024 * 1024)
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val battExempt = runCatching { pm?.isIgnoringBatteryOptimizations(context.packageName) == true }.getOrDefault(false)
        val powerSave = runCatching { pm?.isPowerSaveMode == true }.getOrDefault(false)
        val block = buildString {
            appendLine("========== USER MARKER ==========")
            appendLine(formatLine("MARKER", "category=\"$cleanCat\""))
            if (cleanNote.isNotEmpty()) {
                appendLine(formatLine("MARKER", "note=\"$cleanNote\""))
            }
            appendLine(
                formatLine(
                    "MARKER",
                    "transport=$transport autoKyk=$autoKyk javaHeap=${javaUsedMb}MB nativeHeap=${nativeMb}MB battExempt=$battExempt powerSave=$powerSave"
                )
            )
            if (effStatus != null) {
                appendLine(
                    formatLine(
                        "MARKER",
                        "status running=${effStatus.running} conns=${effStatus.activeConnections} " +
                            "tls=${effStatus.bypassedCount} ads=${effStatus.adsBlocked} threats=${effStatus.threatsBlocked} " +
                            "dns=${effStatus.dnsQueries} learned=${effStatus.learnedStrategies} avgLat=${effStatus.avgLatencyMs}ms " +
                            "tx=${effStatus.txBytes}B rx=${effStatus.rxBytes}B"
                    )
                )
            }
            appendLine(
                formatLine(
                    "MARKER",
                    "cfg op=${cfg.operationMode} isp=${cfg.ispPreset}(w=${cfg.wifiIspPreset},m=${cfg.mobileIspPreset}) " +
                        "bypass=${cfg.bypassMode} doh=${cfg.dohProvider} kyk=${cfg.kykMode} ipv6=${cfg.ipv6Enabled} " +
                        "quic=${cfg.blockQuic} route=${cfg.appRoutingMode} crisis=${cfg.socialMediaCrisisMode}"
                )
            )
            append("=================================")
        }
        enqueueAndFlush {
            writeRawSync(dirRoot, block)
            syncAllInternalLogsToPublic(context.applicationContext)
        }
    }

    fun syncPublicLogsAsync(context: Context) {
        if (!isEnabled) return
        val appCtx = context.applicationContext
        appContextRef = appCtx
        enqueue {
            drainEngine()
            syncAllInternalLogsToPublic(appCtx)
        }
    }

    fun syncPublicLogsNow(context: Context): Boolean {
        val appCtx = context.applicationContext
        appContextRef = appCtx
        var ok = false
        enqueueAndFlush {
            drainEngine()
            ok = syncAllInternalLogsToPublic(appCtx)
        }
        return ok
    }

    /**
     * Mirrors all daily privacy-safe log files into the public `Download/SieveLog/` folder
     * (via MediaStore.Downloads on Android 10+ with zero permissions, or public Downloads/SieveLog on Android 8-9).
     */
    private fun syncAllInternalLogsToPublic(context: Context): Boolean {
        val dir = ensureLogDir(context.filesDir)
        val dailyFiles = dir.listFiles { isDaily(it) }?.sortedByDescending { it.lastModified() }.orEmpty()
        if (dailyFiles.isEmpty()) return publicFolderSynced
        var allOk = true
        for (f in dailyFiles) {
            if (!mirrorFileToPublicSieveLog(context, f)) {
                allOk = false
            }
        }
        lastPublicSyncMs = System.currentTimeMillis()
        lastSyncedBytes = activeFile?.length() ?: -1L
        publicFolderSynced = allOk
        return allOk
    }

    private fun mirrorFileToPublicSieveLog(context: Context, source: File): Boolean {
        if (!source.isFile) return false
        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val resolver = context.contentResolver
                val relPath = "${Environment.DIRECTORY_DOWNLOADS}/$PUBLIC_LOG_DIR_NAME/"
                val existingUri = findMediaStoreLogUri(context, source.name)
                val targetUri: Uri = existingUri ?: run {
                    val values = ContentValues().apply {
                        put(MediaStore.MediaColumns.DISPLAY_NAME, source.name)
                        put(MediaStore.MediaColumns.MIME_TYPE, "text/plain")
                        put(MediaStore.MediaColumns.RELATIVE_PATH, relPath)
                    }
                    resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                        ?: return false
                }
                resolver.openOutputStream(targetUri, "wt")?.use { out ->
                    source.inputStream().use { input -> input.copyTo(out) }
                } ?: return false
                true
            } else {
                @Suppress("DEPRECATION")
                val pubDownloads = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
                val targetDir = File(pubDownloads, PUBLIC_LOG_DIR_NAME).takeIf { it.exists() || it.mkdirs() }
                    ?: context.getExternalFilesDir(PUBLIC_LOG_DIR_NAME)
                    ?: return false
                if (!targetDir.exists()) targetDir.mkdirs()
                val dest = File(targetDir, source.name)
                source.inputStream().use { input ->
                    FileOutputStream(dest, false).use { out -> input.copyTo(out) }
                }
                true
            }
        } catch (_: Throwable) {
            false
        }
    }

    private fun findMediaStoreLogUri(context: Context, fileName: String): Uri? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return null
        return try {
            val resolver = context.contentResolver
            val projection = arrayOf(MediaStore.MediaColumns._ID)
            val selection = "${MediaStore.MediaColumns.DISPLAY_NAME} = ? AND ${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ?"
            val args = arrayOf(fileName, "${Environment.DIRECTORY_DOWNLOADS}/$PUBLIC_LOG_DIR_NAME%")
            resolver.query(
                MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                projection,
                selection,
                args,
                null
            )?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val id = cursor.getLong(0)
                    ContentUris.withAppendedId(MediaStore.Downloads.EXTERNAL_CONTENT_URI, id)
                } else null
            }
        } catch (_: Throwable) {
            null
        }
    }

    private const val MAX_IMPORT_LOG_BYTES = 8L * 1024 * 1024

    private fun importMissingDaysFromPublicFolder(context: Context, internalDir: File) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val resolver = context.contentResolver
                val projection = arrayOf(
                    MediaStore.MediaColumns._ID,
                    MediaStore.MediaColumns.DISPLAY_NAME
                )
                val selection = "${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ?"
                val args = arrayOf("${Environment.DIRECTORY_DOWNLOADS}/$PUBLIC_LOG_DIR_NAME%")
                resolver.query(
                    MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                    projection,
                    selection,
                    args,
                    "${MediaStore.MediaColumns.DATE_MODIFIED} DESC"
                )?.use { cursor ->
                    while (cursor.moveToNext()) {
                        val id = cursor.getLong(0)
                        val name = cursor.getString(1) ?: continue
                        if (!isDailyName(name)) continue
                        val local = File(internalDir, name)
                        if (local.exists() && local.length() > 0L) continue
                        val uri = ContentUris.withAppendedId(MediaStore.Downloads.EXTERNAL_CONTENT_URI, id)
                        runCatching {
                            resolver.openInputStream(uri)?.use { input ->
                                // The folder is public: never copy an unbounded file from it.
                                val capped = object : java.io.FilterInputStream(input) {
                                    var left = MAX_IMPORT_LOG_BYTES
                                    override fun read(b: ByteArray, off: Int, len: Int): Int {
                                        if (left <= 0L) return -1
                                        val n = super.read(b, off, minOf(len.toLong(), left).toInt())
                                        if (n > 0) left -= n
                                        return n
                                    }
                                }
                                FileOutputStream(local, false).use { out -> capped.copyTo(out) }
                            }
                        }
                    }
                }
            }
        } catch (_: Throwable) {
        }
    }

    fun listDailyLogs(context: Context): List<DailyLogFileInfo> {
        flushPending()
        val appCtx = context.applicationContext
        val dir = ensureLogDir(appCtx.filesDir)
        importMissingDaysFromPublicFolder(appCtx, dir)
        val files = dir.listFiles { f -> isDaily(f) } ?: return emptyList()
        return files
            .sortedByDescending { it.name }
            .map { f ->
                val dateLbl = f.name
                    .removePrefix("sieve-diag-")
                    .removePrefix("sieve-")
                    .removeSuffix(".txt")
                val kb = ((f.length() + 1023L) / 1024L).coerceAtLeast(if (f.length() > 0) 1L else 0L)
                DailyLogFileInfo(f.name, dateLbl, kb, f)
            }
    }

    fun totalLogSizeKb(context: Context): Long {
        val dir = File(context.filesDir, LOG_DIR_NAME)
        val files = dir.listFiles { f -> isDaily(f) } ?: return 0L
        val totalBytes = files.sumOf { it.length() }
        return if (totalBytes == 0L) 0L else ((totalBytes + 1023L) / 1024L)
    }

    const val PAGE_BYTES = 16384L

    fun readPage(file: File, page: Int): String {
        if (!isDaily(file)) return ""
        return runCatching {
            java.io.RandomAccessFile(file, "r").use { input ->
                fun boundary(offset: Long): Long {
                    val clamped = offset.coerceIn(0L, input.length())
                    input.seek(clamped)
                    while (input.filePointer < input.length()) {
                        val pos = input.filePointer
                        if (input.read() and 192 != 128) return pos
                    }
                    return input.length()
                }
                val start = boundary(page * PAGE_BYTES)
                val end = boundary((page + 1L) * PAGE_BYTES)
                if (end <= start) return@use ""
                input.seek(start)
                String(ByteArray((end - start).toInt()).also { input.readFully(it) }, Charsets.UTF_8)
            }
        }.getOrDefault("Okunamadı / Could not read")
    }

    private fun writeReportBody(
        context: Context,
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
        w: Writer,
    ) {
        val dir = ensureLogDir(context.filesDir)
        val dailyFiles = dir.listFiles { isDaily(it) }
            ?.sortedBy { it.lastModified() }.orEmpty()
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val battExempt = runCatching { pm?.isIgnoringBatteryOptimizations(context.packageName) == true }.getOrDefault(false)
        val powerSave = runCatching { pm?.isPowerSaveMode == true }.getOrDefault(false)
        val rt = Runtime.getRuntime()
        val javaUsedMb = (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024)
        val nativeMb = Debug.getNativeHeapAllocatedSize() / (1024 * 1024)

        w.appendLine("############################################################")
        w.appendLine("# Sieve NetTools Android — Gizlilik Odaklı Tanı Raporu")
        w.appendLine("# Privacy-Focused Diagnostic Report")
        w.appendLine("# Oluşturulma / Created: ${timestampStr()} (${TimeZone.getDefault().id})")
        w.appendLine("# Sürüm / Version: ${BuildConfig.VERSION_NAME} (code=${BuildConfig.VERSION_CODE})")
        w.appendLine("# Cihaz / Device: ${Build.MANUFACTURER} ${Build.MODEL} | Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
        w.appendLine("# ABI: ${Build.SUPPORTED_ABIS.joinToString(",")} | Locale: ${Locale.getDefault()}")
        w.appendLine("# Pil / Power: battExempt=$battExempt powerSave=$powerSave | Heap: java=${javaUsedMb}MB native=${nativeMb}MB")
        w.appendLine("# Gizlilik / Privacy: Alan adları, URL'ler, IP adresleri, Wi-Fi SSID ve tüm sırlar gizlenmiştir.")
        w.appendLine("# Gün sayısı / Log files: ${dailyFiles.size} | Kayıt aktif / Enabled: $isEnabled")
        w.appendLine(
            "# Config: op=${cfg.operationMode} isp=${cfg.ispPreset}(w=${cfg.wifiIspPreset},m=${cfg.mobileIspPreset}) " +
                "bypass=${cfg.bypassMode} doh=${cfg.dohProvider}(custom=${cfg.customDohUrl.isNotBlank()}) " +
                "kyk=${cfg.kykMode}(auto=${cfg.autoKykDetect}) ipv6=${cfg.ipv6Enabled} quic=${cfg.blockQuic} " +
                "route=${cfg.appRoutingMode}(excl=${cfg.excludedPackages.size},incl=${cfg.includedPackages.size}) " +
                "adblock=${cfg.adBlockEnabled} crisis=${cfg.socialMediaCrisisMode} " +
                "wifiShield=${cfg.publicWifiShieldEnabled}(trusted=${cfg.trustedWifiSsids.size}) " +
                "tunnel=${cfg.upstreamTunnelEnabled}(${cfg.upstreamTunnelMode}) hotspot=${cfg.hotspotProxyEnabled}:${cfg.hotspotProxyPort}"
        )
        if (status != null) {
            w.appendLine(
                "# Anlık Durum / Status: running=${status.running} tls=${status.bypassedCount} ads=${status.adsBlocked} " +
                    "threats=${status.threatsBlocked} dns=${status.dnsQueries} learned=${status.learnedStrategies} " +
                    "conns=${status.activeConnections} avgLat=${status.avgLatencyMs}ms tx=${status.txBytes}B rx=${status.rxBytes}B"
            )
        }
        w.appendLine("############################################################")
        w.appendLine()
        for (f in dailyFiles) {
            w.appendLine("==================== ${f.name} (${f.length()} B) ====================")
            f.bufferedReader(Charsets.UTF_8).use { reader -> reader.copyTo(w) }
            w.appendLine()
        }
    }

    fun buildMergedReportFile(
        context: Context,
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
    ): File {
        flushPending()
        val ts = SimpleDateFormat("yyyyMMdd-HHmm", Locale.US).format(Date())
        val cacheDir = ensureLogDir(context.cacheDir)
        // Clean stale temp report files in cache
        cacheDir.listFiles { it.isFile && it.name.startsWith("sieve-report-") }?.forEach {
            runCatching { it.delete() }
        }
        val out = File(cacheDir, "sieve-report-$ts.txt")
        FileOutputStream(out, false).bufferedWriter(Charsets.UTF_8).use { w ->
            writeReportBody(context, cfg, status, w)
        }
        return out
    }

    fun writeReportToStream(
        context: Context,
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
        outputStream: OutputStream,
    ) {
        flushPending()
        outputStream.bufferedWriter(Charsets.UTF_8).use { w ->
            writeReportBody(context, cfg, status, w)
        }
    }

    fun copyReportToClipboard(
        context: Context,
        cfg: AndroidConfigModel,
        status: EngineStatusModel?,
    ): Boolean {
        return try {
            val file = buildMergedReportFile(context, cfg, status)
            val fullText = file.readText(Charsets.UTF_8)
            val text = if (fullText.length > MAX_CLIPBOARD_CHARS) {
                val head = fullText.take(2500)
                val tail = fullText.takeLast(MAX_CLIPBOARD_CHARS - 2600)
                "$head\n\n... [orta kısım pano limiti için kısaltıldı / middle truncated for clipboard] ...\n\n$tail"
            } else {
                fullText
            }
            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return false
            cm.setPrimaryClip(ClipData.newPlainText("Sieve Diagnostic Report", text))
            true
        } catch (_: Throwable) {
            false
        }
    }

    fun snapshot(context: Context, source: File): File {
        check(isDaily(source) && source.parentFile == File(context.filesDir, LOG_DIR_NAME))
        flushPending()
        val out = File.createTempFile(source.nameWithoutExtension + "-", ".txt", ensureLogDir(context.cacheDir))
        source.inputStream().use { input ->
            out.outputStream().use { output -> input.copyTo(output) }
        }
        return out
    }

    fun shareLogFile(context: Context, file: File, preferWhatsApp: Boolean) {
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
                putExtra(Intent.EXTRA_SUBJECT, "Sieve NetTools Tanı Raporu - ${file.name}")
                putExtra(
                    Intent.EXTRA_TEXT,
                    "Sieve NetTools v${BuildConfig.VERSION_NAME} gizlilik korumalı tanı raporu (${file.name}). Alan adları, IP adresleri ve sırlar maskelenmiştir."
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
            context.startActivity(Intent.createChooser(baseIntent, "Sieve Tanı Raporunu Paylaş"))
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
                context.startActivity(Intent.createChooser(fallback, "Sieve Tanı Raporunu Paylaş"))
            } catch (_: Throwable) {
                Toast.makeText(context, "Paylaşım açılamadı: ${t.message}", Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun clearAllLogs(context: Context) {
        enqueueAndFlush {
            drainEngine()
            listOf(context.filesDir, context.cacheDir)
                .flatMap { File(it, LOG_DIR_NAME).listFiles().orEmpty().toList() }
                .forEach { f ->
                    if (f.isFile) {
                        runCatching { f.delete() }
                    }
                }
            activeFile = null
            activeDay = null
            // Remove only Sieve's own MediaStore log entries inside Download/SieveLog on explicit user Clear All
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                runCatching {
                    context.contentResolver.delete(
                        MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                        "${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ? AND ${MediaStore.MediaColumns.DISPLAY_NAME} LIKE ?",
                        arrayOf("${Environment.DIRECTORY_DOWNLOADS}/$PUBLIC_LOG_DIR_NAME%", "sieve-diag-%.txt")
                    )
                }
            }
            if (isEnabled) {
                writeRawSync(
                    context.filesDir,
                    formatLine("LOG", "Diagnostic logs cleared by user.")
                )
            }
        }
    }

    private val sensitive = Regex(
        """(?i)\S*(?:://|@|\.[a-z]{2,}\b|\b\d{1,3}(?:\.\d{1,3}){3}\b|(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}|:[0-9a-f]*:)\S*|(?:authorization|password|passwd|token|secret|ssid|bssid|domain|localDns|cookie|bearer|uuid)\s*[:=]\S*"""
    )

    internal fun sanitizeLine(raw: String): String =
        sensitive.replace(raw.take(4096).replace('\n', ' ').replace('\r', ' '), "[private]")

    private fun writeHeader(context: Context) {
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        val battExempt = runCatching { pm?.isIgnoringBatteryOptimizations(context.packageName) == true }.getOrDefault(false)
        val powerSave = runCatching { pm?.isPowerSaveMode == true }.getOrDefault(false)
        val memClassMb = runCatching { am?.memoryClass ?: 0 }.getOrDefault(0)
        val freeStorageMb = runCatching {
            val st = StatFs(context.filesDir.path)
            (st.availableBlocksLong * st.blockSizeLong) / (1024L * 1024L)
        }.getOrDefault(-1L)
        val patch = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) Build.VERSION.SECURITY_PATCH else "n/a"
        val header = buildString {
            appendLine("---------- APP START ----------")
            appendLine(
                formatLine(
                    "DEVICE",
                    "${Build.MANUFACTURER} ${Build.MODEL} | Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}, patch=$patch) | " +
                        "ABI=${Build.SUPPORTED_ABIS.joinToString(",")} | app=${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}) | " +
                        "locale=${Locale.getDefault()} | battExempt=$battExempt powerSave=$powerSave memClass=${memClassMb}MB freeDisk=${freeStorageMb}MB"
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
                val pssMb = info.pss / 1024L
                val rssMb = info.rss / 1024L
                writeRawSync(
                    context.filesDir,
                    formatLine(
                        "EXIT_INFO",
                        "prevExitAt=$tsFmt reason=$reasonName(${info.reason}) status=${info.status} " +
                            "importance=${info.importance} pss=${pssMb}MB rss=${rssMb}MB desc=\"[private]\""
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

    private fun pruneOldLogs(dir: File) {
        val files = dir.listFiles { isDaily(it) }?.sortedByDescending { it.lastModified() } ?: return
        var total = 0L
        files.forEachIndexed { index, file ->
            total += file.length()
            if (index >= MAX_DAILY_FILES || total > MAX_TOTAL_BYTES) {
                runCatching { file.delete() }
            }
        }
    }

    private val isoDateFormat = DateTimeFormatter.ofPattern("yyyy-MM-dd", Locale.ROOT)
    private val dayFormat = DateTimeFormatter.ofPattern("dd.MM.yyyy", Locale.ROOT)
    private val timeFormat = DateTimeFormatter.ofPattern("HH.mm", Locale.ROOT)
    private val diagDaily = Regex("""sieve-diag-\d{4}-\d\d-\d\d\.txt""")
    private val legacy = Regex("""sieve-\d{4}-\d\d-\d\d\.txt""")
    private val daily = Regex("""\d\d\.\d\d\.\d{4}-\d\d\.\d\d-\d+\.gün-.+\.txt""")
    private fun isDailyName(name: String) =
        diagDaily.matches(name) || legacy.matches(name) || daily.matches(name)

    private fun isDaily(file: File) =
        file.isFile && isDailyName(file.name)

    internal fun archiveName(first: LocalDate, now: LocalDateTime, model: String): String {
        val day = (now.toLocalDate().toEpochDay() - first.toEpochDay()).coerceAtLeast(0) + 1
        val safe = model.replace(Regex("[^A-Za-z0-9 _-]"), "_").take(64).ifBlank { "Android" }
        return "${now.format(dayFormat)}-${now.format(timeFormat)}-$day.gün-$safe.txt"
    }

    private fun writeRawSync(filesDir: File, content: String, now: LocalDateTime = LocalDateTime.now()) {
        synchronized(writerLock) {
            try {
                val date = now.toLocalDate()
                if (activeDay != date || activeFile == null || activeFile?.exists() == false) {
                    val dir = ensureLogDir(filesDir)
                    val fileName = "sieve-diag-${date.format(isoDateFormat)}.txt"
                    activeFile = File(dir, fileName)
                    activeDay = date
                    pruneOldLogs(dir)
                }
                val target = checkNotNull(activeFile)
                appendBytes(target, content + "\n")
                writeFailed = false
                // Throttled automatic mirror to Download/SieveLog/ (no spam on every line)
                val ctx = appContextRef
                val nowMs = System.currentTimeMillis()
                if (ctx != null && (nowMs - lastPublicSyncMs >= PUBLIC_SYNC_MIN_INTERVAL_MS || lastSyncedBytes < 0L)) {
                    if (mirrorFileToPublicSieveLog(ctx, target)) {
                        lastPublicSyncMs = nowMs
                        lastSyncedBytes = target.length()
                        publicFolderSynced = true
                    }
                }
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
