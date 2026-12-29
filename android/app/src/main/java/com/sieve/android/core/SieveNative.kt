package com.sieve.android.core

object SieveNative {
    @Volatile
    private var loaded = false

    @Volatile
    private var initialized = false

    fun ensureLoaded(): Boolean {
        if (loaded) return true
        synchronized(this) {
            if (loaded) return true
            return try {
                System.loadLibrary("sieve_android")
                loaded = true
                true
            } catch (t: Throwable) {
                android.util.Log.e("SieveNative", "Failed to load libsieve_android.so", t)
                false
            }
        }
    }

    fun ensureInitialized(dataDir: String): Boolean {
        if (initialized) return true
        synchronized(this) {
            if (initialized) return true
            if (!ensureLoaded()) return false
            if (FieldTestLogger.isEnabled) FieldTestLogger.startEngineArchive()
            nativeInit(dataDir)
            initialized = true
            return true
        }
    }

    external fun nativeEnableFieldEvents()
    external fun nativeSetFieldEventsEnabled(enabled: Boolean)
    external fun nativeDrainFieldEvents(): String
    external fun nativeSetVpnService(service: Any?)
    external fun nativeInit(dataDir: String)
    external fun nativeStartVpn(tunFd: Int, configJson: String): Boolean
    external fun nativeStopVpn()
    external fun nativeUpdateConfig(configJson: String): Boolean
    external fun nativeOnNetworkChanged()
    external fun nativeGetStatusJson(): String
    external fun nativeGetCompactStatsJson(): String
    external fun nativeRunHealthScanJson(): String
    external fun nativeAuditWifiSecurityJson(): String
    external fun nativeTestUpstreamTunnelJson(url: String): String
    external fun nativeTestDomainJson(domain: String): String
    external fun nativeGetDefaultPacksJson(): String
    external fun nativeVlanStatus(): String
    external fun nativeVlanStartHost(name: String, port: Int, udp: Boolean): String
    external fun nativeVlanJoin(code: String): String
    external fun nativeVlanStop(): String
    external fun nativeRunDiscordDiag(): String
    external fun nativeClearLogs()
    external fun nativeScanMissingCdnsJson(windowSecs: Int): String
    external fun nativeGetStrategiesJson(): String
    external fun nativeResetStrategy(domain: String): Boolean
    external fun nativeResetAllStrategies(): Boolean
}
