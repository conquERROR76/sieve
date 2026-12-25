package com.sieve.android.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.VpnService
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.ParcelFileDescriptor
import android.service.quicksettings.TileService
import android.util.Log
import androidx.core.app.NotificationCompat
import com.sieve.android.MainActivity
import com.sieve.android.R
import com.sieve.android.core.AndroidConfigModel
import com.sieve.android.core.CompactStatsModel
import com.sieve.android.core.DailyStatsStore
import com.sieve.android.core.EngineStatusModel
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.SieveNative
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.WifiSecurityAuditModel
import com.sieve.android.widget.SieveWidgetProvider
import java.net.Inet4Address
import java.net.NetworkInterface
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit

class SieveVpnService : VpnService() {

    companion object {
        private const val TAG = "SieveVpnService"
        private const val CHANNEL_ID = "sieve_vpn_channel"
        private const val THREAT_CHANNEL_ID = "sieve_threat_channel"
        private const val NOTIFICATION_ID = 1001
        private const val THREAT_NOTIFICATION_ID = 1002

        const val ACTION_START = "com.sieve.android.action.START"
        const val ACTION_STOP = "com.sieve.android.action.STOP"
        const val ACTION_UPDATE_CONFIG = "com.sieve.android.action.UPDATE_CONFIG"
        const val ACTION_REBUILD_TUN = "com.sieve.android.action.REBUILD_TUN"

        @Volatile
        var isRunning: Boolean = false
            private set

        @Volatile
        var activeTransportLabel: String = "Standart"
            private set

        @Volatile
        var autoKykActive: Boolean = false
            private set

        @Volatile
        var autoEduroamActive: Boolean = false
            private set

        @Volatile
        var autoBankingShieldActive: Boolean = false
            private set

        @Volatile
        var currentWifiSsid: String? = null
            private set

        @Volatile
        var isCurrentWifiTrusted: Boolean = false
            private set

        @Volatile
        var latestWifiAudit: WifiSecurityAuditModel? = null
            private set

        /**
         * Safely reads the current Wi-Fi SSID (requires Location permission on Android 8.1+).
         * Never logs raw SSIDs to FieldTestLogger or throws on denied permissions.
         */
        fun detectCurrentWifiSsid(context: Context): String? {
            return try {
                val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                if (cm != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    @Suppress("DEPRECATION")
                    for (net in cm.allNetworks) {
                        val caps = cm.getNetworkCapabilities(net) ?: continue
                        if (caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) continue
                        if (caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) {
                            val wifiInfo = caps.transportInfo as? WifiInfo
                            val clean = SievePrefs.sanitizeSsid(wifiInfo?.ssid)
                            if (clean != null) return clean
                        }
                    }
                }
                val wm = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                @Suppress("DEPRECATION")
                SievePrefs.sanitizeSsid(wm?.connectionInfo?.ssid)
            } catch (_: SecurityException) {
                null
            } catch (_: Throwable) {
                null
            }
        }

        /**
         * Detects ONLY true tethering/hotspot interfaces (ap*, swlan*, rndis*, usb*, wlan1)
         * and returns (ipv4, prefixLen). NEVER returns client wlan0 to avoid exposing an
         * open proxy on public Wi-Fi!
         */
        fun detectHotspotLanInterface(): Pair<String, Int>? {
            return try {
                val ifaces = NetworkInterface.getNetworkInterfaces() ?: return null
                for (ni in ifaces) {
                    if (!ni.isUp || ni.isLoopback) continue
                    val name = ni.name.lowercase(Locale.ROOT)
                    val isHotspotIface = name.startsWith("ap") ||
                        name.startsWith("swlan") ||
                        name.startsWith("rndis") ||
                        name.startsWith("usb") ||
                        name == "wlan1"
                    if (!isHotspotIface) continue
                    for (ia in ni.interfaceAddresses) {
                        val addr = ia.address
                        if (addr is Inet4Address && !addr.isLoopbackAddress) {
                            val ip = addr.hostAddress ?: continue
                            val prefix = ia.networkPrefixLength.toInt().coerceIn(8, 30)
                            return ip to prefix
                        }
                    }
                }
                null
            } catch (_: Throwable) {
                null
            }
        }

        fun detectLocalLanIpv4(): String {
            return detectHotspotLanInterface()?.first.orEmpty()
        }

        fun start(context: Context) {
            val intent = Intent(context, SieveVpnService::class.java).setAction(ACTION_START)
            try {
                context.startForegroundService(intent)
            } catch (t: Throwable) {
                Log.e(TAG, "Failed to start foreground VPN service", t)
            }
        }

        fun stop(context: Context) {
            val intent = Intent(context, SieveVpnService::class.java).setAction(ACTION_STOP)
            try {
                context.startService(intent)
            } catch (t: Throwable) {
                Log.w(TAG, "Failed to deliver STOP intent", t)
            }
        }

        fun notifyConfigUpdated(context: Context) {
            if (!isRunning) return
            val intent = Intent(context, SieveVpnService::class.java).setAction(ACTION_UPDATE_CONFIG)
            try {
                context.startService(intent)
            } catch (t: Throwable) {
                Log.w(TAG, "Failed to deliver UPDATE_CONFIG intent", t)
            }
        }

        fun rebuildTunnel(context: Context) {
            if (!isRunning) return
            val intent = Intent(context, SieveVpnService::class.java).setAction(ACTION_REBUILD_TUN)
            try {
                context.startService(intent)
            } catch (t: Throwable) {
                Log.w(TAG, "Failed to deliver REBUILD_TUN intent", t)
            }
        }
    }

