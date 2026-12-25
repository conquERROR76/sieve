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
import com.sieve.android.core.CompactStatsModel
import com.sieve.android.core.DailyLogFileInfo
import com.sieve.android.core.DailyStatsStore
import com.sieve.android.core.DiagnoseResultModel
import com.sieve.android.core.EngineStatusModel
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.HealthScanModel
import com.sieve.android.core.InstallSource
import com.sieve.android.core.InstalledAppInfo
import com.sieve.android.core.ServicePackModel
import com.sieve.android.core.SieveNative
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.SieveStrings
import com.sieve.android.core.TunnelTestResultModel
import com.sieve.android.core.UpdateCheckResult
import com.sieve.android.core.UpdateChecker
import com.sieve.android.core.WifiSecurityAuditModel
import com.sieve.android.ui.AppsTab
import com.sieve.android.ui.FieldTestLogsDialog
import com.sieve.android.ui.FieldTestMarkerDialog
import com.sieve.android.ui.HomeTab
import com.sieve.android.ui.LiveTab
import com.sieve.android.ui.OnboardingTourScreen
import com.sieve.android.ui.PacksTab
import com.sieve.android.ui.SettingsTab
import com.sieve.android.ui.SieveKalkanLogo
import com.sieve.android.ui.theme.SieveTheme
import com.sieve.android.vpn.SieveVpnService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val ALLOWED_EXTERNAL_HOSTS = setOf(
    "github.com",
    "f-droid.org",
    "play.google.com",
    "appgallery.huawei.com",
    "galaxystore.samsung.com",
)

class MainActivity : ComponentActivity() {

