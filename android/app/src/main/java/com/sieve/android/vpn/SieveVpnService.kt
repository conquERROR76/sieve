package com.sieve.android.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.VpnService
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.ParcelFileDescriptor
import android.service.quicksettings.TileService
import android.telephony.TelephonyManager
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.sieve.android.MainActivity
import com.sieve.android.R
import com.sieve.android.core.AndroidConfigModel
import com.sieve.android.core.CompactStatsModel
import com.sieve.android.core.DailyStatsStore
import com.sieve.android.core.EngineStatusModel
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.SieveNative
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.SieveStrings
import com.sieve.android.core.UpdateChecker
import com.sieve.android.core.WifiSecurityAuditModel
import com.sieve.android.widget.SieveWidgetProvider
import java.net.Inet4Address
import java.net.Inet6Address
import java.net.NetworkInterface
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

class SieveVpnService : VpnService() {

    companion object {
        private const val TAG = "SieveVpnService"
        private const val CHANNEL_ID = "sieve_vpn_channel"
        private const val SILENT_CHANNEL_ID = "sieve_vpn_silent_channel"
        private const val THREAT_CHANNEL_ID = "sieve_threat_channel"
        private const val NOTIFICATION_ID = 1001
        private const val THREAT_NOTIFICATION_ID = 1002
        private const val WIFI_AP_STATE_CHANGED_ACTION = "android.net.wifi.WIFI_AP_STATE_CHANGED"
        private const val CONFIG_UPDATE_DEBOUNCE_MS = 250L

        const val ACTION_START = "com.sieve.android.action.START"
        const val ACTION_STOP = "com.sieve.android.action.STOP"
        const val ACTION_UPDATE_CONFIG = "com.sieve.android.action.UPDATE_CONFIG"
        const val ACTION_REBUILD_TUN = "com.sieve.android.action.REBUILD_TUN"
        const val ACTION_NOTIFICATION_DISMISSED = "com.sieve.android.action.NOTIFICATION_DISMISSED"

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

        /** Grows on every network change, so a slow audit can tell that its network is gone. */
        @Volatile
        var networkEpoch: Int = 0
            private set

        private val auditLock = Any()

        private fun resetWifiAudit() = synchronized(auditLock) {
            networkEpoch++
            latestWifiAudit = null
        }

        /** Stores the result unless the network changed since [epoch] was read. */
        fun publishWifiAudit(epoch: Int, audit: WifiSecurityAuditModel): Boolean = synchronized(auditLock) {
            if (epoch != networkEpoch) return false
            latestWifiAudit = audit
            true
        }

        @Volatile
        var liveDownloadBps: Long = 0L
            private set

        @Volatile
        var liveUploadBps: Long = 0L
            private set

        @Volatile
        var isWifiClientConnected: Boolean = false
            private set

        @Volatile
        var connectedSinceMs: Long = 0L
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

        private fun isWifiClientActive(context: Context?): Boolean {
            if (context == null) return isWifiClientConnected
            return try {
                val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                    ?: return isWifiClientConnected
                @Suppress("DEPRECATION")
                cm.allNetworks.any { net ->
                    val caps = cm.getNetworkCapabilities(net)
                    caps != null &&
                        !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                        caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                        caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                }
            } catch (_: Throwable) {
                isWifiClientConnected
            }
        }

        private fun isHotspotApEnabled(context: Context?): Boolean {
            if (context == null) return false
            return try {
                val wm = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                    ?: return false
                val method = wm.javaClass.getDeclaredMethod("isWifiApEnabled")
                method.isAccessible = true
                (method.invoke(wm) as? Boolean) == true
            } catch (_: Throwable) {
                false
            }
        }

        private fun isTypicalAndroidHotspotIp(ip: String): Boolean {
            // Common Android SoftAP / Tethering gateway IPs (never binds random public Wi-Fi client IPs)
            return ip == "192.168.43.1" ||
                ip == "192.168.49.1" ||
                ip == "192.168.137.1" ||
                ip == "192.168.42.129" ||
                ip.startsWith("192.168.43.") ||
                ip.startsWith("192.168.49.") ||
                (ip.startsWith("192.168.") && ip.endsWith(".1")) ||
                (ip.startsWith("10.") && ip.endsWith(".1"))
        }

        /**
         * Detects ALL active tethering/hotspot interfaces for BOTH:
         * 1) Cellular -> Mobile Hotspot (ap*, swlan*, softap*, rndis*, usb*, ncm*, wlan1/2, or wlan0 when Wi-Fi client is OFF & AP is ON)
         * 2) Wi-Fi -> Mobile Hotspot / Dual-STA+AP (ap*, ap_br_wlan*, swlan*, softap*, wlan1, wlan2, p2p-*)
         *
         * SECURITY INVARIANT: NEVER returns client wlan0 while Wi-Fi client is connected!
         */
        fun detectHotspotLanInterfaces(context: Context? = null): List<Pair<String, Int>> {
            val wifiClientOn = isWifiClientActive(context)
            val apEnabled = isHotspotApEnabled(context)
            val results = mutableListOf<Pair<String, Int>>()
            val seenIps = HashSet<String>()

            return try {
                val ifaces = NetworkInterface.getNetworkInterfaces() ?: return emptyList()
                val wlan0Candidates = mutableListOf<Pair<String, Int>>()

                for (ni in ifaces) {
                    if (!ni.isUp || ni.isLoopback) continue
                    val name = ni.name.lowercase(Locale.ROOT)

                    val isDedicatedHotspotIface = name.startsWith("ap") ||
                        name.startsWith("swlan") ||
                        name.startsWith("softap") ||
                        name.startsWith("rndis") ||
                        name.startsWith("usb") ||
                        name.startsWith("ncm") ||
                        name.startsWith("tether") ||
                        name.startsWith("p2p-") ||
                        name == "bt-pan" ||
                        name == "wlan1" ||
                        name == "wlan2"

                    val isPossibleCellularApWlan0 = !wifiClientOn && name == "wlan0"

                    if (!isDedicatedHotspotIface && !isPossibleCellularApWlan0) continue

                    for (ia in ni.interfaceAddresses) {
                        val addr = ia.address
                        if (addr is Inet4Address && !addr.isLoopbackAddress) {
                            val ip = addr.hostAddress ?: continue
                            val prefix = ia.networkPrefixLength.toInt().coerceIn(8, 30)
                            if (isDedicatedHotspotIface) {
                                if (seenIps.add(ip)) {
                                    results.add(ip to prefix)
                                }
                            } else if (isPossibleCellularApWlan0 && (apEnabled || isTypicalAndroidHotspotIp(ip))) {
                                wlan0Candidates.add(ip to prefix)
                            }
                        }
                    }
                }

                // Include wlan0 SoftAP candidate ONLY when Wi-Fi client is OFF (Cellular -> Hotspot)
                if (!wifiClientOn) {
                    for (cand in wlan0Candidates) {
                        if (seenIps.add(cand.first)) {
                            results.add(cand)
                        }
                    }
                }
                results
            } catch (_: Throwable) {
                emptyList()
            }
        }

        fun detectHotspotLanInterface(context: Context? = null): Pair<String, Int>? {
            return detectHotspotLanInterfaces(context).firstOrNull()
        }

        fun detectLocalLanIpv4(context: Context? = null): String {
            return detectHotspotLanInterface(context)?.first.orEmpty()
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
    private var hotspotApReceiver: BroadcastReceiver? = null
    private var statsExecutor: ScheduledExecutorService? = null
    private var configDebounceExecutor: ScheduledExecutorService? = null
    private var pendingConfigUpdate: ScheduledFuture<*>? = null
    private val configDebounceLock = Any()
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
        set(value) {
            val changed = field != value
            field = value
            if (changed) resetWifiAudit()
        }
    @Volatile
    private var cachedConfig: AndroidConfigModel? = null
    @Volatile
    private var lastPushedConfigJson: String = ""
    @Volatile
    private var hasPublishedInitialStats: Boolean = false
    @Volatile
    private var lastPublishedBypassed: Long = -1L
    @Volatile
    private var lastPublishedAds: Long = -1L
    @Volatile
    private var lastHeartbeatMs: Long = 0L
    @Volatile
    private var lastHotspotSignature: String = ""
    @Volatile
    private var notificationDismissedByUser: Boolean = false
    @Volatile
    private var isInForeground: Boolean = false
    @Volatile
    private var isShowingMinimalNotification: Boolean = false
    @Volatile
    private var lastKnownLocalDns: List<String> = emptyList()
    private val hotspotSyncPending = java.util.concurrent.atomic.AtomicBoolean(false)
    private val wifiAuditRunning = java.util.concurrent.atomic.AtomicBoolean(false)
    @Volatile
    private var tunIpv6EnabledActual: Boolean = false
    @Volatile
    private var underlyingHasIpv4: Boolean = true
    @Volatile
    private var underlyingHasGlobalIpv6: Boolean = false
    private val trackedPhysicalNetworks = java.util.Collections.synchronizedSet(LinkedHashSet<Network>())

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
            ACTION_NOTIFICATION_DISMISSED -> {
                // Swiping away the notification MUST NEVER stop VPN or cut internet!
                // Keep foreground with minimal silent notification so Android 15 never freezes sockets.
                notificationDismissedByUser = true
                if (isRunning) {
                    syncNotificationState()
                }
                return START_STICKY
            }
            ACTION_UPDATE_CONFIG -> {
                if (isRunning && SieveNative.ensureLoaded()) {
                    scheduleDebouncedConfigUpdate()
                }
                return START_STICKY
            }
            ACTION_REBUILD_TUN -> {
                if (isRunning) {
                    FieldTestLogger.logEvent("VPN", "ACTION_REBUILD_TUN restarting tunnel")
                    // Leaving the foreground here would forbid re-entering it from the background (API 31+).
                    stopVpnInternal(keepForeground = true)
                    startVpnInternal()
                }
                return START_STICKY
            }
            else -> {
                // Idempotent start: don't tear down an already healthy VPN tunnel on duplicate START
                if (isRunning && tunInterface != null && intent?.action == ACTION_START) {
                    val cfg = SievePrefs.load(this)
                    cachedConfig = cfg
                    syncNotificationState(cfg = cfg)
                    return START_STICKY
                }
                startVpnInternal()
                return START_STICKY
            }
        }
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        // Android 14+ specialUse foreground timeout guard: detach foreground gracefully
        // instead of crashing the service and leaving a dead TUN interface.
        FieldTestLogger.logEvent("VPN", "onTimeout startId=$startId fgsType=$fgsType — detaching foreground safely")
        detachForegroundSafely()
    }

