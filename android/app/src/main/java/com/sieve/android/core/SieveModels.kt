package com.sieve.android.core

import org.json.JSONArray
import org.json.JSONObject

val DEFAULT_SPLIT_DNS_SUFFIXES: List<String> = listOf(
    "local", "lan", "internal", "home.arpa", "corp"
)

data class DomainGroupModel(
    val id: String,
    val name: String,
    val enabled: Boolean = true,
    val alwaysRelay: Boolean = false,
    val domains: List<String> = emptyList(),
    val note: String = "",
) {
    fun toJsonObject(): JSONObject {
        val o = JSONObject()
        o.put("id", id)
        o.put("name", name)
        o.put("enabled", enabled)
        o.put("always_relay", alwaysRelay)
        o.put("domains", JSONArray(domains))
        o.put("note", note)
        return o
    }

    companion object {
        fun fromJsonObject(o: JSONObject): DomainGroupModel? {
            val name = o.optString("name", "").trim()
            val id = o.optString("id", "").trim().ifEmpty {
                name.lowercase().replace(Regex("[^a-z0-9_-]+"), "_").trim('_').ifEmpty {
                    "grp_${System.currentTimeMillis()}"
                }
            }
            if (name.isEmpty() && id.isEmpty()) return null
            val domArr = o.optJSONArray("domains")
            val doms = buildList {
                if (domArr != null) {
                    val seen = HashSet<String>()
                    for (i in 0 until domArr.length()) {
                        if (size >= 200) break
                        val d = domArr.optString(i, "").trim().lowercase()
                        if (d.isNotEmpty() && d.length <= 253 && d.none { it.code < 0x20 || it.code == 0x7F }) {
                            if (seen.add(d)) add(d)
                        }
                    }
                }
            }
            return DomainGroupModel(
                id = id.take(64),
                name = name.ifEmpty { id }.take(80),
                enabled = o.optBoolean("enabled", true),
                alwaysRelay = o.optBoolean("always_relay", false),
                domains = doms,
                note = o.optString("note", "").trim().take(200),
            )
        }
    }
}

data class MissingCdnCandidateModel(
    val domain: String,
    val status: String, // "blocked_by_dpi" | "failed_or_reset" | "open"
    val recommended: Boolean,
    val strategy: String?,
    val detail: String,
) {
    companion object {
        fun listFromJson(json: String): List<MissingCdnCandidateModel> {
            return try {
                val arr = JSONArray(json)
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.optJSONObject(i) ?: continue
                        val dom = o.optString("domain", "").trim()
                        if (dom.isEmpty()) continue
                        add(
                            MissingCdnCandidateModel(
                                domain = dom,
                                status = o.optString("status", "open"),
                                recommended = o.optBoolean("recommended", false),
                                strategy = if (o.isNull("strategy")) null else o.optString("strategy").ifBlank { null },
                                detail = o.optString("detail", ""),
                            )
                        )
                    }
                }
            } catch (_: Throwable) {
                emptyList()
            }
        }
    }
}