    private var pendingStartAfterPermission = false
    private var requestedTabState = mutableIntStateOf(-1)
    private var requestedScanNonce = mutableIntStateOf(0)
    private var detectedTrustedWifiState = mutableStateOf<String?>(null)
    private var detectedTrustedWifiNonce = mutableIntStateOf(0)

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
                        "تعذرت قراءة اسم الواي فاي. فعّل الموقع وحاول مجدداً أو اكتبه يدوياً."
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
                    "إذن الموقع مطلوب لقراءة اسم الواي فاي تلقائياً. يمكنك إضافته يدوياً."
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        )

        // Only process launch actions on fresh creation (prevents rotation re-triggering VPN start/scan)
        FieldTestLogger.logEvent("UI", "MainActivity onCreate savedInstance=${savedInstanceState != null}")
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
                    val wasRunning = SieveVpnService.isRunning
                    FieldTestLogger.logEvent("UI", "onToggleVpn wasRunning=$wasRunning")
                    if (wasRunning) {
                        SieveVpnService.stop(this)
                    } else {
                        startVpnWithPermissions()
                    }
                },
                onRequestBatteryWhitelist = { requestIgnoreBatteryOptimizations() },
                onOpenAlwaysOnVpnSettings = { openAlwaysOnVpnSettings() },
                detectedTrustedWifi = detectedTrustedWifiState.value,
                detectedTrustedWifiNonce = detectedTrustedWifiNonce.intValue,
                onRequestAddCurrentWifi = { requestCurrentWifiSsidForTrustedList() }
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
                        "تعذرت قراءة اسم الواي فاي. شغّل الواي فاي والموقع أو أضفه يدوياً."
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
                lang.pick("VPN ayarları açılamadı.", "Could not open VPN settings.", "تعذر فتح إعدادات VPN."),
                Toast.LENGTH_SHORT
            ).show()
        }
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= TRIM_MEMORY_UI_HIDDEN) {
            FieldTestLogger.logEvent("MEM", "onTrimMemory level=$level")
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
    var isBatteryOptimized by remember { mutableStateOf(false) }
    var localLanIp by remember { mutableStateOf("") }
    var installSource by remember { mutableStateOf(InstallSource.GITHUB_OR_DIRECT) }
    var currentVersion by remember { mutableStateOf("1.1.2") }
    var updateResult by remember { mutableStateOf<UpdateCheckResult?>(null) }
    var isCheckingUpdate by remember { mutableStateOf(false) }
    var wifiAudit by remember { mutableStateOf(SieveVpnService.latestWifiAudit) }
    var isAuditingWifi by remember { mutableStateOf(false) }
    var tunnelTestResult by remember { mutableStateOf<TunnelTestResultModel?>(null) }
    var isTestingTunnel by remember { mutableStateOf(false) }
    var initialLoadDone by remember { mutableStateOf(false) }
    var sharing by remember { mutableStateOf(false) }
    fun shareReport(day: DailyLogFileInfo? = null) {
        if (sharing) return
        sharing = true
        scope.launch {
            try {
                val report = withContext(Dispatchers.IO) {
                    if (day == null) FieldTestLogger.buildMergedReportFile(context, config, status)
                    else FieldTestLogger.snapshot(context, day.file)
                }
                FieldTestLogger.shareLogFile(context, report, preferWhatsApp = day == null)
            } catch (_: java.io.IOException) {
                Toast.makeText(
                    context,
                    if (strings.isEn) "Could not create report. Check storage space."
                    else "Rapor oluşturulamadı. Depolama alanını kontrol et.",
                    Toast.LENGTH_LONG
                ).show()
            } finally {
                sharing = false
            }
        }
    }

    var fieldLogSizeKb by remember { androidx.compose.runtime.mutableLongStateOf(0L) }
    var showMarkerDialog by remember { mutableStateOf(false) }
    var showFieldLogsDialog by remember { mutableStateOf(false) }
    var fieldLogFiles by remember { mutableStateOf<List<DailyLogFileInfo>>(emptyList()) }
    var selectedLogFile by remember { mutableStateOf<DailyLogFileInfo?>(null) }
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
                if (FieldTestLogger.isEnabled) {
                    fieldLogSizeKb = withContext(Dispatchers.IO) { FieldTestLogger.totalLogSizeKb(context) }
                }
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
                if (FieldTestLogger.isEnabled && (tickCount == 0 || tickCount % 4 == 0)) {
                    val sz = withContext(Dispatchers.IO) { FieldTestLogger.totalLogSizeKb(context) }
                    if (sz != fieldLogSizeKb) fieldLogSizeKb = sz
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
                            strategyDetail = if (strings.isEn) "Rust core is not loaded." else "Rust çekirdeği yüklü değil."
                        )
                    }
                }
                healthScan = res
                FieldTestLogger.logEvent(
                    "HEALTH",
                    "poisoned=${res.ispDnsPoisoned} hasDoh=${res.fastestDoh != null} strat=${res.recommendedStrategy ?: "auto"} elapsed=${res.elapsedMs}ms"
                )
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
        FieldTestLogger.logConfigSnapshot("UI_CFG", updated)
        scope.launch(Dispatchers.IO) {
            SievePrefs.save(context, updated)
            if (SieveVpnService.isRunning) {
                SieveVpnService.notifyConfigUpdated(context)
            } else if (SieveNative.ensureLoaded()) {
                SieveNative.nativeUpdateConfig(updated.toRustJson())
            }
        }
    }

    val applyConfigAndRebuildTun: (AndroidConfigModel) -> Unit = { updated ->
        config = updated
        FieldTestLogger.logConfigSnapshot("UI_CFG_REBUILD", updated)
        scope.launch(Dispatchers.IO) {
            SievePrefs.save(context, updated)
            if (SieveVpnService.isRunning) {
                SieveVpnService.rebuildTunnel(context)
            } else if (SieveNative.ensureLoaded()) {
                SieveNative.nativeUpdateConfig(updated.toRustJson())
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
                    if (strings.isEn) "Trusted Wi-Fi added: $clean" else "Güvenli Wi-Fi eklendi: $clean",
                    Toast.LENGTH_SHORT
                ).show()
            }
        }
    }

    SieveTheme(themeMode = config.themeMode) {
        CompositionLocalProvider(
            LocalLayoutDirection provides if (strings.isRtl) LayoutDirection.Rtl else LayoutDirection.Ltr
        ) {
        if (initialLoadDone && !onboardingCompleted) {
            OnboardingTourScreen(
                isBetaBuild = BuildConfig.FIELD_TEST_LOGS,
                lang = strings.lang,
                onFinish = {
                    onboardingCompleted = true
                    FieldTestLogger.logEvent("UI", "onboarding completed")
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
                            if (BuildConfig.FIELD_TEST_LOGS) {
                                Spacer(Modifier.width(5.dp))
                                Surface(
                                    color = com.sieve.android.ui.theme.SieveAmberDim,
                                    shape = RoundedCornerShape(6.dp)
                                ) {
                                    Text(
                                        text = "BETA",
                                        fontSize = 10.sp,
                                        color = com.sieve.android.ui.theme.SieveAmber,
                                        fontWeight = FontWeight.ExtraBold,
                                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                                    )
                                }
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
                                            summary = strings.pick("Rust çekirdeği yüklü değil.", "Rust core is not loaded.", "نواة Rust غير محمّلة.")
                                        )
                                    }
                                }
                                wifiAudit = res
                                FieldTestLogger.logEvent(
                                    "AUDIT",
                                    "risk=${res.riskLevel} dnsHijack=${res.dnsHijackDetected} tlsMitm=${res.tlsMitmDetected} elapsed=${res.elapsedMs}ms"
                                )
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
                        showFieldTest = FieldTestLogger.isEnabled,
                        fieldLogSizeKb = fieldLogSizeKb,
                        onOpenMarkerDialog = { showMarkerDialog = true },
                        onShareFieldLogsWhatsApp = { shareReport() },
                        onOpenFieldLogsDialog = {
                            showFieldLogsDialog = true
                            scope.launch {
                                val list = withContext(Dispatchers.IO) { FieldTestLogger.listDailyLogs(context) }
                                fieldLogFiles = list
                                val first = list.firstOrNull()
                                selectedLogFile = first
                            }
                        }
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
                        onRunHealthScan = runScanAction,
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
                                            status = strings.pick("Rust çekirdeği yüklü değil", "Rust core is not loaded", "نواة Rust غير محمّلة")
                                        )
                                    }
                                }
                                testResult = res
                                FieldTestLogger.logEvent(
                                    "DOMAIN_TEST",
                                    "ok=${res.success} strat=${res.strategy ?: "-"} lat=${res.latencyMs}ms status=${res.status}"
                                )
                                isTestingDomain = false
                            }
                        },
                        onAddCustomDomain = { domain ->
                            if (!config.customDomains.contains(domain)) {
                                applyConfig(config.copy(customDomains = config.customDomains + domain))
                                Toast.makeText(
                                    context,
                                    strings.pick("$domain özel listeye eklendi", "$domain added to custom list", "تمت إضافة $domain إلى القائمة المخصصة"),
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
                                    strings.pick("$domain reklam engelinden muaf tutuldu", "$domain exempted from AdBlock", "تم استثناء $domain من مانع الإعلانات"),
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
                                    strings.pick("$domain özel reklam engeline eklendi", "$domain added to custom AdBlock list", "تمت إضافة $domain إلى حظر الإعلانات المخصص"),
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
                        }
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
                                            detail = strings.pick("Rust çekirdeği yüklü değil.", "Rust core is not loaded.", "نواة Rust غير محمّلة.")
                                        )
                                    }
                                }
                                tunnelTestResult = res
                                isTestingTunnel = false
                            }
                        },
                        onRequestBatteryWhitelist = onRequestBatteryWhitelist,
                        onOpenAlwaysOnVpnSettings = onOpenAlwaysOnVpnSettings,
                        onExportConfigShare = {
                            val json = SievePrefs.toBackupJson(config, includeSecrets = false)
                            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(Intent.EXTRA_SUBJECT, strings.pick("Sieve Ayar Yedeği", "Sieve Settings Backup", "نسخة احتياطية لإعدادات Sieve"))
                                putExtra(Intent.EXTRA_TEXT, json)
                            }
                            context.startActivity(
                                Intent.createChooser(
                                    sendIntent,
                                    strings.pick("Sieve Ayarlarını Paylaş", "Share Sieve Settings", "مشاركة إعدادات Sieve")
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
                                    "تم نسخ إعدادات JSON (مع إخفاء الأسرار)"
                                ),
                                Toast.LENGTH_SHORT
                            ).show()
                        },
                        onCopyText = { label, value ->
                            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                            cm?.setPrimaryClip(ClipData.newPlainText(label, value))
                            Toast.makeText(
                                context,
                                strings.pick("Kopyalandı: $value", "Copied: $value", "تم النسخ: $value"),
                                Toast.LENGTH_SHORT
                            ).show()
                        },
                        onImportConfigJson = { raw ->
                            val parsed = SievePrefs.fromBackupJson(raw)
                            if (parsed != null) {
                                applyConfigAndRebuildTun(parsed)
                                Toast.makeText(
                                    context,
                                    strings.pick("Ayarlar başarıyla geri yüklendi", "Settings restored successfully", "تمت استعادة الإعدادات بنجاح"),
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
                        onCheckUpdate = {
                            if (isCheckingUpdate) return@SettingsTab
                            isCheckingUpdate = true
                            scope.launch {
                                val res = withContext(Dispatchers.IO) {
                                    UpdateChecker.checkForUpdateAndNotifyIfNeeded(context, lang = strings.lang, force = true)
                                        ?: UpdateChecker.checkForUpdate(context, lang = strings.lang)
                                }
                                updateResult = res
                                FieldTestLogger.logEvent(
                                    "UPDATE",
                                    "source=${res.source} latest=${res.latestVersion ?: "none"} hasUpdate=${res.hasUpdate}"
                                )
                                isCheckingUpdate = false
                            }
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
                                        strings.pick("Bağlantı açılamadı.", "Could not open link.", "تعذر فتح الرابط."),
                                        Toast.LENGTH_SHORT
                                    ).show()
                                }
                            } else {
                                Toast.makeText(
                                    context,
                                    strings.pick("Güvenilmeyen bağlantı engellendi.", "Untrusted link blocked.", "تم حظر رابط غير موثوق."),
                                    Toast.LENGTH_SHORT
                                ).show()
                            }
                        },
                        onAddCurrentTrustedWifi = onRequestAddCurrentWifi,
                        onReplayOnboarding = { onboardingCompleted = false },
                        currentWifiSsid = liveWifiSsid
                    )
                }
            }
        }

        if (FieldTestLogger.isEnabled && showMarkerDialog) {
            FieldTestMarkerDialog(
                lang = strings.lang,
                onDismiss = { showMarkerDialog = false },
                onSubmit = { category ->
                    showMarkerDialog = false
                    scope.launch {
                        val newSize = withContext(Dispatchers.IO) {
                            FieldTestLogger.logUserMarker(
                                context = context,
                                category = category,
                                cfg = config,
                                status = status,
                                transport = SieveVpnService.activeTransportLabel,
                                autoKyk = SieveVpnService.autoKykActive
                            )
                            FieldTestLogger.totalLogSizeKb(context)
                        }
                        fieldLogSizeKb = newSize
                        Toast.makeText(
                            context,
                            strings.pick(
                                "Sorun işareti log dosyasına kaydedildi.",
                                "Issue marker saved to log file.",
                                "تم حفظ علامة المشكلة في ملف السجل."
                            ),
                            Toast.LENGTH_SHORT
                        ).show()
                    }
                }
            )
        }

        if (FieldTestLogger.isEnabled && showFieldLogsDialog) {
            FieldTestLogsDialog(
                lang = strings.lang,
                files = fieldLogFiles,
                selectedFile = selectedLogFile,
                onSelectFile = { selectedLogFile = it },
                onShareFile = { info ->
                    shareReport(info)
                },
                onShareAllWhatsApp = { shareReport() },
                onClearAll = {
                    scope.launch {
                        val (list, sz) = withContext(Dispatchers.IO) {
                            FieldTestLogger.clearAllLogs(context)
                            FieldTestLogger.listDailyLogs(context) to FieldTestLogger.totalLogSizeKb(context)
                        }
                        fieldLogFiles = list
                        fieldLogSizeKb = sz
                        selectedLogFile = list.firstOrNull()
                        Toast.makeText(
                            context,
                            strings.pick("Günlük loglar temizlendi.", "Daily logs cleared.", "تم مسح السجلات اليومية."),
                            Toast.LENGTH_SHORT
                        ).show()
                    }
                },
                onDismiss = { showFieldLogsDialog = false }
            )
        }
        }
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
