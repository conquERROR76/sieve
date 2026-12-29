package com.sieve.android

import android.Manifest
import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.os.PersistableBundle
import android.os.PowerManager
import android.provider.Settings
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Public
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Timeline
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.net.toUri
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.sieve.android.core.AndroidConfigModel
import com.sieve.android.core.ApkDownloadResult
import com.sieve.android.core.CompactStatsModel
import com.sieve.android.core.DailyLogFileInfo
import com.sieve.android.core.DailyStatsStore
import com.sieve.android.core.DiagnoseResultModel
import com.sieve.android.core.EngineStatusModel
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.HealthScanModel
import com.sieve.android.core.InstallSource
import com.sieve.android.core.InstalledAppInfo
import com.sieve.android.core.MissingCdnCandidateModel
import com.sieve.android.core.ServicePackModel
import com.sieve.android.core.SieveNative
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.SieveStrings
import com.sieve.android.core.TunnelTestResultModel
import com.sieve.android.core.UpdateCheckResult
import com.sieve.android.core.UpdateChecker
import com.sieve.android.core.WifiSecurityAuditModel
import com.sieve.android.ui.AppsTab
import com.sieve.android.ui.DiagnosticLogsViewerDialog
import com.sieve.android.ui.DiagnosticMarkerDialog
import com.sieve.android.ui.HomeTab
import com.sieve.android.ui.LiveTab
import com.sieve.android.ui.OnboardingTourScreen
import com.sieve.android.ui.PacksTab
import com.sieve.android.ui.SettingsTab
import com.sieve.android.ui.SieveKalkanLogo
import com.sieve.android.ui.theme.SieveTheme
import com.sieve.android.vpn.SieveVpnService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean

private val ALLOWED_EXTERNAL_HOSTS = setOf(
    "github.com",
    "f-droid.org",
    "play.google.com",
    "appgallery.huawei.com",
    "galaxystore.samsung.com",
)

class MainActivity : ComponentActivity() {

    private var pendingStartAfterPermission = false
    private var pendingInstallApkFile: File? = null
    private var requestedTabState = mutableIntStateOf(-1)
    private var requestedScanNonce = mutableIntStateOf(0)
    private var detectedTrustedWifiState = mutableStateOf<String?>(null)
    private var detectedTrustedWifiNonce = mutableIntStateOf(0)
    private var importedBackupJsonState = mutableStateOf<String?>(null)
    private var importedBackupJsonNonce = mutableIntStateOf(0)

    private val exportConfigLauncher = registerForActivityResult(
        ActivityResultContracts.CreateDocument("application/json")
    ) { uri ->
        if (uri == null) return@registerForActivityResult
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        try {
            val json = SievePrefs.toBackupJson(SievePrefs.load(this), includeSecrets = false)
            contentResolver.openOutputStream(uri)?.use { out ->
                out.write(json.toByteArray(Charsets.UTF_8))
            }
            Toast.makeText(
                this,
                lang.pick(
                    "Ayarlar JSON dosyasına dışa aktarıldı (sırlar gizlendi).",
                    "Settings exported to JSON file (secrets redacted).",
                    "تم تصدير الإعدادات إلى ملف JSON (مع إخفاء الأسرار).",
                    "Настройки экспортированы в JSON-файл (секреты скрыты)."
                ),
                Toast.LENGTH_LONG
            ).show()
        } catch (_: Throwable) {
            Toast.makeText(
                this,
                lang.pick(
                    "JSON dosyası yazılamadı.",
                    "Could not write JSON file.",
                    "تعذرت كتابة ملف JSON.",
                    "Не удалось записать JSON-файл."
                ),
                Toast.LENGTH_SHORT
            ).show()
        }
    }

    private val exportDiagLogsLauncher = registerForActivityResult(
        ActivityResultContracts.CreateDocument("text/plain")
    ) { uri ->
        if (uri == null) return@registerForActivityResult
        val cfg = SievePrefs.load(this)
        val lang = SieveStrings.resolveLang(cfg.language)
        try {
            val st = if (SieveNative.ensureLoaded()) {
                runCatching { EngineStatusModel.fromJson(SieveNative.nativeGetStatusJson()) }.getOrNull()
            } else null
            contentResolver.openOutputStream(uri)?.use { out ->
                FieldTestLogger.writeReportToStream(this, cfg, st, out)
            }
            Toast.makeText(
                this,
                lang.pick(
                    "Gizlilik korumalı tanı raporu kaydedildi.",
                    "Privacy-safe diagnostic report saved.",
                    "تم حفظ تقرير التشخيص المحمي بالخصوصية.",
                    "Приватный отчет диагностики сохранен."
                ),
                Toast.LENGTH_LONG
            ).show()
        } catch (_: Throwable) {
            Toast.makeText(
                this,
                lang.pick(
                    "Tanı raporu kaydedilemedi.",
                    "Could not save diagnostic report.",
                    "تعذر حفظ تقرير التشخيص.",
                    "Не удалось сохранить отчет диагностики."
                ),
                Toast.LENGTH_SHORT
            ).show()
        }
    }