data class AndroidConfigModel(
    val operationMode: String = "smart_auto",       // "smart_auto" | "whitelist_only"
    val ispPreset: String = "auto",                 // active fallback / manual ISP preset
    val wifiIspPreset: String = "auto",             // per-network Wi-Fi ISP preset
    val mobileIspPreset: String = "auto",           // per-network 4.5G/5G ISP preset
    val bypassMode: String = "balanced",            // "turbo" | "balanced" | "strong"
    val dohProvider: String = "auto",               // "auto" | "cloudflare" | "google" | "ad_guard" | "ad_guard_ad_block" | "open_dns" | "custom"
    val customDohUrl: String = "",
    val adBlockEnabled: Boolean = true,
    val kykMode: Boolean = false,
    val autoKykDetect: Boolean = true,
    val eduroamGamingMode: Boolean = false,
    val blockQuic: Boolean = true,
    val ipv6Enabled: Boolean = true,
    val bootAutoStart: Boolean = false,
    val showStatusNotification: Boolean = true,
    val liveNotificationStats: Boolean = true,
    val appRoutingMode: String = "exclude_selected",// "exclude_selected" | "include_only"
    val enabledPackIds: List<String> = emptyList(),
    val customDomains: List<String> = emptyList(),
    val socialMediaCrisisMode: Boolean = false,
    val customGroups: List<DomainGroupModel> = emptyList(),
    val splitDnsSuffixes: List<String> = DEFAULT_SPLIT_DNS_SUFFIXES,
    val adblockWhitelist: List<String> = emptyList(),
    val adblockCustomBlock: List<String> = emptyList(),
    val excludedPackages: List<String> = emptyList(),
    val includedPackages: List<String> = emptyList(),
    val hotspotProxyEnabled: Boolean = false,
    val hotspotProxyPort: Int = 8080,
    // Public Wi-Fi & Bank Shield
    val publicWifiShieldEnabled: Boolean = true,
    val bankSafeDnsEnabled: Boolean = true,
    val strictHttpsPublicWifi: Boolean = true,
    val trustedWifiSsids: List<String> = emptyList(),
    // BYO Privacy Tunnel (VLESS / HTTPS / HTTP / SOCKS5)
    val upstreamTunnelEnabled: Boolean = false,
    val upstreamTunnelUrl: String = "",
    val upstreamTunnelMode: String = "all_except_gov", // "all_except_gov" | "banks_only" | "fallback_only"
    val themeMode: String = "bykyo",                // "bykyo" | "dark" | "amoled" | "light" | "emerald" | "crimson" | "violet" | "ocean" | "sunset"
    val language: String = "system",                // "system" | "tr" | "en" | "ar" | "ru"
    val diagnosticLogsEnabled: Boolean = true,      // Privacy-focused local diagnostic logging
) {
    fun toRustJson(
        effectiveIspOverride: String? = null,
        effectiveKykOverride: Boolean? = null,
        campusEduroamMode: Boolean = false,
        eduroamGamingOverride: Boolean? = null,
        hotspotBindIp: String = "",
        hotspotPrefixLen: Int = 24,
        hotspotBindSubnets: List<Pair<String, Int>> = emptyList(),
        isPublicWifiActive: Boolean = false,
        publicWifiShieldOverride: Boolean? = null,
        bankSafeDnsOverride: Boolean? = null,
        localDnsServers: List<String> = emptyList(),
    ): String {
        val obj = JSONObject()
        obj.put("operation_mode", operationMode)
        obj.put("isp_preset", effectiveIspOverride ?: ispPreset)
        obj.put("bypass_mode", bypassMode)
        obj.put("doh_provider", dohProvider)
        obj.put("custom_doh_url", customDohUrl)
        obj.put("ad_block_enabled", adBlockEnabled)
        obj.put("kyk_mode", effectiveKykOverride ?: kykMode)
        obj.put("campus_eduroam_mode", campusEduroamMode)
        obj.put("eduroam_gaming_mode", eduroamGamingOverride ?: eduroamGamingMode)
        obj.put("block_quic", blockQuic)
        obj.put("ipv6_enabled", ipv6Enabled)
        obj.put("enabled_pack_ids", JSONArray(enabledPackIds))
        obj.put("custom_domains", JSONArray(customDomains))
        obj.put("social_media_crisis_mode", socialMediaCrisisMode)
        val groupsArr = JSONArray()
        for (g in customGroups) {
            groupsArr.put(g.toJsonObject())
        }
        obj.put("custom_groups", groupsArr)
        obj.put("split_dns_suffixes", JSONArray(splitDnsSuffixes))
        obj.put("adblock_whitelist", JSONArray(adblockWhitelist))
        obj.put("adblock_custom_block", JSONArray(adblockCustomBlock))
        obj.put("hotspot_proxy_enabled", hotspotProxyEnabled)
        obj.put("hotspot_proxy_port", hotspotProxyPort)
        obj.put("hotspot_bind_ip", hotspotBindIp)
        obj.put("hotspot_prefix_len", hotspotPrefixLen.coerceIn(8, 30))
        val subArr = JSONArray()
        for ((ip, prefix) in hotspotBindSubnets) {
            if (ip.isNotBlank()) {
                subArr.put("$ip/${prefix.coerceIn(8, 30)}")
            }
        }
        obj.put("hotspot_bind_subnets", subArr)
        obj.put("local_dns_servers", JSONArray(localDnsServers))
        obj.put("public_wifi_shield_enabled", publicWifiShieldOverride ?: publicWifiShieldEnabled)
        obj.put("bank_safe_dns_enabled", bankSafeDnsOverride ?: bankSafeDnsEnabled)
        obj.put("strict_https_public_wifi", strictHttpsPublicWifi)
        obj.put("is_public_wifi_active", isPublicWifiActive)
        obj.put("upstream_tunnel_enabled", upstreamTunnelEnabled)
        obj.put("upstream_tunnel_url", upstreamTunnelUrl)
        obj.put("upstream_tunnel_mode", upstreamTunnelMode)
        return obj.toString()
    }
}