    private fun startForegroundSafely(notification: Notification) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
                )
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
            isInForeground = true
        } catch (t: Throwable) {
            Log.w(TAG, "startForegroundSafely failed", t)
        }
    }

    private fun detachForegroundSafely() {
        try {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } catch (_: Throwable) {
        }
        try {
            val mgr = getSystemService(NotificationManager::class.java)
            mgr?.cancel(NOTIFICATION_ID)
        } catch (_: Throwable) {
        }
        isInForeground = false
    }

    private fun scheduleDebouncedConfigUpdate() {
        synchronized(configDebounceLock) {
            pendingConfigUpdate?.cancel(false)
            val exec = configDebounceExecutor ?: Executors.newSingleThreadScheduledExecutor { r ->
                Thread(r, "sieve-cfg-debounce").apply { isDaemon = true }
            }.also { configDebounceExecutor = it }
            pendingConfigUpdate = exec.schedule({
                if (!isRunning || !SieveNative.ensureLoaded()) return@schedule
                try {
                    val cfg = SievePrefs.load(this@SieveVpnService)
                    cachedConfig = cfg
                    if (cfg.showStatusNotification) {
                        notificationDismissedByUser = false
                    }
                    pushEffectiveConfigToRust(force = false)
                    syncNotificationState(cfg = cfg)
                } catch (t: Throwable) {
                    Log.w(TAG, "Debounced config update failed", t)
                }
            }, CONFIG_UPDATE_DEBOUNCE_MS, TimeUnit.MILLISECONDS)
        }
    }

    private fun applyUnderlyingNetwork(net: Network?) {
        try {
            setUnderlyingNetworks(if (net != null) arrayOf(net) else null)
        } catch (t: Throwable) {
            Log.w(TAG, "setUnderlyingNetworks failed", t)
        }
    }

    private fun syncNotificationState(liveLine: String? = null, cfg: AndroidConfigModel? = null) {
        val effectiveCfg = cfg ?: cachedConfig ?: SievePrefs.load(this).also { cachedConfig = it }
        // CRITICAL (Android 15 / ColorOS): While VPN is running, NEVER call stopForeground / detachForegroundSafely!
        // Dropping foreground triggers OS background network freeze. Use minimal IMPORTANCE_MIN notification instead.
        val useMinimal = !effectiveCfg.showStatusNotification || notificationDismissedByUser
        if (useMinimal) {
            if (isInForeground && isShowingMinimalNotification) {
                return
            }
            val minimal = buildMinimalSilentNotification(effectiveCfg)
            if (!isInForeground) {
                startForegroundSafely(minimal)
            } else {
                val mgr = getSystemService(NotificationManager::class.java) ?: return
                try {
                    mgr.notify(NOTIFICATION_ID, minimal)
                } catch (_: SecurityException) {
                }
            }
            isShowingMinimalNotification = true
            return
        }
        val notif = buildNotification(liveLine, effectiveCfg)
        if (!isInForeground) {
            startForegroundSafely(notif)
        } else {
            val mgr = getSystemService(NotificationManager::class.java) ?: return
            try {
                mgr.notify(NOTIFICATION_ID, notif)
            } catch (_: SecurityException) {
            }
        }
        isShowingMinimalNotification = false
    }

    private fun detectUnderlyingIpFamilies(net: Network?): Pair<Boolean, Boolean> {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return true to false
        val target = net ?: underlyingNetwork ?: return true to false
        return try {
            val lp = cm.getLinkProperties(target) ?: return true to false
            var hasV4 = false
            var hasGlobalV6 = false
            for (la in lp.linkAddresses) {
                val addr = la.address
                if (addr is Inet4Address && !addr.isLoopbackAddress && !addr.isAnyLocalAddress) {
                    hasV4 = true
                } else if (addr is Inet6Address && !addr.isLoopbackAddress && !addr.isLinkLocalAddress && !addr.isAnyLocalAddress) {
                    hasGlobalV6 = true
                }
            }
            if (!hasGlobalV6) {
                for (route in lp.routes) {
                    val dest = route.destination.address
                    if (route.isDefaultRoute && dest is Inet6Address && route.destination.prefixLength == 0) {
                        hasGlobalV6 = true
                        break
                    }
                }
            }
            if (!hasV4 && !hasGlobalV6) true to false else (hasV4 to hasGlobalV6)
        } catch (_: Throwable) {
            true to false
        }
    }

    private fun detectMobileCarrierPreset(): String {
        return try {
            val tm = getSystemService(Context.TELEPHONY_SERVICE) as? TelephonyManager ?: return "auto"
            val name = (tm.networkOperatorName.orEmpty() + " " + tm.simOperatorName.orEmpty())
                .lowercase(Locale.ROOT)
            when {
                name.contains("vodafone") -> "vodafone"
                name.contains("turkcell") || name.contains("superonline") -> "superonline"
                name.contains("telekom") || name.contains("avea") || name.contains("tt ") -> "turk_telecom"
                else -> "auto"
            }
        } catch (_: Throwable) {
            "auto"
        }
    }

    private fun detectLocalDnsIps(): List<String> {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return lastKnownLocalDns

        fun extractDns(net: Network?): List<String> {
            if (net == null) return emptyList()
            return try {
                val lp = cm.getLinkProperties(net) ?: return emptyList()
                val v4 = lp.dnsServers
                    .filterIsInstance<Inet4Address>()
                    .filter { !it.isLoopbackAddress && !it.isAnyLocalAddress }
                    .mapNotNull { it.hostAddress }
                    .filter { it != "10.10.0.1" }
                val v6 = lp.dnsServers
                    .filterIsInstance<Inet6Address>()
                    .filter { !it.isLoopbackAddress && !it.isLinkLocalAddress && !it.isAnyLocalAddress }
                    .mapNotNull { it.hostAddress?.substringBefore('%') }
                    .filter { !it.equals("fd00:51e7::1", ignoreCase = true) }
                (v4 + v6).distinct()
            } catch (_: Throwable) {
                emptyList()
            }
        }

        val fromUnderlying = extractDns(underlyingNetwork)
        if (fromUnderlying.isNotEmpty()) {
            lastKnownLocalDns = fromUnderlying
            return fromUnderlying
        }

        // Fallback: scan all active non-VPN internet networks (fixes dnsCnt=0 after config update)
        val fromAnyPhys = try {
            @Suppress("DEPRECATION")
            cm.allNetworks.firstNotNullOfOrNull { net ->
                val caps = cm.getNetworkCapabilities(net)
                if (caps != null &&
                    !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                    caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                ) {
                    // DNS discovery must not replace the transport chosen by the network guard.
                    extractDns(net).takeIf { it.isNotEmpty() }
                } else null
            }
        } catch (_: Throwable) {
            null
        }
        if (!fromAnyPhys.isNullOrEmpty()) {
            lastKnownLocalDns = fromAnyPhys
            return fromAnyPhys
        }
        return lastKnownLocalDns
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
            (isEduroam || cfg.eduroamGamingMode) && netIsp == "auto" && cfg.ispPreset == "auto" -> "gsb_wifi"
            netIsp != "auto" -> netIsp
            cfg.ispPreset != "auto" -> cfg.ispPreset
            !isWifiActive -> detectMobileCarrierPreset()
            else -> "auto"
        }
        val hotspotIfaces = if (cfg.hotspotProxyEnabled) detectHotspotLanInterfaces(this) else emptyList()
        val primaryHotspot = hotspotIfaces.firstOrNull()
        lastHotspotSignature = hotspotIfaces.joinToString(",") { "${it.first}/${it.second}" }
        val localDns = detectLocalDnsIps()
        FieldTestLogger.logEvent(
            "NET_POLICY",
            "wifi=$isWifiActive trustedWifi=$isTrusted autoBankShield=$autoBankMode autoEduroam=$isEduroam eduroamGame=${cfg.eduroamGamingMode} kyk=$effectiveKyk isp=$effectiveIsp hotspotCnt=${hotspotIfaces.size} dnsCnt=${localDns.size} v4=$underlyingHasIpv4 v6=$underlyingHasGlobalIpv6"
        )
        return cfg.toRustJson(
            effectiveIspOverride = effectiveIsp,
            effectiveKykOverride = effectiveKyk,
            campusEduroamMode = isEduroam,
            eduroamGamingOverride = cfg.eduroamGamingMode,
            hotspotBindIp = primaryHotspot?.first.orEmpty(),
            hotspotPrefixLen = primaryHotspot?.second ?: 24,
            hotspotBindSubnets = hotspotIfaces,
            isPublicWifiActive = effectivePublicWifiActive,
            publicWifiShieldOverride = effectiveShieldEnabled,
            bankSafeDnsOverride = effectiveBankSafeDns,
            localDnsServers = localDns,
        )
    }

    private fun pushEffectiveConfigToRust(force: Boolean = false) {
        val cfg = SievePrefs.load(this)
        cachedConfig = cfg
        val json = resolveEffectiveConfigJson(cfg)
        if (!force && json == lastPushedConfigJson) {
            return
        }
        lastPushedConfigJson = json
        SieveNative.nativeUpdateConfig(json)
    }

    private fun probeInitialNetworkState() {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        @Suppress("DEPRECATION")
        val physNet = selectBestPhysicalNetwork(cm, cm.allNetworks.toList())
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
        if (caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) && !hasWifi && !hasCell && !hasEth) {
            return false
        }
        isWifiActive = hasWifi
        isWifiClientConnected = hasWifi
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
        val lang = currentAppLang()
        val ssidLower = currentWifiSsid?.lowercase(Locale.ROOT).orEmpty()
        activeTransportLabel = when {
            captivePortalDetected || ssidLower.contains("gsb") || ssidLower.contains("kyk") -> "KYK / GSBWiFi"
            ssidLower.contains("eduroam") -> "Eduroam"
            hasWifi -> "Wi-Fi"
            hasCell -> "4.5G / 5G"
            hasEth -> "Ethernet"
            else -> lang.pick("Ağ", "Network", "الشبكة", "Сеть")
        }
        return true
    }

    private fun currentAppLang(cfg: AndroidConfigModel? = null): com.sieve.android.core.AppLang {
        val c = cfg ?: cachedConfig ?: SievePrefs.load(this).also { cachedConfig = it }
        return SieveStrings.resolveLang(c.language)
    }

    private fun startVpnInternal() {
        // Call startForeground FIRST so Android 8+ never throws ForegroundServiceDidNotStartInTimeException
        val cfg = SievePrefs.load(this)
        cachedConfig = cfg
        notificationDismissedByUser = false
        probeInitialNetworkState()
        val initialNotif = if (cfg.showStatusNotification) {
            isShowingMinimalNotification = false
            buildNotification(cfg = cfg)
        } else {
            isShowingMinimalNotification = true
            buildMinimalSilentNotification(cfg)
        }
        startForegroundSafely(initialNotif)

        if (!SieveNative.ensureInitialized(filesDir.absolutePath)) {
            Log.e(TAG, "Rust native library could not be loaded.")
            detachForegroundSafely()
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

        val (hasV4, hasGlobalV6) = detectUnderlyingIpFamilies(underlyingNetwork)
        underlyingHasIpv4 = hasV4
        underlyingHasGlobalIpv6 = hasGlobalV6
        // Only advertise IPv6 TUN route/DNS when the underlying physical network actually supports IPv6
        // (or has no IPv4 at all). Prevents instant ENETUNREACH on IPv4-only mobile networks & e-Devlet!
        val enableTunIpv6 = cfg.ipv6Enabled && (hasGlobalV6 || !hasV4)
        tunIpv6EnabledActual = enableTunIpv6

        val builder = Builder().apply {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) setMetered(false) // follow the underlying network
        }
            .setSession("Sieve NetTools")
            .setMtu(1500)
            .addAddress("10.10.0.2", 24)
            .addRoute("0.0.0.0", 0)
            .addDnsServer("10.10.0.1")

        if (enableTunIpv6) {
            try {
                builder.addAddress("fd00:51e7::2", 64)
                builder.addRoute("::", 0)
                builder.addDnsServer("fd00:51e7::1")
            } catch (t: Throwable) {
                tunIpv6EnabledActual = false
                Log.w(TAG, "IPv6 TUN route setup skipped", t)
            }
        }

        var includeOnlyApplied = false
        if (cfg.appRoutingMode == "include_only") {
            for (pkg in cfg.includedPackages) {
                if (pkg.isBlank() || pkg == packageName || SievePrefs.GOV_PACKAGES.contains(pkg)) continue
                try {
                    builder.addAllowedApplication(pkg)
                    includeOnlyApplied = true
                } catch (_: Throwable) {
                }
            }
        }
        // Nothing selected (or none of it installed any more): every app stays protected except the
        // excluded ones, and the Apps tab says so.
        if (!includeOnlyApplied) {
            try {
                builder.addDisallowedApplication(packageName)
            } catch (t: Throwable) {
                Log.w(TAG, "Could not exclude self package", t)
            }
            val protectBanksThroughSieve = cfg.bankSafeDnsEnabled ||
                (cfg.upstreamTunnelEnabled && cfg.upstreamTunnelUrl.isNotBlank())
            val effectiveExcluded = buildSet {
                addAll(SievePrefs.GOV_PACKAGES)
                if (cfg.eduroamGamingMode) {
                    // Eduroam / Campus Gaming Mode: route games THROUGH Sieve (DoH + FortiGate DPI + BYO UDP tunnel)
                    addAll(cfg.excludedPackages.filterNot { SievePrefs.GAME_PACKAGES.contains(it) })
                } else {
                    addAll(cfg.excludedPackages)
                }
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
            detachForegroundSafely()
            stopSelf()
            return
        }

        tunInterface = pfd
        // Register VpnService with Rust so every outbound TCP/UDP/DoH/DoT socket calls VpnService.protect(fd)
        SieveNative.nativeSetVpnService(this)
        // Bind VPN sockets cleanly to the active physical network (Android 15+ requirement)
        applyUnderlyingNetwork(underlyingNetwork)
        val initialJson = resolveEffectiveConfigJson(cfg)
        lastPushedConfigJson = initialJson
        val ok = SieveNative.nativeStartVpn(pfd.fd, initialJson)
        if (!ok) {
            Log.e(TAG, "Rust TUN engine failed to start.")
            stopVpnInternal()
            stopSelf()
            return
        }

        isRunning = true
        connectedSinceMs = System.currentTimeMillis()
        lastSpeedTickMs = 0L
        lastTxBytes = -1L
        lastRxBytes = -1L
        liveDownloadBps = 0L
        liveUploadBps = 0L
        hasPublishedInitialStats = false
        lastPublishedBypassed = -1L
        lastPublishedAds = -1L
        lastHeartbeatMs = System.currentTimeMillis()
        registerNetworkChangeGuard()
        registerHotspotApReceiver()

        // Keep VPN in foreground at all times (uses silent minimal channel when showStatusNotification=false)
        syncNotificationState(cfg = cfg)

        requestTileAndWidgetRefresh()
        startStatsTicker()
        triggerBackgroundUpdateCheck(cfg)
        FieldTestLogger.logConfigSnapshot("VPN_START_CFG", cfg)
        FieldTestLogger.logEvent(
            "VPN",
            "STARTED mode=${cfg.appRoutingMode} ipv6Cfg=${cfg.ipv6Enabled} ipv6Tun=$tunIpv6EnabledActual " +
                "physV4=$underlyingHasIpv4 physV6=$underlyingHasGlobalIpv6 eduroamGame=${cfg.eduroamGamingMode} " +
                "transport=$activeTransportLabel showNotif=${cfg.showStatusNotification} autoKyk=$autoKykActive dnsCount=${detectLocalDnsIps().size}"
        )
        FieldTestLogger.syncPublicLogsAsync(this)
    }

    private fun triggerBackgroundUpdateCheck(cfg: AndroidConfigModel) {
        val lang = currentAppLang(cfg)
        Thread({
            try {
                Thread.sleep(4_000)
                if (!isRunning) return@Thread
                UpdateChecker.checkForUpdateAndNotifyIfNeeded(applicationContext, lang = lang)
            } catch (_: Throwable) {
            }
        }, "sieve-bg-update").apply { isDaemon = true }.start()
    }

    private fun registerHotspotApReceiver() {
        unregisterHotspotApReceiver()
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                if (!isRunning || intent?.action != WIFI_AP_STATE_CHANGED_ACTION) return
                val cfg = cachedConfig ?: return
                if (!cfg.hotspotProxyEnabled) return
                if (!hotspotSyncPending.compareAndSet(false, true)) return
                Thread({
                    try {
                        // Give Android 700ms to bring up the SoftAP IP address on ap0/swlan0/wlan0/wlan1
                        try {
                            Thread.sleep(700L)
                        } finally {
                            hotspotSyncPending.set(false)
                        }
                        if (isRunning && SieveNative.ensureLoaded()) {
                            pushEffectiveConfigToRust()
                            syncNotificationState()
                        }
                    } catch (_: Throwable) {
                    }
                }, "sieve-hotspot-sync").apply { isDaemon = true }.start()
            }
        }
        try {
            val filter = IntentFilter(WIFI_AP_STATE_CHANGED_ACTION)
            ContextCompat.registerReceiver(
                this,
                receiver,
                filter,
                ContextCompat.RECEIVER_EXPORTED
            )
            hotspotApReceiver = receiver
        } catch (t: Throwable) {
            Log.w(TAG, "Could not register WIFI_AP_STATE_CHANGED receiver", t)
        }
    }

    private fun unregisterHotspotApReceiver() {
        val r = hotspotApReceiver ?: return
        try {
            unregisterReceiver(r)
        } catch (_: Throwable) {
        }
        hotspotApReceiver = null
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

                // Dynamically monitor Hotspot interfaces (Cellular->Hotspot & Wi-Fi->Hotspot)
                if (cfg.hotspotProxyEnabled) {
                    val currentIfaces = detectHotspotLanInterfaces(this@SieveVpnService)
                    val sig = currentIfaces.joinToString(",") { "${it.first}/${it.second}" }
                    if (sig != lastHotspotSignature) {
                        FieldTestLogger.logEvent("HOTSPOT", "Interfaces changed: '$lastHotspotSignature' -> '$sig'")
                        pushEffectiveConfigToRust()
                        syncNotificationState(cfg = cfg)
                    }
                }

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
                        FieldTestLogger.logHeartbeat(
                            this@SieveVpnService,
                            full,
                            activeTransportLabel,
                            autoKykActive,
                            liveDownloadBps,
                            liveUploadBps
                        )
                    }
                }

                if (!countersChanged) {
                    liveUploadBps = 0L
                    liveDownloadBps = 0L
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
                liveUploadBps = upBps
                liveDownloadBps = downBps
                hasPublishedInitialStats = true
                lastTxBytes = st.txBytes
                lastRxBytes = st.rxBytes
                lastPublishedBypassed = st.bypassedCount
                lastPublishedAds = st.adsBlocked
                lastSpeedTickMs = now
                if (cfg.showStatusNotification && cfg.liveNotificationStats && !notificationDismissedByUser) {
                    val adWord = currentAppLang(cfg).pick("Reklam", "Ads", "إعلان", "Реклама")
                    syncNotificationState(
                        liveLine = "↓ ${formatRate(downBps)} ↑ ${formatRate(upBps)} · ${st.bypassedCount} TLS · ${st.adsBlocked} $adWord",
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

    private fun stopVpnInternal(keepForeground: Boolean = false) {
        val wasRunning = isRunning
        stopStatsTicker()
        unregisterHotspotApReceiver()
        unregisterNetworkChangeGuard()
        if (SieveNative.ensureLoaded()) {
            if (FieldTestLogger.isEnabled && wasRunning) {
                try {
                    val full = EngineStatusModel.fromJson(SieveNative.nativeGetStatusJson())
                    FieldTestLogger.logHeartbeat(
                        this,
                        full,
                        activeTransportLabel,
                        autoKykActive,
                        liveDownloadBps,
                        liveUploadBps
                    )
                    val uptimeSec = if (connectedSinceMs > 0L) (System.currentTimeMillis() - connectedSinceMs) / 1000L else 0L
                    FieldTestLogger.logEvent("VPN_STOP", "uptime=${uptimeSec}s transport=$activeTransportLabel")
                } catch (_: Throwable) {
                }
            }
            SieveNative.nativeStopVpn()
            SieveNative.nativeSetVpnService(null)
        }
        trackedPhysicalNetworks.clear()
        underlyingNetwork = null // nothing watches the network from here on
        try {
            tunInterface?.close()
        } catch (_: Throwable) {
        }
        tunInterface = null
        isRunning = false
        connectedSinceMs = 0L
        liveDownloadBps = 0L
        liveUploadBps = 0L
        autoKykActive = false
        autoEduroamActive = false
        autoBankingShieldActive = false
        isCurrentWifiTrusted = false
        currentWifiSsid = null
        lastHotspotSignature = ""
        lastPushedConfigJson = ""
        isShowingMinimalNotification = false
        applyUnderlyingNetwork(null)
        requestTileAndWidgetRefresh()
        if (!keepForeground) detachForegroundSafely()
        FieldTestLogger.syncPublicLogsAsync(this)
    }

    private fun registerNetworkChangeGuard() {
        unregisterNetworkChangeGuard()
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        val cb = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            object : ConnectivityManager.NetworkCallback(FLAG_INCLUDE_LOCATION_INFO) {
                override fun onAvailable(network: Network) = handleNetworkAvailable(cm, network)
                override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) =
                    handleCapabilitiesChanged(cm, network, caps)
                override fun onLost(network: Network) = handleNetworkLost(cm, network)
            }
        } else {
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = handleNetworkAvailable(cm, network)
                override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) =
                    handleCapabilitiesChanged(cm, network, caps)
                override fun onLost(network: Network) = handleNetworkLost(cm, network)
            }
        }
        try {
            // Track physical NON-VPN internet networks directly (registerDefaultNetworkCallback
            // delivers the VPN itself while VPN is up and misses Wi-Fi <-> 4.5G transitions!).
            val req = NetworkRequest.Builder()
                .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
                .build()
            cm.registerNetworkCallback(req, cb)
            networkCallback = cb
        } catch (t: Throwable) {
            Log.w(TAG, "Failed to register network change guard", t)
        }
    }

    private fun selectBestPhysicalNetwork(
        cm: ConnectivityManager,
        networks: List<Network> = synchronized(trackedPhysicalNetworks) { trackedPhysicalNetworks.toList() }
    ): Network? = networks.mapNotNull { network ->
        val caps = cm.getNetworkCapabilities(network) ?: return@mapNotNull null
        if (caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) ||
            !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) return@mapNotNull null
        val lan = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
        val validated = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
        val rank = when {
            lan && validated -> 0
            lan && !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL) -> 1
            validated && caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> 2
            else -> 3
        }
        network to rank
    }.minByOrNull { it.second }?.first

    private fun handleNetworkLost(cm: ConnectivityManager, network: Network) {
        trackedPhysicalNetworks.remove(network)
        if (underlyingNetwork == network) {
            val replacement = selectBestPhysicalNetwork(cm)
            underlyingNetwork = replacement
            applyUnderlyingNetwork(replacement)
            if (replacement == null) {
                isWifiActive = false
                isWifiClientConnected = false
            }
            if (replacement != null && isRunning) {
                val caps = cm.getNetworkCapabilities(replacement)
                updateTransportFromCapabilities(caps)
                val (v4, v6) = detectUnderlyingIpFamilies(replacement)
                underlyingHasIpv4 = v4
                underlyingHasGlobalIpv6 = v6
                if (SieveNative.ensureLoaded()) {
                    SieveNative.nativeOnNetworkChanged()
                    pushEffectiveConfigToRust(force = true)
                    syncNotificationState()
                }
            }
        }
    }

    private fun handleNetworkAvailable(cm: ConnectivityManager, network: Network) {
        val caps = cm.getNetworkCapabilities(network)
        if (caps != null && caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) {
            return
        }
        trackedPhysicalNetworks.add(network)
        val best = selectBestPhysicalNetwork(cm) ?: return
        val bestCaps = cm.getNetworkCapabilities(best) ?: caps
        val netId = best.networkHandle
        underlyingNetwork = best
        applyUnderlyingNetwork(best)
        updateTransportFromCapabilities(bestCaps)
        val (v4, v6) = detectUnderlyingIpFamilies(best)
        underlyingHasIpv4 = v4
        underlyingHasGlobalIpv6 = v6
        FieldTestLogger.logNetworkState(
            transport = activeTransportLabel,
            metered = bestCaps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) == false,
            validated = bestCaps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true,
            hasIpv4 = v4,
            hasIpv6 = v6,
            captivePortal = captivePortalDetected,
            autoKyk = autoKykActive,
            autoEduroam = autoEduroamActive,
            autoBankShield = autoBankingShieldActive,
            wifiTrusted = isCurrentWifiTrusted,
            underlyingCount = trackedPhysicalNetworks.size,
        )
        if (lastNetworkId != -1L && lastNetworkId != netId && isRunning) {
            Log.i(TAG, "Network changed ($lastNetworkId -> $netId), refreshing Rust caches & ISP profile")
            if (SieveNative.ensureLoaded()) {
                SieveNative.nativeOnNetworkChanged()
                pushEffectiveConfigToRust(force = true)
                syncNotificationState()
                triggerBackgroundWifiAuditIfNeeded()
            }
        }
        lastNetworkId = netId
    }

    private fun handleCapabilitiesChanged(cm: ConnectivityManager, network: Network, caps: NetworkCapabilities) {
        if (!isRunning) return
        if (caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) return
        trackedPhysicalNetworks.add(network)
        val best = selectBestPhysicalNetwork(cm) ?: return
        if (best != network && underlyingNetwork == best) return
        val prevWifi = isWifiActive
        val prevPortal = captivePortalDetected
        val prevSsid = currentWifiSsid
        if (!updateTransportFromCapabilities(cm.getNetworkCapabilities(best))) return
        if (underlyingNetwork != best) {
            underlyingNetwork = best
            applyUnderlyingNetwork(best)
            lastNetworkId = best.networkHandle
            if (SieveNative.ensureLoaded()) SieveNative.nativeOnNetworkChanged()
        }
        val (v4, v6) = detectUnderlyingIpFamilies(best)
        val ipFamilyChanged = (v4 != underlyingHasIpv4 || v6 != underlyingHasGlobalIpv6)
        underlyingHasIpv4 = v4
        underlyingHasGlobalIpv6 = v6
        if ((prevWifi != isWifiActive || prevPortal != captivePortalDetected || prevSsid != currentWifiSsid || ipFamilyChanged) && SieveNative.ensureLoaded()) {
            pushEffectiveConfigToRust(force = true)
            syncNotificationState()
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
        synchronized(configDebounceLock) {
            pendingConfigUpdate?.cancel(false)
            pendingConfigUpdate = null
            configDebounceExecutor?.shutdownNow()
            configDebounceExecutor = null
        }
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
        val epoch = networkEpoch
        if (underlyingNetwork == null) return
        if (!wifiAuditRunning.compareAndSet(false, true)) return
        Thread({
            try {
                if (!SieveNative.ensureLoaded()) return@Thread
                val audit = WifiSecurityAuditModel.fromJson(SieveNative.nativeAuditWifiSecurityJson())
                // A result for a network we already left must not be shown for the new one.
                if (publishWifiAudit(epoch, audit) && audit.riskLevel == "danger") {
                    showThreatAlertNotification(audit.summary)
                }
            } catch (_: Throwable) {
            } finally {
                wifiAuditRunning.set(false)
                if (isRunning && networkEpoch != epoch) triggerBackgroundWifiAuditIfNeeded()
            }
        }, "sieve-wifi-audit").start()
    }

    private fun showThreatAlertNotification(message: String) {
        val mgr = getSystemService(NotificationManager::class.java) ?: return
        val lang = currentAppLang()
        val openIntent = PendingIntent.getActivity(
            this,
            2,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val alert = NotificationCompat.Builder(this, THREAT_CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_sieve_tile)
            .setContentTitle(
                lang.pick(
                    "Sieve Wi-Fi Güvenlik Uyarısı",
                    "Sieve Wi-Fi Security Alert",
                    "تنبيه أمان الواي فاي من Sieve",
                    "Предупреждение безопасности Wi-Fi Sieve"
                )
            )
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
        val lang = currentAppLang()
        val channel = NotificationChannel(
            CHANNEL_ID,
            lang.pick("Sieve Koruma Durumu", "Sieve Protection Status", "حالة حماية Sieve", "Статус защиты Sieve"),
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = lang.pick(
                "Yerel DPI & Şifreli DNS geçidi aktifken gösterilir.",
                "Shown while the local DPI & encrypted DNS gateway is active.",
                "يظهر أثناء تشغيل بوابة DPI و DNS المشفر المحلية.",
                "Отображается, пока активен локальный шлюз DPI и шифрованного DNS."
            )
            setShowBadge(false)
        }
        val silentChannel = NotificationChannel(
            SILENT_CHANNEL_ID,
            lang.pick("Sieve Arka Plan Hizmeti", "Sieve Background Service", "خدمة Sieve في الخلفية", "Фоновая служба Sieve"),
            NotificationManager.IMPORTANCE_MIN
        ).apply {
            description = lang.pick(
                "Bildirim gizlendiğinde Android ağ bağlantısını canlı tutmak için sessiz servis kanalı.",
                "Minimal silent channel keeping VPN sockets alive when status notification is hidden.",
                "قناة صامتة تحافظ على نشاط اتصال VPN عند إخفاء إشعار الحالة.",
                "Тихий минимальный канал для поддержания VPN при скрытом уведомлении."
            )
            setShowBadge(false)
        }
        val threatChannel = NotificationChannel(
            THREAT_CHANNEL_ID,
            lang.pick("Wi-Fi Güvenlik Uyarıları", "Wi-Fi Security Alerts", "تنبيهات أمان الواي فاي", "Уведомления безопасности Wi-Fi"),
            NotificationManager.IMPORTANCE_HIGH
        ).apply {
            description = lang.pick(
                "Halka açık Wi-Fi ağlarında MITM / sahte sertifika algılandığında uyarır.",
                "Alerts when MITM or certificate spoofing is detected on public Wi-Fi.",
                "ينبه عند اكتشاف هجوم MITM أو شهادة مزيفة على شبكات الواي فاي العامة.",
                "Предупреждает об атаке MITM или подмене сертификата в публичном Wi-Fi."
            )
        }
        mgr.createNotificationChannel(channel)
        mgr.createNotificationChannel(silentChannel)
        mgr.createNotificationChannel(threatChannel)
    }

    private fun buildMinimalSilentNotification(cfg: AndroidConfigModel): Notification {
        val lang = currentAppLang(cfg)
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        return NotificationCompat.Builder(this, SILENT_CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_sieve_tile)
            .setContentTitle(lang.pick("Sieve Aktif", "Sieve Active", "Sieve نشط", "Sieve активен"))
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .setOngoing(true)
            .setSilent(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openIntent)
            .build()
    }

    private fun buildNotification(liveLine: String? = null, cfg: AndroidConfigModel? = null): Notification {
        val effectiveCfg = cfg ?: cachedConfig ?: SievePrefs.load(this).also { cachedConfig = it }
        val lang = currentAppLang(effectiveCfg)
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
        val dismissIntent = PendingIntent.getService(
            this,
            3,
            Intent(this, SieveVpnService::class.java).setAction(ACTION_NOTIFICATION_DISMISSED),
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
            if (autoBankingShieldActive) add(lang.pick("Banka Kalkanı", "Bank Shield", "درع البنوك", "Щит банков"))
            if (effectiveCfg.ipv6Enabled) add("IPv6")
            if (effectiveCfg.adBlockEnabled) add(lang.pick("Reklam Engel", "AdBlock", "مانع الإعلانات", "Реклама"))
            if (effectiveCfg.hotspotProxyEnabled && lastHotspotSignature.isNotBlank()) {
                add("Hotspot:${effectiveCfg.hotspotProxyPort}")
            }
        }.joinToString(" • ")

        val activeTitle = lang.pick(
            "Sieve Aktif · $activeTransportLabel",
            lang.formatText("Sieve Active · @0", "$activeTransportLabel"),
            "Sieve نشط · $activeTransportLabel",
            "Sieve активен · $activeTransportLabel"
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_sieve_tile)
            .setContentTitle(activeTitle)
            .setContentText(liveLine ?: defaultText)
            .setOngoing(true)
            .setSilent(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openIntent)
            .setDeleteIntent(dismissIntent)
            .addAction(0, lang.pick("Durdur", "Stop", "إيقاف", "Стоп"), stopIntent)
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