    private var tunInterface: ParcelFileDescriptor? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private var statsExecutor: ScheduledExecutorService? = null
    private var lastNetworkId: Long = -1L
    @Volatile
    private var lastTxBytes: Long = -1L
    @Volatile
    private var lastRxBytes: Long = -1L
    @Volatile
    private var lastSpeedTickMs: Long = 0L
    @Volatile
    private var isWifiActive: Boolean = false
    @Volatile
    private var captivePortalDetected: Boolean = false
    @Volatile
    private var underlyingNetwork: Network? = null
    @Volatile
    private var cachedConfig: AndroidConfigModel? = null
    @Volatile
    private var hasPublishedInitialStats: Boolean = false
    @Volatile
    private var lastPublishedBypassed: Long = -1L
    @Volatile
    private var lastPublishedAds: Long = -1L
    @Volatile
    private var lastHeartbeatMs: Long = 0L

    override fun onCreate() {
        super.onCreate()
        createNotificationChannel()
        val ok = SieveNative.ensureInitialized(filesDir.absolutePath)
        FieldTestLogger.logEvent("VPN", "onCreate nativeInitialized=$ok")
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        FieldTestLogger.logEvent("VPN", "onStartCommand action=${intent?.action ?: "null"} flags=$flags startId=$startId")
        when (intent?.action) {
            ACTION_STOP -> {
                stopVpnInternal()
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_UPDATE_CONFIG -> {
                if (isRunning && SieveNative.ensureLoaded()) {
                    pushEffectiveConfigToRust()
                    updateNotification()
                }
                return START_STICKY
            }
            ACTION_REBUILD_TUN -> {
                if (isRunning) {
                    FieldTestLogger.logEvent("VPN", "ACTION_REBUILD_TUN restarting tunnel")
                    stopVpnInternal()
                    startVpnInternal()
                }
                return START_STICKY
            }
            else -> {
                startVpnInternal()
                return START_STICKY
            }
        }
    }

    private fun startForegroundSafely(notification: Notification) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun detectLocalDnsIpv4s(): List<String> {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return emptyList()
        val candidateNet = underlyingNetwork ?: run {
            @Suppress("DEPRECATION")
            cm.allNetworks.firstOrNull { net ->
                val caps = cm.getNetworkCapabilities(net)
                caps != null &&
                    !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                    caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            }
        } ?: return emptyList()

        return try {
            val lp = cm.getLinkProperties(candidateNet) ?: return emptyList()
            lp.dnsServers
                .filterIsInstance<Inet4Address>()
                .filter { !it.isLoopbackAddress && !it.isAnyLocalAddress }
                .mapNotNull { it.hostAddress }
                .filter { it != "10.10.0.1" }
                .distinct()
        } catch (_: Throwable) {
            emptyList()
        }
    }

    private fun resolveEffectiveConfigJson(cfg: AndroidConfigModel): String {
        val ssid = if (isWifiActive) {
            currentWifiSsid ?: detectCurrentWifiSsid(this).also { currentWifiSsid = it }
        } else {
            currentWifiSsid = null
            null
        }
        val ssidLower = ssid?.lowercase(Locale.ROOT).orEmpty()
        val isTrusted = isWifiActive && ssid != null && cfg.trustedWifiSsids.any {
            it.equals(ssid, ignoreCase = true)
        }
        val isEduroam = isWifiActive && ssidLower.contains("eduroam")
        val isGsbSsid = isWifiActive && (ssidLower.contains("gsb") || ssidLower.contains("kyk"))
        val effectiveKyk = cfg.kykMode || (cfg.autoKykDetect && (captivePortalDetected || isGsbSsid))

        // Fail-safe: ANY Wi-Fi outside the Trusted Wi-Fi list (including unreadable SSID)
        // automatically activates Banking Security Mode!
        val autoBankMode = isWifiActive && !isTrusted
        val effectivePublicWifiActive = if (isWifiActive) !isTrusted else false
        val effectiveShieldEnabled = cfg.publicWifiShieldEnabled || autoBankMode
        val effectiveBankSafeDns = cfg.bankSafeDnsEnabled || autoBankMode

        isCurrentWifiTrusted = isTrusted
        autoKykActive = cfg.autoKykDetect && (captivePortalDetected || isGsbSsid)
        autoEduroamActive = isEduroam
        autoBankingShieldActive = autoBankMode

        val netIsp = if (isWifiActive) cfg.wifiIspPreset else cfg.mobileIspPreset
        val effectiveIsp = when {
            effectiveKyk -> "gsb_wifi"
            netIsp != "auto" -> netIsp
            else -> cfg.ispPreset
        }
        val hotspotIface = if (cfg.hotspotProxyEnabled) detectHotspotLanInterface() else null
        val localDns = detectLocalDnsIpv4s()
        FieldTestLogger.logEvent(
            "NET_POLICY",
            "wifi=$isWifiActive trustedWifi=$isTrusted autoBankShield=$autoBankMode autoEduroam=$isEduroam kyk=$effectiveKyk dnsCnt=${localDns.size}"
        )
        return cfg.toRustJson(
            effectiveIspOverride = effectiveIsp,
            effectiveKykOverride = effectiveKyk,
            campusEduroamMode = isEduroam,
            hotspotBindIp = hotspotIface?.first.orEmpty(),
            hotspotPrefixLen = hotspotIface?.second ?: 24,
            isPublicWifiActive = effectivePublicWifiActive,
            publicWifiShieldOverride = effectiveShieldEnabled,
            bankSafeDnsOverride = effectiveBankSafeDns,
            localDnsServers = localDns,
        )
    }

    private fun pushEffectiveConfigToRust() {
        val cfg = SievePrefs.load(this)
        cachedConfig = cfg
        FieldTestLogger.logConfigSnapshot("VPN_CFG", cfg)
        SieveNative.nativeUpdateConfig(resolveEffectiveConfigJson(cfg))
    }

    private fun probeInitialNetworkState() {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        val activeNet = cm.activeNetwork
        val activeCaps = if (activeNet != null) cm.getNetworkCapabilities(activeNet) else null
        if (activeCaps != null && !activeCaps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) {
            underlyingNetwork = activeNet
            updateTransportFromCapabilities(activeCaps)
            return
        }
        // Fallback when VPN is already active: inspect non-VPN internet network
        @Suppress("DEPRECATION")
        val physNet = cm.allNetworks.firstOrNull { net ->
            val caps = cm.getNetworkCapabilities(net)
            caps != null &&
                !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        }
        if (physNet != null) {
            underlyingNetwork = physNet
            updateTransportFromCapabilities(cm.getNetworkCapabilities(physNet))
        }
    }

    private fun updateTransportFromCapabilities(caps: NetworkCapabilities?): Boolean {
        if (caps == null) return false
        val hasWifi = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
        val hasCell = caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)
        val hasEth = caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
        // Ignore pure VPN capability updates without an underlying transport
        if (caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) && !hasWifi && !hasCell && !hasEth) {
            return false
        }
        isWifiActive = hasWifi
        captivePortalDetected = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL)
        if (hasWifi) {
            val fromCaps = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                SievePrefs.sanitizeSsid((caps.transportInfo as? WifiInfo)?.ssid)
            } else {
                null
            }
            currentWifiSsid = fromCaps ?: detectCurrentWifiSsid(this)
        } else {
            currentWifiSsid = null
            isCurrentWifiTrusted = false
            autoEduroamActive = false
            autoBankingShieldActive = false
        }
        val ssidLower = currentWifiSsid?.lowercase(Locale.ROOT).orEmpty()
        activeTransportLabel = when {
            captivePortalDetected || ssidLower.contains("gsb") || ssidLower.contains("kyk") -> "KYK / GSBWiFi"
            ssidLower.contains("eduroam") -> "Eduroam"
            hasWifi -> "Wi-Fi"
            hasCell -> "4.5G / 5G"
            hasEth -> "Ethernet"
            else -> "Ağ"
        }
        return true
    }

    private fun startVpnInternal() {
        // Call startForeground FIRST so Android 8+ never throws ForegroundServiceDidNotStartInTimeException
        val cfg = SievePrefs.load(this)
        cachedConfig = cfg
        probeInitialNetworkState()
        startForegroundSafely(buildNotification(cfg = cfg))

        if (!SieveNative.ensureInitialized(filesDir.absolutePath)) {
            Log.e(TAG, "Rust native library could not be loaded.")
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return
        }

        if (tunInterface != null) {
            SieveNative.nativeStopVpn()
            try {
                tunInterface?.close()
            } catch (_: Throwable) {
            }
            tunInterface = null
        }

        val builder = Builder()
            .setSession("Sieve DPI & DoH")
            .setMtu(1500)
            .addAddress("10.10.0.2", 24)
            .addRoute("0.0.0.0", 0)
            .addDnsServer("10.10.0.1")

        // Dual-Stack IPv6 TUN support
        if (cfg.ipv6Enabled) {
            try {
                builder.addAddress("fd00:51e7::2", 64)
                builder.addRoute("::", 0)
                builder.addDnsServer("fd00:51e7::1")
            } catch (t: Throwable) {
                Log.w(TAG, "IPv6 TUN route setup skipped", t)
            }
        }

        // Per-App Split Tunneling:
        // e-Devlet & Kamu uygulamaları HER İKİ modda da doğrudan bağlanır (asla VPN'e sokulmaz)
        if (cfg.appRoutingMode == "include_only" && cfg.includedPackages.isNotEmpty()) {
            var addedAny = false
            for (pkg in cfg.includedPackages) {
                if (pkg.isBlank() || pkg == packageName || SievePrefs.GOV_PACKAGES.contains(pkg)) continue
                try {
                    builder.addAllowedApplication(pkg)
                    addedAny = true
                } catch (_: Throwable) {
                }
            }
            if (!addedAny) {
                try {
                    builder.addDisallowedApplication(packageName)
                } catch (_: Throwable) {
                }
                for (govPkg in SievePrefs.GOV_PACKAGES) {
                    try {
                        builder.addDisallowedApplication(govPkg)
                    } catch (_: Throwable) {
                    }
                }
            }
        } else {
            // CRITICAL: Exclude Sieve itself so Rust upstream sockets bypass TUN at kernel level
            try {
                builder.addDisallowedApplication(packageName)
            } catch (t: Throwable) {
                Log.w(TAG, "Could not exclude self package", t)
            }
            val protectBanksThroughSieve = cfg.bankSafeDnsEnabled ||
                (cfg.upstreamTunnelEnabled && cfg.upstreamTunnelUrl.isNotBlank())
            // Respect user's explicit exclusions (never silently strip user-excluded BANK_PACKAGES)
            val effectiveExcluded = buildSet {
                addAll(SievePrefs.GOV_PACKAGES)
                addAll(cfg.excludedPackages)
                if (!protectBanksThroughSieve) {
                    addAll(SievePrefs.BANK_PACKAGES)
                }
            }
            for (pkg in effectiveExcluded) {
                if (pkg.isBlank() || pkg == packageName) continue
                try {
                    builder.addDisallowedApplication(pkg)
                } catch (_: Throwable) {
                }
            }
        }

        val pfd = try {
            builder.establish()
        } catch (t: Throwable) {
            Log.e(TAG, "VpnService.Builder.establish() failed", t)
            null
        }

        if (pfd == null) {
            Log.e(TAG, "VPN interface could not be established.")
            FieldTestLogger.logEvent("ERROR", "VpnService.Builder.establish() returned null")
            isRunning = false
            requestTileAndWidgetRefresh()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return
        }

        tunInterface = pfd
        val ok = SieveNative.nativeStartVpn(pfd.fd, resolveEffectiveConfigJson(cfg))
        if (!ok) {
            Log.e(TAG, "Rust TUN engine failed to start.")
            FieldTestLogger.logEvent("ERROR", "nativeStartVpn returned false")
            stopVpnInternal()
            stopSelf()
            return
        }

        isRunning = true
        lastSpeedTickMs = 0L
        lastTxBytes = -1L
        lastRxBytes = -1L
        hasPublishedInitialStats = false
        lastPublishedBypassed = -1L
        lastPublishedAds = -1L
        lastHeartbeatMs = System.currentTimeMillis()
        registerNetworkChangeGuard()
        updateNotification()
        requestTileAndWidgetRefresh()
        startStatsTicker()
        FieldTestLogger.logConfigSnapshot("VPN_START_CFG", cfg)
        FieldTestLogger.logEvent(
            "VPN",
            "STARTED mode=${cfg.appRoutingMode} ipv6=${cfg.ipv6Enabled} transport=$activeTransportLabel " +
                "autoKyk=$autoKykActive dnsCount=${detectLocalDnsIpv4s().size} " +
                "excl=${cfg.excludedPackages.size} incl=${cfg.includedPackages.size}"
        )
        Log.i(
            TAG,
            "Sieve VPN started (mode=${cfg.appRoutingMode}, ipv6=${cfg.ipv6Enabled}, transport=$activeTransportLabel)"
        )
    }

    private fun startStatsTicker() {
        stopStatsTicker()
        val exec = Executors.newSingleThreadScheduledExecutor { r ->
            Thread(r, "sieve-stats-ticker").apply { isDaemon = true }
        }
        exec.scheduleWithFixedDelay({
            if (!isRunning) return@scheduleWithFixedDelay
            try {
                if (!SieveNative.ensureLoaded()) return@scheduleWithFixedDelay
                val cfg = cachedConfig ?: SievePrefs.load(this@SieveVpnService).also { cachedConfig = it }
                val st = CompactStatsModel.fromJson(SieveNative.nativeGetCompactStatsJson())
                val countersChanged = !hasPublishedInitialStats ||
                    st.txBytes != lastTxBytes ||
                    st.rxBytes != lastRxBytes ||
                    st.bypassedCount != lastPublishedBypassed ||
                    st.adsBlocked != lastPublishedAds

                if (FieldTestLogger.isEnabled) {
                    val nowFt = System.currentTimeMillis()
                    if (nowFt - lastHeartbeatMs >= 60_000L) {
                        lastHeartbeatMs = nowFt
                        val full = EngineStatusModel.fromJson(SieveNative.nativeGetStatusJson())
                        FieldTestLogger.logHeartbeat(this@SieveVpnService, full, activeTransportLabel, autoKykActive)
                    }
                }

                if (!countersChanged) {
                    return@scheduleWithFixedDelay
                }
                val statsChanged = !hasPublishedInitialStats ||
                    st.bypassedCount != lastPublishedBypassed ||
                    st.adsBlocked != lastPublishedAds
                if (statsChanged) {
                    DailyStatsStore.recordTotals(this@SieveVpnService, st.bypassedCount, st.adsBlocked)
                }
                val now = System.currentTimeMillis()
                val upBps: Long
                val downBps: Long
                if (lastTxBytes >= 0L && lastRxBytes >= 0L && lastSpeedTickMs > 0L) {
                    val elapsedSec = ((now - lastSpeedTickMs).coerceAtLeast(500L)) / 1000.0
                    upBps = ((st.txBytes - lastTxBytes).coerceAtLeast(0L) / elapsedSec).toLong()
                    downBps = ((st.rxBytes - lastRxBytes).coerceAtLeast(0L) / elapsedSec).toLong()
                } else {
                    upBps = 0L
                    downBps = 0L
                }
                hasPublishedInitialStats = true
                lastTxBytes = st.txBytes
                lastRxBytes = st.rxBytes
                lastPublishedBypassed = st.bypassedCount
                lastPublishedAds = st.adsBlocked
                lastSpeedTickMs = now
                if (cfg.liveNotificationStats) {
                    updateNotification(
                        liveLine = "↑ ${formatRate(upBps)} ↓ ${formatRate(downBps)} · ${st.bypassedCount} TLS · ${st.adsBlocked} Reklam",
                        cfg = cfg
                    )
                    SieveWidgetProvider.updateAllWidgets(this@SieveVpnService)
                }
            } catch (_: Throwable) {
            }
        }, 2500L, 2500L, TimeUnit.MILLISECONDS)
        statsExecutor = exec
    }

    private fun stopStatsTicker() {
        statsExecutor?.shutdownNow()
        statsExecutor = null
    }

    private fun stopVpnInternal() {
        val wasRunning = isRunning
        stopStatsTicker()
        unregisterNetworkChangeGuard()
        if (SieveNative.ensureLoaded()) {
            if (FieldTestLogger.isEnabled && wasRunning) {
                try {
                    val full = EngineStatusModel.fromJson(SieveNative.nativeGetStatusJson())
                    FieldTestLogger.logHeartbeat(this, full, activeTransportLabel, autoKykActive)
                } catch (_: Throwable) {
                }
            }
            SieveNative.nativeStopVpn()
        }
        try {
            tunInterface?.close()
        } catch (_: Throwable) {
        }
        tunInterface = null
        isRunning = false
        autoKykActive = false
        autoEduroamActive = false
        autoBankingShieldActive = false
        isCurrentWifiTrusted = false
        currentWifiSsid = null
        if (wasRunning) {
            FieldTestLogger.logEvent("VPN", "STOPPED")
        }
        requestTileAndWidgetRefresh()
        stopForeground(STOP_FOREGROUND_REMOVE)
    }

    private fun registerNetworkChangeGuard() {
        unregisterNetworkChangeGuard()
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        val cb = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            object : ConnectivityManager.NetworkCallback(FLAG_INCLUDE_LOCATION_INFO) {
                override fun onAvailable(network: Network) = handleNetworkAvailable(cm, network)
                override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) =
                    handleCapabilitiesChanged(network, caps)
                override fun onLost(network: Network) {
                    FieldTestLogger.logEvent("NET", "onLost net=${network.networkHandle} running=$isRunning")
                }
            }
        } else {
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = handleNetworkAvailable(cm, network)
                override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) =
                    handleCapabilitiesChanged(network, caps)
                override fun onLost(network: Network) {
                    FieldTestLogger.logEvent("NET", "onLost net=${network.networkHandle} running=$isRunning")
                }
            }
        }
        try {
            cm.registerDefaultNetworkCallback(cb)
            networkCallback = cb
        } catch (t: Throwable) {
            Log.w(TAG, "Failed to register network change guard", t)
        }
    }

    private fun handleNetworkAvailable(cm: ConnectivityManager, network: Network) {
        val caps = cm.getNetworkCapabilities(network)
        if (caps != null && caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) {
            return
        }
        val netId = network.networkHandle
        underlyingNetwork = network
        updateTransportFromCapabilities(caps)
        FieldTestLogger.logEvent(
            "NET",
            "onAvailable net=$netId prev=$lastNetworkId transport=$activeTransportLabel " +
                "wifi=$isWifiActive captive=$captivePortalDetected dnsCount=${detectLocalDnsIpv4s().size}"
        )
        if (lastNetworkId != -1L && lastNetworkId != netId && isRunning) {
            Log.i(TAG, "Network changed ($lastNetworkId -> $netId), refreshing Rust caches & ISP profile")
            if (SieveNative.ensureLoaded()) {
                SieveNative.nativeOnNetworkChanged()
                pushEffectiveConfigToRust()
                updateNotification()
                triggerBackgroundWifiAuditIfNeeded()
            }
        }
        lastNetworkId = netId
    }

    private fun handleCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
        if (!isRunning) return
        val prevWifi = isWifiActive
        val prevPortal = captivePortalDetected
        val prevSsid = currentWifiSsid
        if (!updateTransportFromCapabilities(caps)) return
        underlyingNetwork = network
        if ((prevWifi != isWifiActive || prevPortal != captivePortalDetected || prevSsid != currentWifiSsid) && SieveNative.ensureLoaded()) {
            FieldTestLogger.logEvent(
                "NET",
                "onCapabilitiesChanged wifi=$prevWifi->$isWifiActive captive=$prevPortal->$captivePortalDetected ssidChanged=${prevSsid != currentWifiSsid} transport=$activeTransportLabel"
            )
            pushEffectiveConfigToRust()
            updateNotification()
            if (autoBankingShieldActive && (!prevWifi || prevSsid != currentWifiSsid)) {
                triggerBackgroundWifiAuditIfNeeded()
            }
        }
    }

    private fun unregisterNetworkChangeGuard() {
        val cb = networkCallback ?: return
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        try {
            cm?.unregisterNetworkCallback(cb)
        } catch (_: Throwable) {
        }
        networkCallback = null
    }

    override fun onRevoke() {
        FieldTestLogger.logEvent("VPN", "onRevoke called by Android OS")
        stopVpnInternal()
        super.onRevoke()
    }

    override fun onDestroy() {
        FieldTestLogger.logEvent("VPN", "onDestroy")
        stopVpnInternal()
        super.onDestroy()
    }

    private fun requestTileAndWidgetRefresh() {
        try {
            TileService.requestListeningState(
                this,
                ComponentName(this, SieveTileService::class.java)
            )
        } catch (_: Throwable) {
        }
        try {
            SieveWidgetProvider.updateAllWidgets(this)
        } catch (_: Throwable) {
        }
    }

    private fun triggerBackgroundWifiAuditIfNeeded() {
        val cfg = SievePrefs.load(this)
        if (!isWifiActive) return
        if (!autoBankingShieldActive && !cfg.publicWifiShieldEnabled) return
        Thread({
            try {
                if (!SieveNative.ensureLoaded()) return@Thread
                val audit = WifiSecurityAuditModel.fromJson(SieveNative.nativeAuditWifiSecurityJson())
                latestWifiAudit = audit
                if (audit.riskLevel == "danger") {
                    showThreatAlertNotification(audit.summary)
                }
            } catch (_: Throwable) {
            }
        }, "sieve-wifi-audit").start()
    }

    private fun showThreatAlertNotification(message: String) {
        val mgr = getSystemService(NotificationManager::class.java) ?: return
        val openIntent = PendingIntent.getActivity(
            this,
            2,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val alert = NotificationCompat.Builder(this, THREAT_CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_sieve_tile)
            .setContentTitle("Sieve Wi-Fi Güvenlik Uyarısı")
            .setContentText(message)
            .setStyle(NotificationCompat.BigTextStyle().bigText(message))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(openIntent)
            .build()
        try {
            mgr.notify(THREAT_NOTIFICATION_ID, alert)
        } catch (_: SecurityException) {
        }
    }

    private fun createNotificationChannel() {
        val mgr = getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Sieve Koruma Durumu",
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = "Yerel DPI & Şifreli DNS geçidi aktifken gösterilir."
            setShowBadge(false)
        }
        val threatChannel = NotificationChannel(
            THREAT_CHANNEL_ID,
            "Wi-Fi Güvenlik Uyarıları",
            NotificationManager.IMPORTANCE_HIGH
        ).apply {
            description = "Halka açık Wi-Fi ağlarında MITM / sahte sertifika algılandığında uyarır."
        }
        mgr.createNotificationChannel(channel)
        mgr.createNotificationChannel(threatChannel)
    }

    private fun updateNotification(liveLine: String? = null, cfg: AndroidConfigModel? = null) {
        val mgr = getSystemService(NotificationManager::class.java) ?: return
        try {
            mgr.notify(NOTIFICATION_ID, buildNotification(liveLine, cfg))
        } catch (_: SecurityException) {
        }
    }

    private fun buildNotification(liveLine: String? = null, cfg: AndroidConfigModel? = null): Notification {
        val effectiveCfg = cfg ?: cachedConfig ?: SievePrefs.load(this).also { cachedConfig = it }
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val stopIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, SieveVpnService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        val defaultText = buildList {
            add(
                when {
                    effectiveCfg.kykMode || autoKykActive -> "KYK/GSBWiFi"
                    autoEduroamActive -> "Eduroam"
                    else -> "DPI + DoH"
                }
            )
            if (autoBankingShieldActive) add("Banka Kalkanı")
            if (effectiveCfg.ipv6Enabled) add("IPv6")
            if (effectiveCfg.adBlockEnabled) add("Reklam Engel")
            if (effectiveCfg.hotspotProxyEnabled) add("LAN:${effectiveCfg.hotspotProxyPort}")
        }.joinToString(" • ")

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_sieve_tile)
            .setContentTitle("Sieve Aktif · $activeTransportLabel")
            .setContentText(liveLine ?: defaultText)
            .setOngoing(true)
            .setSilent(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openIntent)
            .addAction(0, "Durdur", stopIntent)
            .build()
    }

    private fun formatRate(bytesPerSec: Long): String {
        return when {
            bytesPerSec >= 1024 * 1024 -> String.format(Locale.US, "%.1f MB/s", bytesPerSec / (1024.0 * 1024.0))
            bytesPerSec >= 1024 -> "${bytesPerSec / 1024} KB/s"
            else -> "$bytesPerSec B/s"
        }
    }
}