data class CompactStatsModel(
    val running: Boolean = false,
    val bypassedCount: Long = 0,
    val adsBlocked: Long = 0,
    val threatsBlocked: Long = 0,
    val txBytes: Long = 0,
    val rxBytes: Long = 0,
    val avgLatencyMs: Long = 0,
) {
    companion object {
        fun fromJson(json: String): CompactStatsModel {
            return try {
                val o = JSONObject(json)
                CompactStatsModel(
                    running = o.optBoolean("running", false),
                    bypassedCount = o.optLong("bypassed_count", 0),
                    adsBlocked = o.optLong("ads_blocked", 0),
                    threatsBlocked = o.optLong("threats_blocked", 0),
                    txBytes = o.optLong("tx_bytes", 0),
                    rxBytes = o.optLong("rx_bytes", 0),
                    avgLatencyMs = o.optLong("avg_latency_ms", 0),
                )
            } catch (_: Throwable) {
                CompactStatsModel()
            }
        }
    }
}

data class LiveTrafficItem(
    val seq: Long,
    val time: String,
    val domain: String,
    val action: String,
    val strategy: String,
    val latencyMs: Long,
)

data class EngineStatusModel(
    val running: Boolean = false,
    val bypassedCount: Long = 0,
    val adsBlocked: Long = 0,
    val threatsBlocked: Long = 0,
    val dnsQueries: Long = 0,
    val activeConnections: Int = 0,
    val learnedStrategies: Int = 0,
    val avgLatencyMs: Long = 0,
    val txBytes: Long = 0,
    val rxBytes: Long = 0,
    val hotspotProxyRunning: Boolean = false,
    val hotspotProxyPort: Int = 8080,
    val publicWifiShieldActive: Boolean = false,
    val upstreamTunnelActive: Boolean = false,
    val kykMode: Boolean = false,
    val adBlockEnabled: Boolean = true,
    val dohProvider: String = "Otomatik (En Hızlı)",
    val operationMode: String = "Akıllı Otomatik",
    val recentTraffic: List<LiveTrafficItem> = emptyList(),
    val recentLogs: List<String> = emptyList(),
) {
    companion object {
        fun fromJson(json: String): EngineStatusModel {
            return try {
                val o = JSONObject(json)
                val traffic = mutableListOf<LiveTrafficItem>()
                val tArr = o.optJSONArray("recent_traffic")
                if (tArr != null) {
                    for (i in 0 until tArr.length()) {
                        val it = tArr.getJSONObject(i)
                        traffic.add(
                            LiveTrafficItem(
                                seq = it.optLong("seq", 0),
                                time = it.optString("time", ""),
                                domain = it.optString("domain", ""),
                                action = it.optString("action", ""),
                                strategy = it.optString("strategy", ""),
                                latencyMs = it.optLong("latency_ms", 0),
                            )
                        )
                    }
                }
                val logs = mutableListOf<String>()
                val lArr = o.optJSONArray("recent_logs")
                if (lArr != null) {
                    for (i in 0 until lArr.length()) {
                        logs.add(lArr.optString(i, ""))
                    }
                }
                EngineStatusModel(
                    running = o.optBoolean("running", false),
                    bypassedCount = o.optLong("bypassed_count", 0),
                    adsBlocked = o.optLong("ads_blocked", 0),
                    threatsBlocked = o.optLong("threats_blocked", 0),
                    dnsQueries = o.optLong("dns_queries", 0),
                    activeConnections = o.optInt("active_connections", 0),
                    learnedStrategies = o.optInt("learned_strategies", 0),
                    avgLatencyMs = o.optLong("avg_latency_ms", 0),
                    txBytes = o.optLong("tx_bytes", 0),
                    rxBytes = o.optLong("rx_bytes", 0),
                    hotspotProxyRunning = o.optBoolean("hotspot_proxy_running", false),
                    hotspotProxyPort = o.optInt("hotspot_proxy_port", 8080),
                    publicWifiShieldActive = o.optBoolean("public_wifi_shield_active", false),
                    upstreamTunnelActive = o.optBoolean("upstream_tunnel_active", false),
                    kykMode = o.optBoolean("kyk_mode", false),
                    adBlockEnabled = o.optBoolean("ad_block_enabled", true),
                    dohProvider = o.optString("doh_provider", "Otomatik"),
                    operationMode = o.optString("operation_mode", "Akıllı Otomatik"),
                    recentTraffic = traffic,
                    recentLogs = logs,
                )
            } catch (_: Throwable) {
                EngineStatusModel()
            }
        }
    }
}