    private val importConfigLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri == null) return@registerForActivityResult
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        try {
            val raw = contentResolver.openInputStream(uri)?.use { input ->
                val bytes = input.readBytes()
                if (bytes.size > 512 * 1024) return@use null
                String(bytes, Charsets.UTF_8)
            }
            if (!raw.isNullOrBlank()) {
                importedBackupJsonState.value = raw
                importedBackupJsonNonce.intValue++
            } else {
                Toast.makeText(
                    this,
                    lang.pick(
                        "Geçersiz veya çok büyük JSON dosyası.",
                        "Invalid or oversized JSON file.",
                        "ملف JSON غير صالح أو كبير جداً.",
                        "Некорректный или слишком большой JSON-файл."
                    ),
                    Toast.LENGTH_SHORT
                ).show()
            }
        } catch (_: Throwable) {
            Toast.makeText(
                this,
                lang.pick(
                    "JSON dosyası okunamadı.",
                    "Could not read JSON file.",
                    "تعذرت قراءة ملف JSON.",
                    "Не удалось прочитать JSON-файл."
                ),
                Toast.LENGTH_SHORT
            ).show()
        }
    }

    private val locationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted ->
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        if (granted) {
            val ssid = SieveVpnService.detectCurrentWifiSsid(this)
            if (ssid != null) {
                detectedTrustedWifiState.value = ssid
                detectedTrustedWifiNonce.intValue++
            } else {
                Toast.makeText(
                    this,
                    lang.pick(
                        "Wi-Fi adı okunamadı. Konum açıksa tekrar dene veya elle yaz.",
                        "Could not read Wi-Fi name. Enable Location and retry or type manually.",
                        "تعذرت قراءة اسم الواي فاي. فعّل الموقع وحاول مجدداً أو اكتبه يدوياً.",
                        "Не удалось прочитать имя Wi-Fi. Включите геолокацию или введите вручную."
                    ),
                    Toast.LENGTH_LONG
                ).show()
            }
        } else {
            Toast.makeText(
                this,
                lang.pick(
                    "Wi-Fi adını otomatik okumak için konum izni gerekli. İstersen elle ekleyebilirsin.",
                    "Location permission is required to read Wi-Fi name automatically. You can still add it manually.",
                    "إذن الموقع مطلوب لقراءة اسم الواي فاي تلقائياً. يمكنك إضافته يدوياً.",
                    "Для автоопределения имени Wi-Fi нужно разрешение на геолокацию. Можно добавить вручную."
                ),
                Toast.LENGTH_LONG
            ).show()
        }
    }

    private val vpnPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        if (result.resultCode == RESULT_OK) {
            SieveVpnService.start(this)
        }
    }

    private val notifPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) {
        if (pendingStartAfterPermission) {
            pendingStartAfterPermission = false
            requestVpnConsentAndStart()
        }
    }

    private val installPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) {
        val pending = pendingInstallApkFile
        if (pending != null && pending.exists()) {
            if (packageManager.canRequestPackageInstalls()) {
                pendingInstallApkFile = null
                launchApkInstaller(pending)
            } else {
                val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
                Toast.makeText(
                    this,
                    lang.pick(
                        "APK kurulumu için bu uygulamaya yükleme izni vermen gerekiyor.",
                        "Please allow this app to install packages to apply the update.",
                        "يرجى السماح لهذا التطبيق بتثبيت الحزم لتطبيق التحديث.",
                        "Разрешите этому приложению установку пакетов для обновления."
                    ),
                    Toast.LENGTH_LONG
                ).show()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        )

        // Only process launch actions on fresh creation (prevents rotation re-triggering VPN start/scan)
        var initialTab = 0
        var autoScan = false
        if (savedInstanceState == null) {
            handleLaunchIntent(intent)?.let { (tab, scan) ->
                initialTab = tab
                autoScan = scan
            }
        }

        setContent {
            SieveRootApp(
                context = this,
                initialTab = initialTab,
                autoRunHealthScan = autoScan,
                requestedTab = requestedTabState.intValue,
                requestedScanNonce = requestedScanNonce.intValue,
                onConsumeRequestedTab = { requestedTabState.intValue = -1 },
                onToggleVpn = {
                    if (SieveVpnService.isRunning) {
                        SieveVpnService.stop(this)
                    } else {
                        startVpnWithPermissions()
                    }
                },
                onRequestBatteryWhitelist = { requestIgnoreBatteryOptimizations() },
                onOpenAlwaysOnVpnSettings = { openAlwaysOnVpnSettings() },
                detectedTrustedWifi = detectedTrustedWifiState.value,
                detectedTrustedWifiNonce = detectedTrustedWifiNonce.intValue,
                onRequestAddCurrentWifi = { requestCurrentWifiSsidForTrustedList() },
                onExportConfigFile = { exportConfigLauncher.launch("sieve-backup.json") },
                onImportConfigFile = { importConfigLauncher.launch(arrayOf("application/json", "text/plain", "*/*")) },
                onSaveDiagReportFile = {
                    val ts = java.text.SimpleDateFormat("yyyyMMdd-HHmm", java.util.Locale.US).format(java.util.Date())
                    exportDiagLogsLauncher.launch("sieve-diagnostic-$ts.txt")
                },
                importedBackupJson = importedBackupJsonState.value,
                importedBackupJsonNonce = importedBackupJsonNonce.intValue,
                onInstallApkFile = { file -> installApkFile(file) },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleLaunchIntent(intent)?.let { (tab, scan) ->
            if (tab >= 0) requestedTabState.intValue = tab
            if (scan) requestedScanNonce.intValue++
        }
    }

    /**
     * External intents NEVER silently stop an already-active VPN (prevents third-party DoS/kill).
     */
    private fun handleLaunchIntent(intent: Intent?): Pair<Int, Boolean>? {
        val act = intent?.action
        val autoStart = intent?.getBooleanExtra("auto_start_vpn", false) == true
        return when {
            autoStart || act == "com.sieve.android.SHORTCUT_TOGGLE" -> {
                if (!SieveVpnService.isRunning) {
                    startVpnWithPermissions()
                }
                0 to false
            }
            act == "com.sieve.android.SHORTCUT_SCAN" -> 3 to true
            act == UpdateChecker.ACTION_OPEN_UPDATE -> 4 to false
            else -> null
        }
    }

    private fun startVpnWithPermissions() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                pendingStartAfterPermission = true
                notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                return
            }
        }
        requestVpnConsentAndStart()
    }

    private fun requestVpnConsentAndStart() {
        val intent = VpnService.prepare(this)
        if (intent != null) {
            vpnPermissionLauncher.launch(intent)
        } else {
            SieveVpnService.start(this)
        }
    }

    private fun requestCurrentWifiSsidForTrustedList() {
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        val fineGranted = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.ACCESS_FINE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED
        if (fineGranted) {
            val ssid = SieveVpnService.detectCurrentWifiSsid(this)
            if (ssid != null) {
                detectedTrustedWifiState.value = ssid
                detectedTrustedWifiNonce.intValue++
            } else {
                Toast.makeText(
                    this,
                    lang.pick(
                        "Wi-Fi adı okunamadı. Wi-Fi ve Konum açık değilse elle ekleyebilirsin.",
                        "Could not read Wi-Fi name. Turn on Wi-Fi and Location or add it manually.",
                        "تعذرت قراءة اسم الواي فاي. شغّل الواي فاي والموقع أو أضفه يدوياً.",
                        "Не удалось прочитать имя Wi-Fi. Включите Wi-Fi и геолокацию или добавьте вручную."
                    ),
                    Toast.LENGTH_LONG
                ).show()
            }
        } else {
            locationPermissionLauncher.launch(Manifest.permission.ACCESS_FINE_LOCATION)
        }
    }

    private fun openAlwaysOnVpnSettings() {
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        try {
            startActivity(Intent(Settings.ACTION_VPN_SETTINGS))
        } catch (_: Throwable) {
            Toast.makeText(
                this,
                lang.pick("VPN ayarları açılamadı.", "Could not open VPN settings.", "تعذر فتح إعدادات VPN.", "Не удалось открыть настройки VPN."),
                Toast.LENGTH_SHORT
            ).show()
        }
    }

    @SuppressLint("BatteryLife")
    private fun requestIgnoreBatteryOptimizations() {
        try {
            val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                data = "package:$packageName".toUri()
            }
            startActivity(intent)
        } catch (_: Throwable) {
            try {
                startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
            } catch (_: Throwable) {
            }
        }
    }

    private fun installApkFile(apkFile: File) {
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        if (!apkFile.exists()) {
            Toast.makeText(
                this,
                lang.pick(
                    "İndirilen APK dosyası bulunamadı.",
                    "Downloaded APK file not found.",
                    "لم يتم العثور على ملف APK الذي تم تنزيله.",
                    "Скачанный файл APK не найден."
                ),
                Toast.LENGTH_SHORT
            ).show()
            return
        }
        if (!packageManager.canRequestPackageInstalls()) {
            pendingInstallApkFile = apkFile
            Toast.makeText(
                this,
                lang.pick(
                    "Kurulum iznini aç — geri döndüğünde güncelleme otomatik başlayacak.",
                    "Enable install permission — update will launch automatically when you return.",
                    "فعّل إذن التثبيت — سيبدأ التحديث تلقائياً عند العودة.",
                    "Включите разрешение на установку — обновление запустится автоматически после возврата."
                ),
                Toast.LENGTH_LONG
            ).show()
            try {
                val intent = Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    "package:$packageName".toUri()
                )
                installPermissionLauncher.launch(intent)
            } catch (_: Throwable) {
                launchApkInstaller(apkFile)
            }
            return
        }
        launchApkInstaller(apkFile)
    }

    private fun launchApkInstaller(apkFile: File) {
        val lang = SieveStrings.resolveLang(SievePrefs.load(this).language)
        try {
            val intent = UpdateChecker.buildInstallApkIntent(this, apkFile)
            startActivity(intent)
        } catch (_: Throwable) {
            Toast.makeText(
                this,
                lang.pick(
                    "APK yükleyici açılamadı.",
                    "Could not open APK installer.",
                    "تعذر فتح مثبّت APK.",
                    "Не удалось открыть установщик APK."
                ),
                Toast.LENGTH_LONG
            ).show()
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SieveRootApp(
    context: Context,
    initialTab: Int = 0,
    autoRunHealthScan: Boolean = false,
    requestedTab: Int = -1,
    requestedScanNonce: Int = 0,
    onConsumeRequestedTab: () -> Unit,
    onToggleVpn: () -> Unit,
    onRequestBatteryWhitelist: () -> Unit,
    onOpenAlwaysOnVpnSettings: () -> Unit,
    detectedTrustedWifi: String? = null,
    detectedTrustedWifiNonce: Int = 0,
    onRequestAddCurrentWifi: () -> Unit = {},
    onExportConfigFile: () -> Unit = {},
    onImportConfigFile: () -> Unit = {},
    onSaveDiagReportFile: () -> Unit = {},
    importedBackupJson: String? = null,
    importedBackupJsonNonce: Int = 0,
    onInstallApkFile: (File) -> Unit = {},
) {
    val scope = rememberCoroutineScope()
    val lifecycleOwner = LocalLifecycleOwner.current
    var selectedTab by remember { mutableIntStateOf(initialTab) }
    var packs by remember { mutableStateOf<List<ServicePackModel>>(emptyList()) }
    var config by remember { mutableStateOf(AndroidConfigModel()) }
    val strings = remember(config.language) { SieveStrings.resolve(config.language) }
    var status by remember { mutableStateOf(EngineStatusModel(running = SieveVpnService.isRunning)) }
    var dailyStats by remember { mutableStateOf<List<com.sieve.android.core.DailyStatPoint>>(emptyList()) }
    var installedApps by remember { mutableStateOf<List<InstalledAppInfo>>(emptyList()) }
    var healthScan by remember { mutableStateOf<HealthScanModel?>(null) }
    var isScanning by remember { mutableStateOf(false) }
    var testResult by remember { mutableStateOf<DiagnoseResultModel?>(null) }
    var isTestingDomain by remember { mutableStateOf(false) }
    var missingCdns by remember { mutableStateOf<List<MissingCdnCandidateModel>>(emptyList()) }
    var isScanningCdns by remember { mutableStateOf(false) }
    var hasScannedCdns by remember { mutableStateOf(false) }
    var learnedStrategies by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var isLoadingStrategies by remember { mutableStateOf(false) }
    var isBatteryOptimized by remember { mutableStateOf(false) }
    var localLanIp by remember { mutableStateOf("") }
    var installSource by remember { mutableStateOf(InstallSource.GITHUB_OR_DIRECT) }
    var currentVersion by remember { mutableStateOf("1.0.0") }
    var updateResult by remember { mutableStateOf<UpdateCheckResult?>(null) }
    var isCheckingUpdate by remember { mutableStateOf(false) }
    var isDownloadingUpdate by remember { mutableStateOf(false) }
    var updateDownloadBytes by remember { androidx.compose.runtime.mutableLongStateOf(0L) }
    var updateTotalBytes by remember { androidx.compose.runtime.mutableLongStateOf(0L) }
    var downloadedApkFile by remember { mutableStateOf<File?>(null) }
    var updateDownloadError by remember { mutableStateOf<String?>(null) }
    var updateDownloadCancelFlag by remember { mutableStateOf<AtomicBoolean?>(null) }
    var updateDownloadJob by remember { mutableStateOf<Job?>(null) }
    var wifiAudit by remember { mutableStateOf(SieveVpnService.latestWifiAudit) }
    var isAuditingWifi by remember { mutableStateOf(false) }
    var tunnelTestResult by remember { mutableStateOf<TunnelTestResultModel?>(null) }
    var isTestingTunnel by remember { mutableStateOf(false) }
    var initialLoadDone by remember { mutableStateOf(false) }
    var pendingConfigPushJob by remember { mutableStateOf<Job?>(null) }

    var onboardingCompleted by remember { mutableStateOf(true) }
    var liveWifiSsid by remember { mutableStateOf(SieveVpnService.currentWifiSsid) }
    var liveWifiTrusted by remember { mutableStateOf(SieveVpnService.isCurrentWifiTrusted) }
    var liveAutoBanking by remember { mutableStateOf(SieveVpnService.autoBankingShieldActive) }
    var liveAutoEduroam by remember { mutableStateOf(SieveVpnService.autoEduroamActive) }
    var liveAutoKyk by remember { mutableStateOf(SieveVpnService.autoKykActive) }
    var liveDownloadBps by remember { androidx.compose.runtime.mutableLongStateOf(SieveVpnService.liveDownloadBps) }
    var liveUploadBps by remember { androidx.compose.runtime.mutableLongStateOf(SieveVpnService.liveUploadBps) }
    var isWifiClientConnected by remember { mutableStateOf(SieveVpnService.isWifiClientConnected) }
    var connectedSinceMs by remember { androidx.compose.runtime.mutableLongStateOf(SieveVpnService.connectedSinceMs) }
    var showDiagMarkerDialog by remember { mutableStateOf(false) }
    var showDiagLogsDialog by remember { mutableStateOf(false) }
    var diagLogFiles by remember { mutableStateOf<List<DailyLogFileInfo>>(emptyList()) }
    var selectedDiagLogFile by remember { mutableStateOf<DailyLogFileInfo?>(null) }
    var diagLogSizeKb by remember { androidx.compose.runtime.mutableLongStateOf(0L) }
    var diagLogFileCount by remember { mutableIntStateOf(0) }

    val refreshDiagLogMeta: () -> Unit = {
        scope.launch {
            val (files, sizeKb) = withContext(Dispatchers.IO) {
                FieldTestLogger.syncPublicLogsNow(context)
                val f = FieldTestLogger.listDailyLogs(context)
                f to FieldTestLogger.totalLogSizeKb(context)
            }
            diagLogFiles = files
            diagLogFileCount = files.size
            diagLogSizeKb = sizeKb
            if (selectedDiagLogFile == null || files.none { it.fileName == selectedDiagLogFile?.fileName }) {
                selectedDiagLogFile = files.firstOrNull()
            }
        }
    }

    LaunchedEffect(selectedTab) {
        if (selectedTab == 3 || selectedTab == 4) {
            refreshDiagLogMeta()
        }
    }

    // Adapt system bars to Light vs Dark themes
    LaunchedEffect(config.themeMode) {
        val act = context as? ComponentActivity ?: return@LaunchedEffect
        val style = if (config.themeMode == "light") {
            SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
        } else {
            SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        }
        act.enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
    }

    LaunchedEffect(requestedTab) {
        if (requestedTab in 0..4) {
            selectedTab = requestedTab
            onConsumeRequestedTab()
        }
    }

    // Offload all native init, Keystore prefs load, package queries & stats disk I/O off the main thread
    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) {
            val loadedSource = UpdateChecker.detectInstallSource(context)
            val loadedVersion = UpdateChecker.currentVersionName(context)
            val batt = checkBatteryOptimized(context)
            val lan = SieveVpnService.detectLocalLanIpv4(context)

            val initialized = SieveNative.ensureInitialized(context.filesDir.absolutePath)
            val parsedPacks = if (initialized) {
                ServicePackModel.listFromJson(SieveNative.nativeGetDefaultPacksJson())
            } else {
                emptyList()
            }
            val defaultIds = parsedPacks.filter { it.enabledByDefault }.map { it.id }
            val loadedCfg = SievePrefs.load(context, defaultIds)
            val isOnboarded = SievePrefs.isOnboardingCompleted(context)
            val initLang = SieveStrings.resolveLang(loadedCfg.language)
            val initialDays = DailyStatsStore.loadLast7Days(context, initLang)

            withContext(Dispatchers.Main) {
                installSource = loadedSource
                currentVersion = loadedVersion
                isBatteryOptimized = batt
                localLanIp = lan
                packs = parsedPacks
                config = loadedCfg
                onboardingCompleted = isOnboarded
                dailyStats = initialDays
                initialLoadDone = true
            }

            // Background GitHub update notification check (throttled to once every 6 hours)
            val bgUpdate = UpdateChecker.checkForUpdateAndNotifyIfNeeded(context, lang = initLang)
            if (bgUpdate != null) {
                withContext(Dispatchers.Main) {
                    updateResult = bgUpdate
                }
            }

            val apps = loadInstalledApps(context)
            withContext(Dispatchers.Main) {
                installedApps = apps
            }
        }
    }

    // Lifecycle-aware polling: stops completely in background, uses lightweight compact stats outside Live tab
    LaunchedEffect(lifecycleOwner, strings.lang, selectedTab, initialLoadDone) {
        if (!initialLoadDone) return@LaunchedEffect
        lifecycleOwner.lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            var lastDailyBypassed = -1L
            var lastDailyAds = -1L
            var lastDailyLang: com.sieve.android.core.AppLang? = null
            var lastRunning = status.running
            var tickCount = 0

            while (true) {
                val wantFull = selectedTab == 3 || tickCount == 0
                val wantLan = selectedTab == 4 && (tickCount == 0 || tickCount % 3 == 0)
                val wantBatt = tickCount == 0 || tickCount % 6 == 0
                val curLang = strings.lang

                val poll = withContext(Dispatchers.IO) {
                    val nativeReady = SieveNative.ensureInitialized(context.filesDir.absolutePath)
                    val fullStatus: EngineStatusModel?
                    val compactStats: CompactStatsModel?
                    if (nativeReady && wantFull) {
                        fullStatus = EngineStatusModel.fromJson(SieveNative.nativeGetStatusJson())
                        compactStats = null
                    } else if (nativeReady) {
                        compactStats = CompactStatsModel.fromJson(SieveNative.nativeGetCompactStatsJson())
                        fullStatus = null
                    } else {
                        fullStatus = null
                        compactStats = null
                    }

                    val effRunning = (fullStatus?.running ?: compactStats?.running ?: false) || SieveVpnService.isRunning
                    val effBypassed = fullStatus?.bypassedCount ?: compactStats?.bypassedCount ?: 0L
                    val effAds = fullStatus?.adsBlocked ?: compactStats?.adsBlocked ?: 0L

                    val updatedDays = if (lastDailyBypassed != effBypassed || lastDailyAds != effAds || lastDailyLang != curLang) {
                        DailyStatsStore.recordTotals(context, effBypassed, effAds)
                        DailyStatsStore.loadLast7Days(context, curLang)
                    } else {
                        null
                    }
                    val batt = if (wantBatt) checkBatteryOptimized(context) else null
                    val lan = if (wantLan) SieveVpnService.detectLocalLanIpv4(context) else null
                    val bgAudit = SieveVpnService.latestWifiAudit

                    arrayOf(fullStatus, compactStats, effRunning, effBypassed, effAds, updatedDays, batt, lan, bgAudit)
                }

                val fullStatus = poll[0] as EngineStatusModel?
                val compactStats = poll[1] as CompactStatsModel?
                val effRunning = poll[2] as Boolean
                val effBypassed = poll[3] as Long
                val effAds = poll[4] as Long
                @Suppress("UNCHECKED_CAST")
                val updatedDays = poll[5] as List<com.sieve.android.core.DailyStatPoint>?
                val batt = poll[6] as Boolean?
                val lan = poll[7] as String?
                val bgAudit = poll[8] as WifiSecurityAuditModel?

                if (fullStatus != null) {
                    val merged = fullStatus.copy(running = effRunning)
                    if (merged != status) status = merged
                } else if (compactStats != null) {
                    val merged = status.copy(
                        running = effRunning,
                        bypassedCount = compactStats.bypassedCount,
                        adsBlocked = compactStats.adsBlocked,
                        threatsBlocked = compactStats.threatsBlocked,
                        txBytes = compactStats.txBytes,
                        rxBytes = compactStats.rxBytes,
                        avgLatencyMs = compactStats.avgLatencyMs,
                    )
                    if (merged != status) status = merged
                } else if (status.running != effRunning) {
                    status = status.copy(running = effRunning)
                }

                if (updatedDays != null) {
                    lastDailyBypassed = effBypassed
                    lastDailyAds = effAds
                    lastDailyLang = curLang
                    if (updatedDays != dailyStats) dailyStats = updatedDays
                }
                if (batt != null && batt != isBatteryOptimized) {
                    isBatteryOptimized = batt
                }
                if (lan != null && lan != localLanIp) {
                    localLanIp = lan
                }
                if (bgAudit != null && bgAudit != wifiAudit) {
                    wifiAudit = bgAudit
                }
                if (liveWifiSsid != SieveVpnService.currentWifiSsid) liveWifiSsid = SieveVpnService.currentWifiSsid
                if (liveWifiTrusted != SieveVpnService.isCurrentWifiTrusted) liveWifiTrusted = SieveVpnService.isCurrentWifiTrusted
                if (liveAutoBanking != SieveVpnService.autoBankingShieldActive) liveAutoBanking = SieveVpnService.autoBankingShieldActive
                if (liveAutoEduroam != SieveVpnService.autoEduroamActive) liveAutoEduroam = SieveVpnService.autoEduroamActive
                if (liveAutoKyk != SieveVpnService.autoKykActive) liveAutoKyk = SieveVpnService.autoKykActive
                if (liveDownloadBps != SieveVpnService.liveDownloadBps) liveDownloadBps = SieveVpnService.liveDownloadBps
                if (liveUploadBps != SieveVpnService.liveUploadBps) liveUploadBps = SieveVpnService.liveUploadBps
                if (isWifiClientConnected != SieveVpnService.isWifiClientConnected) isWifiClientConnected = SieveVpnService.isWifiClientConnected
                if (connectedSinceMs != SieveVpnService.connectedSinceMs) connectedSinceMs = SieveVpnService.connectedSinceMs

                lastRunning = effRunning
                tickCount++
                delay(if (lastRunning) 1500L else 2000L)
            }
        }
    }

    val runScanAction: () -> Unit = {
        if (!isScanning) {
            isScanning = true
            scope.launch {
                val res = withContext(Dispatchers.IO) {
                    if (SieveNative.ensureLoaded()) {
                        HealthScanModel.fromJson(SieveNative.nativeRunHealthScanJson())
                    } else {
                        HealthScanModel(
                            strategyDetail = strings.pick(
                                "Rust çekirdeği yüklü değil.",
                                "Rust core is not loaded.",
                                "نواة Rust غير محمّلة.",
                                "Ядро Rust не загружено."
                            )
                        )
                    }
                }
                healthScan = res
                FieldTestLogger.logHealthScan(res)
                isScanning = false
            }
        }
    }

    LaunchedEffect(autoRunHealthScan, requestedScanNonce) {
        if (autoRunHealthScan || requestedScanNonce > 0) {
            runScanAction()
        }
    }

    val applyConfig: (AndroidConfigModel) -> Unit = { updated ->
        config = updated
        // Save immediately, debounce VPN/Rust config push by 250ms to prevent rapid toggle spam
        pendingConfigPushJob?.cancel()
        pendingConfigPushJob = scope.launch(Dispatchers.IO) {
            SievePrefs.save(context, updated)
            delay(250L)
            if (SieveVpnService.isRunning) {
                SieveVpnService.notifyConfigUpdated(context)
            } else if (SieveNative.ensureLoaded()) {
                SieveNative.nativeUpdateConfig(updated.toRustJson())
            }
        }
    }

    val applyConfigAndRebuildTun: (AndroidConfigModel) -> Unit = { updated ->
        config = updated
        pendingConfigPushJob?.cancel()
        scope.launch(Dispatchers.IO) {
            SievePrefs.save(context, updated)
            if (SieveVpnService.isRunning) {
                SieveVpnService.rebuildTunnel(context)
            } else if (SieveNative.ensureLoaded()) {
                SieveNative.nativeUpdateConfig(updated.toRustJson())
            }
        }
    }

    LaunchedEffect(importedBackupJsonNonce) {
        val raw = importedBackupJson
        if (importedBackupJsonNonce > 0 && !raw.isNullOrBlank()) {
            val parsed = SievePrefs.fromBackupJson(raw)
            if (parsed != null) {
                applyConfigAndRebuildTun(parsed)
                Toast.makeText(
                    context,
                    strings.pick(
                        "Ayarlar JSON dosyasından geri yüklendi.",
                        "Settings restored from JSON file.",
                        "تمت استعادة الإعدادات من ملف JSON.",
                        "Настройки восстановлены из JSON-файла."
                    ),
                    Toast.LENGTH_SHORT
                ).show()
            } else {
                Toast.makeText(
                    context,
                    strings.pick(
                        "Geçersiz Sieve JSON yedeği.",
                        "Invalid Sieve JSON backup.",
                        "نسخة Sieve JSON الاحتياطية غير صالحة.",
                        "Некорректная резервная копия Sieve JSON."
                    ),
                    Toast.LENGTH_SHORT
                ).show()
            }
        }
    }

    LaunchedEffect(detectedTrustedWifiNonce) {
        val ssid = detectedTrustedWifi
        if (detectedTrustedWifiNonce > 0 && !ssid.isNullOrBlank()) {
            val clean = SievePrefs.sanitizeSsid(ssid)
            if (clean != null) {
                val next = SievePrefs.sanitizeSsidList(config.trustedWifiSsids + clean)
                applyConfig(config.copy(trustedWifiSsids = next))
                Toast.makeText(
                    context,
                    strings.pick(
                        "Güvenli Wi-Fi eklendi: $clean",
                        strings.lang.formatText("Trusted Wi-Fi added: @0", "$clean"),
                        "تمت إضافة واي فاي موثوق: $clean",
                        "Добавлен доверенный Wi-Fi: $clean"
                    ),
                    Toast.LENGTH_SHORT
                ).show()
            }
        }
    }

    val loadLearnedStrategies: () -> Unit = {
        if (!isLoadingStrategies) {
            isLoadingStrategies = true
            scope.launch {
                val parsed = withContext(Dispatchers.IO) {
                    if (SieveNative.ensureLoaded()) {
                        parseStrategiesJson(SieveNative.nativeGetStrategiesJson())
                    } else {
                        emptyMap()
                    }
                }
                learnedStrategies = parsed
                isLoadingStrategies = false
            }
        }
    }

    SieveTheme(themeMode = config.themeMode) {
        CompositionLocalProvider(
            LocalLayoutDirection provides if (strings.isRtl) LayoutDirection.Rtl else LayoutDirection.Ltr
        ) {
        if (initialLoadDone && !onboardingCompleted) {
            OnboardingTourScreen(
                lang = strings.lang,
                currentLanguagePref = config.language,
                onSelectLanguage = { langPref ->
                    applyConfig(config.copy(language = langPref))
                },
                onFinish = {
                    onboardingCompleted = true
                    scope.launch(Dispatchers.IO) {
                        SievePrefs.setOnboardingCompleted(context, true)
                    }
                }
            )
            return@CompositionLocalProvider
        }

        Scaffold(
            topBar = {
                CenterAlignedTopAppBar(
                    actions = { if (selectedTab == 0) com.sieve.android.ui.GlossaryButton(strings.lang) },
                    title = {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            SieveKalkanLogo(
                                modifier = Modifier.size(26.dp),
                                active = status.running
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(
                                text = "Sieve",
                                fontWeight = FontWeight.Bold
                            )
                            Spacer(Modifier.width(6.dp))
                            Surface(
                                color = MaterialTheme.colorScheme.surfaceVariant,
                                shape = RoundedCornerShape(6.dp)
                            ) {
                                Text(
                                    text = "v$currentVersion",
                                    fontSize = 10.sp,
                                    color = MaterialTheme.colorScheme.primary,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                                )
                            }
                        }
                    },
                    colors = TopAppBarDefaults.topAppBarColors(
                        containerColor = MaterialTheme.colorScheme.background
                    )
                )
            },
            bottomBar = {
                NavigationBar(
                    containerColor = MaterialTheme.colorScheme.surface
                ) {
                    NavigationBarItem(
                        selected = selectedTab == 0,
                        onClick = { selectedTab = 0 },
                        icon = { Icon(Icons.Rounded.Shield, contentDescription = strings.tabHome) },
                        label = { Text(strings.tabHome, fontSize = 10.sp, maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                    )
                    NavigationBarItem(
                        selected = selectedTab == 1,
                        onClick = { selectedTab = 1 },
                        icon = { Icon(Icons.Rounded.Public, contentDescription = strings.tabPacks) },
                        label = { Text(strings.tabPacks, fontSize = 10.sp, maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                    )
                    NavigationBarItem(
                        selected = selectedTab == 2,
                        onClick = { selectedTab = 2 },
                        icon = { Icon(Icons.Rounded.Apps, contentDescription = strings.tabApps) },
                        label = { Text(strings.tabApps, fontSize = 10.sp, maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                    )
                    NavigationBarItem(
                        selected = selectedTab == 3,
                        onClick = { selectedTab = 3 },
                        icon = { Icon(Icons.Rounded.Timeline, contentDescription = strings.tabLive) },
                        label = { Text(strings.tabLive, fontSize = 10.sp, maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                    )
                    NavigationBarItem(
                        selected = selectedTab == 4,
                        onClick = { selectedTab = 4 },
                        icon = { Icon(Icons.Rounded.Settings, contentDescription = strings.tabSettings) },
                        label = { Text(strings.tabSettings, fontSize = 10.sp, maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                    )
                }
            }
        ) { innerPadding ->
            Box(modifier = Modifier.padding(innerPadding)) {
                when (selectedTab) {
                    0 -> HomeTab(
                        gameTools = { com.sieve.android.ui.GameTools(strings.lang) },
                        status = status,
                        config = config,
                        strings = strings,
                        dailyStats = dailyStats,
                        transportLabel = SieveVpnService.activeTransportLabel,
                        autoKykActive = SieveVpnService.autoKykActive,
                        isBatteryOptimized = isBatteryOptimized,
                        wifiAudit = wifiAudit,
                        isAuditingWifi = isAuditingWifi,
                        onToggleVpn = onToggleVpn,
                        onUpdateConfig = applyConfig,
                        onUpdateConfigAndRebuildTun = applyConfigAndRebuildTun,
                        onRequestBatteryWhitelist = onRequestBatteryWhitelist,
                        onAuditWifiSecurity = {
                            if (isAuditingWifi) return@HomeTab
                            isAuditingWifi = true
                            scope.launch {
                                val res = withContext(Dispatchers.IO) {
                                    if (SieveNative.ensureLoaded()) {
                                        WifiSecurityAuditModel.fromJson(SieveNative.nativeAuditWifiSecurityJson())
                                    } else {
                                        WifiSecurityAuditModel(
                                            summary = strings.pick(
                                                "Rust çekirdeği yüklü değil.",
                                                "Rust core is not loaded.",
                                                "نواة Rust غير محمّلة.",
                                                "Ядро Rust не загружено."
                                            )
                                        )
                                    }
                                }
                                wifiAudit = res
                                FieldTestLogger.logWifiAudit(res)
                                isAuditingWifi = false
                            }
                        },
                        autoKykActiveOverride = liveAutoKyk,
                        autoEduroamActive = liveAutoEduroam,
                        autoBankingShieldActive = liveAutoBanking,
                        currentWifiSsid = liveWifiSsid,
                        isCurrentWifiTrusted = liveWifiTrusted,
                        liveDownloadBps = liveDownloadBps,
                        liveUploadBps = liveUploadBps,
                        connectedSinceMs = connectedSinceMs,
                        onApplyCustomDns = { dnsUrl ->
                            if (SievePrefs.isValidCustomDohUrl(dnsUrl)) {
                                applyConfig(config.copy(dohProvider = "custom", customDohUrl = dnsUrl))
                            }
                        },
                    )
                    1 -> PacksTab(
                        packs = packs,
                        config = config,
                        strings = strings,
                        onUpdateConfig = applyConfig
                    )
                    2 -> AppsTab(
                        apps = installedApps,
                        strings = strings,
                        appRoutingMode = config.appRoutingMode,
                        excludedPackages = config.excludedPackages,
                        includedPackages = config.includedPackages,
                        onChangeRoutingMode = { mode ->
                            applyConfigAndRebuildTun(config.copy(appRoutingMode = mode))
                        },
                        onTogglePackage = { pkg, checked ->
                            val updated = if (config.appRoutingMode == "include_only") {
                                val next = if (checked) (config.includedPackages + pkg).distinct() else config.includedPackages - pkg
                                config.copy(includedPackages = next)
                            } else {
                                val next = if (checked) (config.excludedPackages + pkg).distinct() else config.excludedPackages - pkg
                                config.copy(excludedPackages = next)
                            }
                            applyConfigAndRebuildTun(updated)
                        }
                    )
                    3 -> LiveTab(
                        status = status,
                        strings = strings,
                        healthScan = healthScan,
                        isScanning = isScanning,
                        testResult = testResult,
                        isTestingDomain = isTestingDomain,
                        customDomains = config.customDomains,
                        missingCdns = missingCdns,
                        isScanningCdns = isScanningCdns,
                        hasScannedCdns = hasScannedCdns,
                        learnedStrategies = learnedStrategies,
                        isLoadingStrategies = isLoadingStrategies,
                        onRunHealthScan = runScanAction,
                        onScanMissingCdns = {
                            if (isScanningCdns) return@LiveTab
                            isScanningCdns = true
                            scope.launch {
                                val found = withContext(Dispatchers.IO) {
                                    if (SieveNative.ensureLoaded()) {
                                        MissingCdnCandidateModel.listFromJson(SieveNative.nativeScanMissingCdnsJson(30))
                                    } else {
                                        emptyList()
                                    }
                                }
                                missingCdns = found
                                hasScannedCdns = true
                                isScanningCdns = false
                            }
                        },
                        onLoadLearnedStrategies = loadLearnedStrategies,
                        onResetStrategy = { domain ->
                            scope.launch {
                                withContext(Dispatchers.IO) {
                                    if (SieveNative.ensureLoaded()) {
                                        SieveNative.nativeResetStrategy(domain)
                                    }
                                }
                                learnedStrategies = learnedStrategies - domain
                                Toast.makeText(
                                    context,
                                    strings.pick(
                                        "$domain stratejisi sıfırlandı",
                                        strings.lang.formatText("Strategy reset for @0", "$domain"),
                                        "تمت إعادة تعيين استراتيجية $domain",
                                        "Стратегия для $domain сброшена"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onResetAllStrategies = {
                            scope.launch {
                                withContext(Dispatchers.IO) {
                                    if (SieveNative.ensureLoaded()) {
                                        SieveNative.nativeResetAllStrategies()
                                    }
                                }
                                learnedStrategies = emptyMap()
                                Toast.makeText(
                                    context,
                                    strings.pick(
                                        "Tüm öğrenilen stratejiler sıfırlandı",
                                        "All learned strategies reset",
                                        "تمت إعادة تعيين جميع الاستراتيجيات المتعلمة",
                                        "Все изученные стратегии сброшены"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onTestDomain = { domain ->
                            if (isTestingDomain) return@LiveTab
                            isTestingDomain = true
                            scope.launch {
                                val res = withContext(Dispatchers.IO) {
                                    if (SieveNative.ensureLoaded()) {
                                        DiagnoseResultModel.fromJson(SieveNative.nativeTestDomainJson(domain))
                                    } else {
                                        DiagnoseResultModel(
                                            input = domain,
                                            status = strings.pick(
                                                "Rust çekirdeği yüklü değil",
                                                "Rust core is not loaded",
                                                "نواة Rust غير محمّلة",
                                                "Ядро Rust не загружено"
                                            )
                                        )
                                    }
                                }
                                testResult = res
                                isTestingDomain = false
                            }
                        },
                        onAddCustomDomain = { domain ->
                            if (!config.customDomains.contains(domain)) {
                                applyConfig(config.copy(customDomains = config.customDomains + domain))
                                Toast.makeText(
                                    context,
                                    strings.pick(
                                        "$domain özel listeye eklendi",
                                        strings.lang.formatText("@0 added to custom list", "$domain"),
                                        "تمت إضافة $domain إلى القائمة المخصصة",
                                        "$domain добавлен в список"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onAllowAdDomain = { domain ->
                            if (!config.adblockWhitelist.contains(domain)) {
                                applyConfig(
                                    config.copy(
                                        adblockWhitelist = config.adblockWhitelist + domain,
                                        adblockCustomBlock = config.adblockCustomBlock - domain
                                    )
                                )
                                Toast.makeText(
                                    context,
                                    strings.pick(
                                        "$domain reklam engelinden muaf tutuldu",
                                        strings.lang.formatText("@0 exempted from AdBlock", "$domain"),
                                        "تم استثناء $domain من مانع الإعلانات",
                                        "$domain добавлен в исключения рекламы"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onBlockAdDomain = { domain ->
                            if (!config.adblockCustomBlock.contains(domain)) {
                                applyConfig(
                                    config.copy(
                                        adblockCustomBlock = config.adblockCustomBlock + domain,
                                        adblockWhitelist = config.adblockWhitelist - domain
                                    )
                                )
                                Toast.makeText(
                                    context,
                                    strings.pick(
                                        "$domain özel reklam engeline eklendi",
                                        strings.lang.formatText("@0 added to custom AdBlock list", "$domain"),
                                        "تمت إضافة $domain إلى حظر الإعلانات المخصص",
                                        "$domain добавлен в блок рекламы"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onClearLogs = {
                            scope.launch(Dispatchers.IO) {
                                if (SieveNative.ensureLoaded()) {
                                    SieveNative.nativeClearLogs()
                                }
                            }
                        },
                        diagLogFileCount = diagLogFileCount,
                        onOpenPastLogs = {
                            refreshDiagLogMeta()
                            showDiagLogsDialog = true
                        },
                    )
                    4 -> SettingsTab(
                        config = config,
                        strings = strings,
                        status = status,
                        localLanIp = localLanIp,
                        isWifiClientConnected = isWifiClientConnected,
                        isBatteryOptimized = isBatteryOptimized,
                        onUpdateConfig = applyConfig,
                        onUpdateConfigAndRebuildTun = applyConfigAndRebuildTun,
                        onToggleIpv6 = { enabled ->
                            applyConfigAndRebuildTun(config.copy(ipv6Enabled = enabled))
                        },
                        tunnelTestResult = tunnelTestResult,
                        isTestingTunnel = isTestingTunnel,
                        onTestTunnel = { url ->
                            if (isTestingTunnel) return@SettingsTab
                            isTestingTunnel = true
                            scope.launch {
                                val res = withContext(Dispatchers.IO) {
                                    if (SieveNative.ensureLoaded()) {
                                        TunnelTestResultModel.fromJson(SieveNative.nativeTestUpstreamTunnelJson(url))
                                    } else {
                                        TunnelTestResultModel(
                                            detail = strings.pick(
                                                "Rust çekirdeği yüklü değil.",
                                                "Rust core is not loaded.",
                                                "نواة Rust غير محمّلة.",
                                                "Ядро Rust не загружено."
                                            )
                                        )
                                    }
                                }
                                tunnelTestResult = res
                                isTestingTunnel = false
                            }
                        },
                        onRequestBatteryWhitelist = onRequestBatteryWhitelist,
                        onOpenAlwaysOnVpnSettings = onOpenAlwaysOnVpnSettings,
                        onExportConfigFile = onExportConfigFile,
                        onImportConfigFile = onImportConfigFile,
                        onExportConfigShare = {
                            val json = SievePrefs.toBackupJson(config, includeSecrets = false)
                            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(
                                    Intent.EXTRA_SUBJECT,
                                    strings.pick("Sieve Ayar Yedeği", "Sieve Settings Backup", "نسخة احتياطية لإعدادات Sieve", "Резервная копия Sieve")
                                )
                                putExtra(Intent.EXTRA_TEXT, json)
                            }
                            context.startActivity(
                                Intent.createChooser(
                                    sendIntent,
                                    strings.pick("Sieve Ayarlarını Paylaş", "Share Sieve Settings", "مشاركة إعدادات Sieve", "Поделиться настройками Sieve")
                                )
                            )
                        },
                        onCopyConfigJson = {
                            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                            val clip = ClipData.newPlainText(
                                "Sieve Backup",
                                SievePrefs.toBackupJson(config, includeSecrets = false)
                            )
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                clip.description.extras = PersistableBundle().apply {
                                    putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
                                }
                            }
                            cm?.setPrimaryClip(clip)
                            Toast.makeText(
                                context,
                                strings.pick(
                                    "Ayar JSON'u (sırlar gizlenerek) kopyalandı",
                                    "Settings JSON copied (secrets redacted)",
                                    "تم نسخ إعدادات JSON (مع إخفاء الأسرار)",
                                    "JSON настроек скопирован (секреты скрыты)"
                                ),
                                Toast.LENGTH_SHORT
                            ).show()
                        },
                        onCopyText = { label, value ->
                            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                            cm?.setPrimaryClip(ClipData.newPlainText(label, value))
                            Toast.makeText(
                                context,
                                strings.pick("Kopyalandı: $value", strings.lang.formatText("Copied: @0", "$value"), "تم النسخ: $value", "Скопировано: $value"),
                                Toast.LENGTH_SHORT
                            ).show()
                        },
                        onImportConfigJson = { raw ->
                            val parsed = SievePrefs.fromBackupJson(raw)
                            if (parsed != null) {
                                applyConfigAndRebuildTun(parsed)
                                Toast.makeText(
                                    context,
                                    strings.pick(
                                        "Ayarlar başarıyla geri yüklendi",
                                        "Settings restored successfully",
                                        "تمت استعادة الإعدادات بنجاح",
                                        "Настройки успешно восстановлены"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                                true
                            } else {
                                false
                            }
                        },
                        backupJsonProvider = { SievePrefs.toBackupJson(config, includeSecrets = false) },
                        installSourceLabel = installSource.label(strings.lang),
                        currentVersion = currentVersion,
                        updateResult = updateResult,
                        isCheckingUpdate = isCheckingUpdate,
                        isDownloadingUpdate = isDownloadingUpdate,
                        updateDownloadBytes = updateDownloadBytes,
                        updateTotalBytes = updateTotalBytes,
                        downloadedApkFile = downloadedApkFile,
                        updateDownloadError = updateDownloadError,
                        onCheckUpdate = {
                            if (isCheckingUpdate) return@SettingsTab
                            isCheckingUpdate = true
                            updateDownloadError = null
                            scope.launch {
                                val res = withContext(Dispatchers.IO) {
                                    UpdateChecker.checkForUpdateAndNotifyIfNeeded(context, lang = strings.lang, force = true)
                                        ?: UpdateChecker.checkForUpdate(context, lang = strings.lang)
                                }
                                updateResult = res
                                isCheckingUpdate = false
                            }
                        },
                        onDownloadAndInstallUpdate = { res ->
                            if (isDownloadingUpdate) return@SettingsTab
                            val cancelFlag = AtomicBoolean(false)
                            updateDownloadCancelFlag = cancelFlag
                            isDownloadingUpdate = true
                            updateDownloadBytes = 0L
                            updateTotalBytes = res.apkSizeBytes
                            updateDownloadError = null
                            downloadedApkFile = null
                            updateDownloadJob = scope.launch {
                                val dlResult = withContext(Dispatchers.IO) {
                                    UpdateChecker.downloadApkUpdate(
                                        context = context,
                                        result = res,
                                        lang = strings.lang,
                                        isCancelled = { cancelFlag.get() },
                                        onProgress = { downloaded, total ->
                                            scope.launch(Dispatchers.Main) {
                                                updateDownloadBytes = downloaded
                                                if (total > 0L) updateTotalBytes = total
                                            }
                                        }
                                    )
                                }
                                isDownloadingUpdate = false
                                updateDownloadCancelFlag = null
                                when (dlResult) {
                                    is ApkDownloadResult.Success -> {
                                        downloadedApkFile = dlResult.file
                                        onInstallApkFile(dlResult.file)
                                    }
                                    is ApkDownloadResult.Cancelled -> {
                                        updateDownloadBytes = 0L
                                    }
                                    is ApkDownloadResult.Error -> {
                                        updateDownloadError = dlResult.message
                                    }
                                }
                            }
                        },
                        onCancelUpdateDownload = {
                            updateDownloadCancelFlag?.set(true)
                            updateDownloadJob?.cancel()
                            isDownloadingUpdate = false
                            updateDownloadBytes = 0L
                        },
                        onOpenDownloadedApk = { file ->
                            onInstallApkFile(file)
                        },
                        onOpenUrl = { url ->
                            val uri = url.trim().toUri()
                            val host = uri.host?.lowercase().orEmpty()
                            if (uri.scheme.equals("https", ignoreCase = true) && ALLOWED_EXTERNAL_HOSTS.contains(host)) {
                                try {
                                    context.startActivity(Intent(Intent.ACTION_VIEW, uri))
                                } catch (_: Throwable) {
                                    Toast.makeText(
                                        context,
                                        strings.pick("Bağlantı açılamadı.", "Could not open link.", "تعذر فتح الرابط.", "Не удалось открыть ссылку."),
                                        Toast.LENGTH_SHORT
                                    ).show()
                                }
                            } else {
                                Toast.makeText(
                                    context,
                                    strings.pick("Güvenilmeyen bağlantı engellendi.", "Untrusted link blocked.", "تم حظر رابط غير موثوق.", "Недоверенная ссылка заблокирована."),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onAddCurrentTrustedWifi = onRequestAddCurrentWifi,
                        onReplayOnboarding = { onboardingCompleted = false },
                        currentWifiSsid = liveWifiSsid,
                        diagLogSizeKb = diagLogSizeKb,
                        diagLogFileCount = diagLogFileCount,
                        onToggleDiagnosticLogs = { enabled ->
                            applyConfig(config.copy(diagnosticLogsEnabled = enabled))
                            scope.launch(Dispatchers.IO) {
                                FieldTestLogger.setEnabled(context, enabled)
                                withContext(Dispatchers.Main) { refreshDiagLogMeta() }
                            }
                        },
                        onOpenDiagMarkerDialog = { showDiagMarkerDialog = true },
                        onOpenDiagLogsViewer = {
                            refreshDiagLogMeta()
                            showDiagLogsDialog = true
                        },
                        onShareDiagReport = {
                            scope.launch {
                                val report = withContext(Dispatchers.IO) {
                                    FieldTestLogger.buildMergedReportFile(context, config, status)
                                }
                                FieldTestLogger.shareLogFile(context, report, preferWhatsApp = false)
                            }
                        },
                        onShareDiagReportWhatsApp = {
                            scope.launch {
                                val report = withContext(Dispatchers.IO) {
                                    FieldTestLogger.buildMergedReportFile(context, config, status)
                                }
                                FieldTestLogger.shareLogFile(context, report, preferWhatsApp = true)
                            }
                        },
                        onCopyDiagReport = {
                            scope.launch {
                                val ok = withContext(Dispatchers.IO) {
                                    FieldTestLogger.copyReportToClipboard(context, config, status)
                                }
                                Toast.makeText(
                                    context,
                                    if (ok) strings.pick(
                                        "Gizlilik korumalı tanı raporu panoya kopyalandı.",
                                        "Privacy-safe diagnostic report copied to clipboard.",
                                        "تم نسخ تقرير التشخيص إلى الحافظة.",
                                        "Отчет диагностики скопирован в буфер обмена."
                                    ) else strings.pick(
                                        "Rapor kopyalanamadı.",
                                        "Could not copy report.",
                                        "تعذر نسخ التقرير.",
                                        "Не удалось скопировать отчет."
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onSaveDiagReportFile = onSaveDiagReportFile,
                    )
                }
            }
        }
        if (showDiagMarkerDialog) {
            DiagnosticMarkerDialog(
                lang = strings.lang,
                onDismiss = { showDiagMarkerDialog = false },
                onSubmit = { category, note ->
                    showDiagMarkerDialog = false
                    scope.launch {
                        withContext(Dispatchers.IO) {
                            FieldTestLogger.logUserMarker(
                                context = context,
                                category = category,
                                note = note,
                                cfg = config,
                                status = status,
                                transport = SieveVpnService.activeTransportLabel,
                                autoKyk = SieveVpnService.autoKykActive
                            )
                        }
                        refreshDiagLogMeta()
                        Toast.makeText(
                            context,
                            strings.pick(
                                "Sorun işareti kaydedildi: $category",
                                strings.lang.formatText("Issue marker saved: @0", "$category"),
                                "تم حفظ علامة المشكلة: $category",
                                "Метка сохранена: $category"
                            ),
                            Toast.LENGTH_SHORT
                        ).show()
                    }
                }
            )
        }
        if (showDiagLogsDialog) {
            DiagnosticLogsViewerDialog(
                lang = strings.lang,
                files = diagLogFiles,
                selectedFile = selectedDiagLogFile,
                onSelectFile = { selectedDiagLogFile = it },
                onShareFile = { info ->
                    scope.launch {
                        val snap = withContext(Dispatchers.IO) {
                            FieldTestLogger.snapshot(context, info.file)
                        }
                        FieldTestLogger.shareLogFile(context, snap, preferWhatsApp = false)
                    }
                },
                onShareAll = {
                    scope.launch {
                        val report = withContext(Dispatchers.IO) {
                            FieldTestLogger.buildMergedReportFile(context, config, status)
                        }
                        FieldTestLogger.shareLogFile(context, report, preferWhatsApp = false)
                    }
                },
                onCopyPage = { text ->
                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    cm?.setPrimaryClip(ClipData.newPlainText("Sieve Diagnostic Log", text))
                    Toast.makeText(
                        context,
                        strings.pick(
                            "Log sayfası panoya kopyalandı.",
                            "Log page copied to clipboard.",
                            "تم نسخ صفحة السجل إلى الحافظة.",
                            "Страница журнала скопирована."
                        ),
                        Toast.LENGTH_SHORT
                    ).show()
                },
                onClearAll = {
                    scope.launch {
                        withContext(Dispatchers.IO) {
                            FieldTestLogger.clearAllLogs(context)
                        }
                        refreshDiagLogMeta()
                        Toast.makeText(
                            context,
                            strings.pick(
                                "Tüm tanı kayıtları temizlendi.",
                                "All diagnostic logs cleared.",
                                "تم مسح جميع سجلات التشخيص.",
                                "Все журналы диагностики очищены."
                            ),
                            Toast.LENGTH_SHORT
                        ).show()
                    }
                },
                onDismiss = { showDiagLogsDialog = false }
            )
        }
        }
    }
}

private fun parseStrategiesJson(raw: String): Map<String, String> {
    return try {
        val obj = JSONObject(raw)
        val out = linkedMapOf<String, String>()
        val keys = obj.keys().asSequence().toList().sorted()
        for (k in keys) {
            val v = obj.optString(k, "").trim()
            if (k.isNotBlank() && v.isNotBlank()) {
                out[k] = v
            }
        }
        out
    } catch (_: Throwable) {
        emptyMap()
    }
}

private fun checkBatteryOptimized(context: Context): Boolean {
    val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return false
    return !pm.isIgnoringBatteryOptimizations(context.packageName)
}

private fun loadInstalledApps(context: Context): List<InstalledAppInfo> {
    val pm = context.packageManager
    val selfPkg = context.packageName
    val packages = try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getInstalledApplications(PackageManager.ApplicationInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.getInstalledApplications(0)
        }
    } catch (_: Throwable) {
        emptyList()
    }
    return packages
        .filter { it.packageName != selfPkg }
        .map { app ->
            val label = try {
                pm.getApplicationLabel(app).toString()
            } catch (_: Throwable) {
                app.packageName
            }
            val isSystem = (app.flags and ApplicationInfo.FLAG_SYSTEM) != 0
            InstalledAppInfo(
                packageName = app.packageName,
                label = label,
                isSystem = isSystem,
                isDefaultProtected = SievePrefs.DEFAULT_EXCLUDED_PACKAGES.contains(app.packageName)
            )
        }
        .sortedBy { it.label.lowercase() }
}