data class ServicePackModel(
    val id: String,
    val name: String,
    val category: String,
    val enabledByDefault: Boolean,
    val domains: List<String>,
) {
    companion object {
        fun listFromJson(json: String): List<ServicePackModel> {
            return try {
                val arr = JSONArray(json)
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.getJSONObject(i)
                        val doms = mutableListOf<String>()
                        val dArr = o.optJSONArray("domains")
                        if (dArr != null) {
                            for (j in 0 until dArr.length()) {
                                doms.add(dArr.optString(j, ""))
                            }
                        }
                        add(
                            ServicePackModel(
                                id = o.optString("id", ""),
                                name = o.optString("name", ""),
                                category = o.optString("category", "Genel"),
                                enabledByDefault = o.optBoolean("enabled", false),
                                domains = doms,
                            )
                        )
                    }
                }
            } catch (_: Throwable) {
                emptyList()
            }
        }
    }
}

data class DohPingModel(
    val name: String,
    val ok: Boolean,
    val latencyMs: Long,
)

data class HealthScanModel(
    val ispDnsPoisoned: Boolean = false,
    val ispDnsDetail: String = "",
    val ipv6DnsDetail: String = "",
    val fastestDoh: String? = null,
    val recommendedStrategy: String? = null,
    val strategyDetail: String = "",
    val elapsedMs: Long = 0,
    val dohPings: List<DohPingModel> = emptyList(),
) {
    companion object {
        fun fromJson(json: String): HealthScanModel {
            return try {
                val o = JSONObject(json)
                val pings = mutableListOf<DohPingModel>()
                val pArr = o.optJSONArray("doh_pings")
                if (pArr != null) {
                    for (i in 0 until pArr.length()) {
                        val p = pArr.getJSONObject(i)
                        pings.add(
                            DohPingModel(
                                name = p.optString("name", ""),
                                ok = p.optBoolean("ok", false),
                                latencyMs = p.optLong("latency_ms", 0),
                            )
                        )
                    }
                }
                HealthScanModel(
                    ispDnsPoisoned = o.optBoolean("isp_dns_poisoned", false),
                    ispDnsDetail = o.optString("isp_dns_detail", ""),
                    ipv6DnsDetail = o.optString("ipv6_dns_detail", ""),
                    fastestDoh = if (o.isNull("fastest_doh")) null else o.optString("fastest_doh"),
                    recommendedStrategy = if (o.isNull("recommended_strategy")) null else o.optString("recommended_strategy"),
                    strategyDetail = o.optString("strategy_detail", ""),
                    elapsedMs = o.optLong("elapsed_ms", 0),
                    dohPings = pings,
                )
            } catch (_: Throwable) {
                HealthScanModel(strategyDetail = "Tarama sonucu okunamadı.")
            }
        }
    }
}

data class DiagnoseResultModel(
    val input: String = "",
    val domain: String? = null,
    val success: Boolean = false,
    val status: String = "",
    val strategy: String? = null,
    val resolvedIp: String? = null,
    val latencyMs: Long = 0,
    val detail: String = "",
) {
    companion object {
        fun fromJson(json: String): DiagnoseResultModel {
            return try {
                val o = JSONObject(json)
                DiagnoseResultModel(
                    input = o.optString("input", ""),
                    domain = if (o.isNull("domain")) null else o.optString("domain"),
                    success = o.optBoolean("success", false),
                    status = o.optString("status", ""),
                    strategy = if (o.isNull("strategy")) null else o.optString("strategy"),
                    resolvedIp = if (o.isNull("resolved_ip")) null else o.optString("resolved_ip"),
                    latencyMs = o.optLong("latency_ms", 0),
                    detail = o.optString("detail", ""),
                )
            } catch (_: Throwable) {
                DiagnoseResultModel(status = "Test başarısız")
            }
        }
    }
}

data class InstalledAppInfo(
    val packageName: String,
    val label: String,
    val isSystem: Boolean,
    val isDefaultProtected: Boolean,
)

data class WifiSecurityAuditModel(
    val riskLevel: String = "safe", // "safe" | "caution" | "danger"
    val dnsHijackDetected: Boolean = false,
    val dnsDetail: String = "",
    val tlsMitmDetected: Boolean = false,
    val tlsDetail: String = "",
    val summary: String = "",
    val elapsedMs: Long = 0,
) {
    companion object {
        fun fromJson(json: String): WifiSecurityAuditModel {
            return try {
                val o = JSONObject(json)
                WifiSecurityAuditModel(
                    riskLevel = o.optString("risk_level", "safe"),
                    dnsHijackDetected = o.optBoolean("dns_hijack_detected", false),
                    dnsDetail = o.optString("dns_detail", ""),
                    tlsMitmDetected = o.optBoolean("tls_mitm_detected", false),
                    tlsDetail = o.optString("tls_detail", ""),
                    summary = o.optString("summary", ""),
                    elapsedMs = o.optLong("elapsed_ms", 0),
                )
            } catch (_: Throwable) {
                WifiSecurityAuditModel(summary = "Güvenlik denetimi okunamadı.")
            }
        }
    }
}

data class TunnelTestResultModel(
    val ok: Boolean = false,
    val protocol: String = "",
    val latencyMs: Long = 0,
    val detail: String = "",
) {
    companion object {
        fun fromJson(json: String): TunnelTestResultModel {
            return try {
                val o = JSONObject(json)
                TunnelTestResultModel(
                    ok = o.optBoolean("ok", false),
                    protocol = o.optString("protocol", ""),
                    latencyMs = o.optLong("latency_ms", 0),
                    detail = o.optString("detail", ""),
                )
            } catch (_: Throwable) {
                TunnelTestResultModel(detail = "Tünel testi okunamadı.")
            }
        }
    }
}
