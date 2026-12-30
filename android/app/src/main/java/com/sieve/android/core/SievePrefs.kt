package com.sieve.android.core

import android.content.Context
import androidx.core.content.edit
import org.json.JSONArray
import org.json.JSONObject
import java.net.InetAddress
import java.net.URI

object SievePrefs {
    private const val PREF_NAME = "sieve_android_prefs"
    private const val KEY_CONFIG = "config_v1"
    private const val KEY_SECRET_TUNNEL = "sec_tunnel_url_v1"
    private const val KEY_SECRET_DOH = "sec_custom_doh_v1"
    private const val KEY_ONBOARDING_DONE = "onboarding_done_v1"
    private const val MAX_TRUSTED_WIFI = 50

    val DEFAULT_ENABLED_PACK_IDS: List<String> = listOf("discord", "roblox", "mediafire", "gofile")

    private val VALID_OPERATION_MODES = setOf("smart_auto", "whitelist_only")
    private val VALID_ISP_PRESETS = setOf(
        "auto", "superonline", "turk_telecom", "turk_net",
        "vodafone", "kablonet", "millenicom", "gsb_wifi"
    )
    private val VALID_BYPASS_MODES = setOf("turbo", "balanced", "strong")
    private val VALID_DOH_PROVIDERS = setOf(
        "auto", "cloudflare", "google", "ad_guard", "ad_guard_ad_block", "open_dns", "custom"
    )
    private val VALID_ROUTING_MODES = setOf("exclude_selected", "include_only")
    private val VALID_TUNNEL_MODES = setOf("all_except_gov", "banks_only", "fallback_only")
    private val VALID_THEMES = setOf(
        "bykyo", "dark", "amoled", "light",
        "emerald", "crimson", "violet", "ocean", "sunset"
    )
    private val VALID_LANGUAGES = AppLang.entries.map { it.code }.toSet() + "system"
    private const val MAX_LIST_ENTRIES = 500
    private const val MAX_ENTRY_LEN = 253

    // e-Devlet & Kamu: HER ZAMAN doğrudan bağlanır, asla etkilenmez
    val GOV_PACKAGES: Set<String> = setOf(
        "tr.gov.turkiye.edevlet.kapisi",
        "tr.gov.turkiye.edevlet.kapisi.yurtdisi",
        "tr.gov.saglik.enabiz",
        "tr.gov.saglik.mhrs",
        "tr.gov.gib.ivd",
        "tr.gov.uyap.vatandas",
        "tr.gov.sgk.mobil",
        "tr.gov.icisleri.nvi.kimlikdogrulama",
        "tr.gov.nvi.kimlikdogrulama",
    )

    // Türk Bankaları & Fintek: Banka Kalkanı açıkken Şifreli DoH + Sıfır DPI (veya BYO Tünel) ile korunur
    val BANK_PACKAGES: Set<String> = setOf(
        "com.ziraat.ziraatmobil",
        "com.garanti.cepsubesi",
        "com.pozitron.iscep",
        "com.akbank.android.apps.akbank_direkt",
        "com.ykb.android",
        "com.vakifbank.mobile",
        "com.tmobtech.halkbank",
        "com.finansbank.mobile.cepsube",
        "com.enpara.mobile",
        "com.denizbank.mobildeniz",
        "com.teb",
        "com.kuveytturk.mobil",
        "com.ingbanktr.ingmobil",
        "com.papara.android",
        "com.turkcell.paycell",
        "com.nkolay.android",
        "com.getir.getirfinans",
    )

    // Popüler Online Oyunlar: Düşük ping için varsayılan hariç
    val GAME_PACKAGES: Set<String> = setOf(
        "com.tencent.ig",
        "com.pubg.krmobile",
        "com.riotgames.league.wildrift",
        "com.supercell.brawlstars",
        "com.supercell.clashroyale",
        "com.supercell.clashofclans",
        "com.mobile.legends",
        "com.activision.callofduty.shooter",
    )

    val DEFAULT_EXCLUDED_PACKAGES: Set<String> = GOV_PACKAGES + GAME_PACKAGES

    fun isOnboardingCompleted(context: Context): Boolean {
        val prefs = context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
        return prefs.getBoolean(KEY_ONBOARDING_DONE, false)
    }

    fun setOnboardingCompleted(context: Context, done: Boolean) {
        val prefs = context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
        prefs.edit { putBoolean(KEY_ONBOARDING_DONE, done) }
    }

    fun sanitizeSsid(raw: String?): String? {
        if (raw == null) return null
        var s = raw.trim()
        if (s.length >= 2 && s.startsWith("\"") && s.endsWith("\"")) {
            s = s.substring(1, s.length - 1).trim()
        }
        if (s.isEmpty() || s.length > 32) return null
        if (s.equals("<unknown ssid>", ignoreCase = true) || s.equals("0x", ignoreCase = true)) return null
        if (s.any { it.code < 0x20 || it.code == 0x7F }) return null
        return s
    }

    fun sanitizeSsidList(list: List<String>): List<String> {
        val seen = HashSet<String>()
        val out = ArrayList<String>()
        for (raw in list) {
            val clean = sanitizeSsid(raw) ?: continue
            val key = clean.lowercase()
            if (seen.add(key)) {
                out.add(clean)
                if (out.size >= MAX_TRUSTED_WIFI) break
            }
        }
        return out
    }

    fun load(
        context: Context,
        defaultPackIds: List<String> = DEFAULT_ENABLED_PACK_IDS,
    ): AndroidConfigModel {
        val prefs = context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
        val raw = prefs.getString(KEY_CONFIG, null)
            ?: return AndroidConfigModel(
                enabledPackIds = defaultPackIds,
                excludedPackages = DEFAULT_EXCLUDED_PACKAGES.toList().sorted(),
            )
        // Restore secrets from Android Keystore-encrypted prefs (migrate legacy plaintext if present)
        val encTunnel = prefs.getString(KEY_SECRET_TUNNEL, null)
        val encDoh = prefs.getString(KEY_SECRET_DOH, null)
        val base = fromBackupJson(
            withSecrets(raw, encTunnel?.let(SecretStore::decrypt), encDoh?.let(SecretStore::decrypt)),
            defaultPackIds,
        ) ?: AndroidConfigModel(
            enabledPackIds = defaultPackIds,
            excludedPackages = DEFAULT_EXCLUDED_PACKAGES.toList().sorted(),
        )
        // If legacy plaintext was inside config_v1, migrate immediately to SecretStore
        if ((encTunnel == null && base.upstreamTunnelUrl.isNotEmpty()) ||
            (encDoh == null && base.customDohUrl.isNotEmpty())
        ) {
            save(context, base)
        }
        return base
    }

    /**
     * Puts the decrypted URLs back before validation. The stored JSON has them stripped, and
     * [fromBackupJson] turns "custom DoH" and the tunnel off when their URL is empty.
     */
    internal fun withSecrets(raw: String, tunnelUrl: String?, dohUrl: String?): String = try {
        JSONObject(raw).apply {
            if (tunnelUrl != null) put("upstream_tunnel_url", tunnelUrl)
            if (dohUrl != null) put("custom_doh_url", dohUrl)
        }.toString()
    } catch (_: Throwable) {
        raw
    }

    /** For user-supplied files and QR text: unrelated JSON must not reset the settings. */
    fun fromImportedJson(raw: String): AndroidConfigModel? {
        val o = try {
            JSONObject(raw)
        } catch (_: Throwable) {
            return null
        }
        val known = if (o.has("schema")) {
            o.optString("schema") == "sieve-backup-v1"
        } else {
            // Windows config: these fields are always written. Every Android backup so far carries the schema.
            o.opt("isp_preset") is String && o.opt("doh_provider") is String &&
                (o.optJSONArray("profiles") != null || o.optJSONArray("custom_groups") != null)
        }
        return if (known) fromBackupJson(raw) else null
    }

    fun save(context: Context, cfg: AndroidConfigModel) {
        val prefs = context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
        val encTunnel = SecretStore.encrypt(cfg.upstreamTunnelUrl.trim())
        val encDoh = SecretStore.encrypt(cfg.customDohUrl.trim())
        // Strip secrets from config_v1 JSON when Keystore encryption succeeds
        val stripped = cfg.copy(
            upstreamTunnelUrl = if (encTunnel.isNotEmpty() || cfg.upstreamTunnelUrl.isBlank()) "" else cfg.upstreamTunnelUrl,
            customDohUrl = if (encDoh.isNotEmpty() || cfg.customDohUrl.isBlank()) "" else cfg.customDohUrl,
        )
        prefs.edit {
            putString(KEY_CONFIG, toBackupJson(stripped, includeSecrets = true))
            if (cfg.upstreamTunnelUrl.isBlank()) {
                remove(KEY_SECRET_TUNNEL)
            } else if (encTunnel.isNotEmpty()) {
                putString(KEY_SECRET_TUNNEL, encTunnel)
            } else {
                // Keystore failed: drop the old value, otherwise load() would prefer it.
                remove(KEY_SECRET_TUNNEL)
            }
            if (cfg.customDohUrl.isBlank()) {
                remove(KEY_SECRET_DOH)
            } else if (encDoh.isNotEmpty()) {
                putString(KEY_SECRET_DOH, encDoh)
            } else {
                remove(KEY_SECRET_DOH)
            }
        }
    }

    fun redactUrlCredentials(raw: String): String {
        val trimmed = raw.trim()
        val sep = trimmed.indexOf("://")
        if (sep <= 0) return trimmed
        val scheme = trimmed.substring(0, sep)
        val rest = trimmed.substring(sep + 3)
        if (scheme.equals("vless", ignoreCase = true)) {
            val at = rest.indexOf('@')
            if (at < 0) return trimmed
            return "$scheme://***@${rest.substring(at + 1)}"
        }
        val at = rest.lastIndexOf('@')
        if (at < 0) return trimmed
        val creds = rest.substring(0, at)
        val host = rest.substring(at + 1)
        val user = creds.substringBefore(':')
        return "$scheme://$user:***@$host"
    }

    fun toBackupJson(cfg: AndroidConfigModel, includeSecrets: Boolean = false): String {
        val o = JSONObject()
        o.put("schema", "sieve-backup-v1")
        o.put("operation_mode", cfg.operationMode)
        o.put("isp_preset", cfg.ispPreset)
        o.put("wifi_isp_preset", cfg.wifiIspPreset)
        o.put("mobile_isp_preset", cfg.mobileIspPreset)
        o.put("bypass_mode", cfg.bypassMode)
        o.put("doh_provider", cfg.dohProvider)
        o.put("custom_doh_url", if (includeSecrets) cfg.customDohUrl else "")
        o.put("ad_block_enabled", cfg.adBlockEnabled)
        o.put("kyk_mode", cfg.kykMode)
        o.put("auto_kyk_detect", cfg.autoKykDetect)
        o.put("eduroam_gaming_mode", cfg.eduroamGamingMode)
        o.put("block_quic", cfg.blockQuic)
        o.put("ipv6_enabled", cfg.ipv6Enabled)
        o.put("boot_auto_start", cfg.bootAutoStart)
        o.put("show_status_notification", cfg.showStatusNotification)
        o.put("live_notification_stats", cfg.liveNotificationStats)
        o.put("app_routing_mode", cfg.appRoutingMode)
        o.put("enabled_pack_ids", JSONArray(cfg.enabledPackIds))
        o.put("custom_domains", JSONArray(cfg.customDomains))
        o.put("social_media_crisis_mode", cfg.socialMediaCrisisMode)
        val groupsArr = JSONArray()
        for (g in cfg.customGroups) {
            groupsArr.put(g.toJsonObject())
        }
        o.put("custom_groups", groupsArr)
        o.put("split_dns_suffixes", JSONArray(cfg.splitDnsSuffixes))
        o.put("adblock_whitelist", JSONArray(cfg.adblockWhitelist))
        o.put("adblock_custom_block", JSONArray(cfg.adblockCustomBlock))
        o.put("excluded_packages", JSONArray(cfg.excludedPackages))
        o.put("included_packages", JSONArray(cfg.includedPackages))
        o.put("hotspot_proxy_enabled", cfg.hotspotProxyEnabled)
        o.put("hotspot_proxy_port", cfg.hotspotProxyPort)
        o.put("public_wifi_shield_enabled", cfg.publicWifiShieldEnabled)
        o.put("bank_safe_dns_enabled", cfg.bankSafeDnsEnabled)
        o.put("strict_https_public_wifi", cfg.strictHttpsPublicWifi)
        // Redact home/work Wi-Fi names when exporting shareable QR/JSON backups
        o.put("trusted_wifi_ssids", JSONArray(if (includeSecrets) sanitizeSsidList(cfg.trustedWifiSsids) else emptyList<String>()))
        o.put("upstream_tunnel_enabled", cfg.upstreamTunnelEnabled)
        o.put(
            "upstream_tunnel_url",
            if (includeSecrets) cfg.upstreamTunnelUrl else redactUrlCredentials(cfg.upstreamTunnelUrl)
        )
        o.put("upstream_tunnel_mode", cfg.upstreamTunnelMode)
        o.put("theme_mode", cfg.themeMode)
        o.put("language", cfg.language)
        o.put("diagnostic_logs_enabled", cfg.diagnosticLogsEnabled)
        return o.toString()
    }

    fun fromBackupJson(
        raw: String,
        defaultPackIds: List<String> = DEFAULT_ENABLED_PACK_IDS,
    ): AndroidConfigModel? {
        return try {
            val o = JSONObject(raw)
            // Detect Windows desktop SieveConfig JSON schema (profiles / custom_groups / fallback_relay)
            if (!o.has("schema") && (o.has("profiles") || o.has("custom_groups"))) {
                return fromWindowsConfigJson(o, defaultPackIds)
            }

            val packs = if (o.has("enabled_pack_ids")) {
                jsonArrayToList(o.optJSONArray("enabled_pack_ids"))
            } else {
                defaultPackIds
            }
            val custom = jsonArrayToList(o.optJSONArray("custom_domains"))
            val excluded = if (o.has("excluded_packages")) {
                jsonArrayToList(o.optJSONArray("excluded_packages"))
            } else {
                DEFAULT_EXCLUDED_PACKAGES.toList().sorted()
            }

            val opMode = sanitizeEnum(o.optString("operation_mode", "smart_auto"), VALID_OPERATION_MODES, "smart_auto")
            val isp = sanitizeEnum(o.optString("isp_preset", "auto"), VALID_ISP_PRESETS, "auto")
            val wifiIsp = sanitizeEnum(o.optString("wifi_isp_preset", isp), VALID_ISP_PRESETS, "auto")
            val mobileIsp = sanitizeEnum(o.optString("mobile_isp_preset", isp), VALID_ISP_PRESETS, "auto")
            val bypassMode = sanitizeEnum(o.optString("bypass_mode", "balanced"), VALID_BYPASS_MODES, "balanced")
            val rawDohProvider = sanitizeEnum(o.optString("doh_provider", "auto"), VALID_DOH_PROVIDERS, "auto")
            val rawCustomDoh = o.optString("custom_doh_url", "").trim()
            val safeCustomDoh = if (isValidCustomDohUrl(rawCustomDoh)) rawCustomDoh else ""
            val dohProvider = if (rawDohProvider == "custom" && safeCustomDoh.isEmpty()) "auto" else rawDohProvider

            val rawTunnelEnabled = o.optBoolean("upstream_tunnel_enabled", false)
            val rawTunnelUrl = o.optString("upstream_tunnel_url", "").trim()
            val isRedacted = rawTunnelUrl.contains(":***@") || rawTunnelUrl.startsWith("vless://***@")
            val safeTunnelUrl = if (!isRedacted && isValidTunnelUrl(rawTunnelUrl)) rawTunnelUrl else ""
            val tunnelEnabled = rawTunnelEnabled && safeTunnelUrl.isNotEmpty()

            val splitSuffixes = if (o.has("split_dns_suffixes")) {
                sanitizeSplitDnsSuffixes(jsonArrayToList(o.optJSONArray("split_dns_suffixes")))
            } else {
                DEFAULT_SPLIT_DNS_SUFFIXES
            }
            val parsedGroups = parseCustomGroups(o.optJSONArray("custom_groups"))

            AndroidConfigModel(
                operationMode = opMode,
                ispPreset = isp,
                wifiIspPreset = wifiIsp,
                mobileIspPreset = mobileIsp,
                bypassMode = bypassMode,
                dohProvider = dohProvider,
                customDohUrl = safeCustomDoh,
                adBlockEnabled = o.optBoolean("ad_block_enabled", true),
                kykMode = o.optBoolean("kyk_mode", false),
                autoKykDetect = o.optBoolean("auto_kyk_detect", true),
                eduroamGamingMode = o.optBoolean("eduroam_gaming_mode", false),
                blockQuic = o.optBoolean("block_quic", true),
                ipv6Enabled = o.optBoolean("ipv6_enabled", true),
                bootAutoStart = o.optBoolean("boot_auto_start", false),
                showStatusNotification = o.optBoolean("show_status_notification", true),
                liveNotificationStats = o.optBoolean("live_notification_stats", true),
                appRoutingMode = sanitizeEnum(o.optString("app_routing_mode", "exclude_selected"), VALID_ROUTING_MODES, "exclude_selected"),
                enabledPackIds = packs,
                customDomains = custom,
                socialMediaCrisisMode = o.optBoolean("social_media_crisis_mode", false),
                customGroups = parsedGroups,
                splitDnsSuffixes = splitSuffixes,
                adblockWhitelist = jsonArrayToList(o.optJSONArray("adblock_whitelist")),
                adblockCustomBlock = jsonArrayToList(o.optJSONArray("adblock_custom_block")),
                excludedPackages = excluded,
                includedPackages = jsonArrayToList(o.optJSONArray("included_packages")),
                hotspotProxyEnabled = o.optBoolean("hotspot_proxy_enabled", false),
                hotspotProxyPort = o.optInt("hotspot_proxy_port", 8080).coerceIn(1024, 65535),
                publicWifiShieldEnabled = o.optBoolean("public_wifi_shield_enabled", true),
                bankSafeDnsEnabled = o.optBoolean("bank_safe_dns_enabled", true),
                strictHttpsPublicWifi = o.optBoolean("strict_https_public_wifi", true),
                trustedWifiSsids = sanitizeSsidList(jsonArrayToList(o.optJSONArray("trusted_wifi_ssids"))),
                upstreamTunnelEnabled = tunnelEnabled,
                upstreamTunnelUrl = safeTunnelUrl,
                upstreamTunnelMode = sanitizeEnum(o.optString("upstream_tunnel_mode", "all_except_gov"), VALID_TUNNEL_MODES, "all_except_gov"),
                themeMode = sanitizeEnum(o.optString("theme_mode", "bykyo"), VALID_THEMES, "bykyo"),
                language = sanitizeEnum(o.optString("language", "system"), VALID_LANGUAGES, "system"),
                diagnosticLogsEnabled = o.optBoolean("diagnostic_logs_enabled", true),
            )
        } catch (_: Throwable) {
            null
        }
    }

    private fun fromWindowsConfigJson(o: JSONObject, defaultPackIds: List<String>): AndroidConfigModel {
        val enabledPacks = mutableListOf<String>()
        val profiles = o.optJSONArray("profiles")
        if (profiles != null) {
            for (i in 0 until profiles.length()) {
                val p = profiles.optJSONObject(i) ?: continue
                if (p.optBoolean("enabled", false)) {
                    val id = p.optString("id", "").trim()
                    if (id.isNotEmpty()) enabledPacks.add(id)
                }
            }
        }
        val customDomains = mutableListOf<String>()
        val parsedGroups = parseCustomGroups(o.optJSONArray("custom_groups"))
        val groups = o.optJSONArray("custom_groups")
        if (groups != null) {
            for (i in 0 until groups.length()) {
                val g = groups.optJSONObject(i) ?: continue
                if (!g.optBoolean("enabled", true)) continue
                customDomains.addAll(jsonArrayToList(g.optJSONArray("domains")))
            }
        }
        val splitSuffixes = if (o.has("split_dns_suffixes")) {
            sanitizeSplitDnsSuffixes(jsonArrayToList(o.optJSONArray("split_dns_suffixes")))
        } else {
            DEFAULT_SPLIT_DNS_SUFFIXES
        }
        val rawCustomDoh = o.optString("custom_dns_url", "").trim()
        val safeCustomDoh = if (isValidCustomDohUrl(rawCustomDoh)) rawCustomDoh else ""
        val rawDohProv = sanitizeEnum(o.optString("doh_provider", "auto"), VALID_DOH_PROVIDERS, "auto")
        val dohProvider = if (rawDohProv == "custom" && safeCustomDoh.isEmpty()) "auto" else rawDohProv

        val relay = o.optJSONObject("fallback_relay")
        val rawTunnelUrl = relay?.optString("url", "")?.trim().orEmpty()
        val isRedacted = rawTunnelUrl.contains(":***@") || rawTunnelUrl.startsWith("vless://***@")
        val safeTunnelUrl = if (!isRedacted && isValidTunnelUrl(rawTunnelUrl)) rawTunnelUrl else ""
        val tunnelEnabled = (relay?.optBoolean("enabled", false) == true) && safeTunnelUrl.isNotEmpty()
        val tunnelMode = if (relay?.optString("routing_mode") == "all_web_except_shield") "all_except_gov" else "fallback_only"

        val isp = sanitizeEnum(o.optString("isp_preset", "auto"), VALID_ISP_PRESETS, "auto")
        val uiPrefs = o.optJSONObject("ui_prefs")

        return AndroidConfigModel(
            operationMode = sanitizeEnum(o.optString("operation_mode", "smart_auto"), VALID_OPERATION_MODES, "smart_auto"),
            ispPreset = isp,
            wifiIspPreset = isp,
            mobileIspPreset = isp,
            bypassMode = sanitizeEnum(o.optString("bypass_mode", "balanced"), VALID_BYPASS_MODES, "balanced"),
            dohProvider = dohProvider,
            customDohUrl = safeCustomDoh,
            adBlockEnabled = o.optBoolean("ad_block_enabled", true),
            kykMode = isp == "gsb_wifi",
            blockQuic = o.optBoolean("strip_quic_https_records", true),
            ipv6Enabled = o.optBoolean("enable_ipv6_dns", true),
            enabledPackIds = enabledPacks.ifEmpty { defaultPackIds },
            customDomains = customDomains.distinct(),
            socialMediaCrisisMode = o.optBoolean("social_media_crisis_mode", false),
            customGroups = parsedGroups,
            splitDnsSuffixes = splitSuffixes,
            excludedPackages = DEFAULT_EXCLUDED_PACKAGES.toList().sorted(),
            hotspotProxyPort = o.optJSONObject("hotspot_sharing")?.optInt("proxy_port", 8080)?.coerceIn(1024, 65535) ?: 8080,
            upstreamTunnelEnabled = tunnelEnabled,
            upstreamTunnelUrl = safeTunnelUrl,
            upstreamTunnelMode = tunnelMode,
            themeMode = sanitizeEnum(uiPrefs?.optString("theme", "bykyo") ?: "bykyo", VALID_THEMES, "bykyo"),
            language = sanitizeEnum(uiPrefs?.optString("language", "system") ?: "system", VALID_LANGUAGES, "system"),
        )
    }

    fun isValidCustomDohUrl(raw: String): Boolean {
        val u = raw.trim()
        if (u.isEmpty() || u.length > 512) return false
        if (u.any { it.isWhitespace() || it.code < 0x20 || it.code == 0x7F }) return false
        val normalized = when {
            u.startsWith("https://") -> u
            u.startsWith("tls://") -> "https://" + u.removePrefix("tls://").substringBefore('#')
            u.startsWith("dot://") -> "https://" + u.removePrefix("dot://").substringBefore('#')
            else -> return false
        }
        return try {
            val uri = URI(normalized)
            val host = uri.host?.trim('[', ']')?.trimEnd('.')?.lowercase() ?: return false
            if (host.isEmpty() || host == "localhost" || host.endsWith(".localhost") ||
                host.endsWith(".local") || host.endsWith(".lan") || host.endsWith(".internal") ||
                host.endsWith(".home.arpa")
            ) {
                return false
            }
            // "0x7f000001" or "0177.1" are IPv4 spellings that would skip the checks below.
            val lastLabel = host.substringAfterLast('.')
            if (!host.contains(':') && lastLabel.startsWith("0x")) return false
            // Block private/loopback/link-local/ULA/IPv4-mapped non-public IP literals
            val looksIp = host.all { it.isDigit() || it == '.' } || host.contains(':')
            if (looksIp) {
                val addr = InetAddress.getByName(host)
                if (addr.isAnyLocalAddress || addr.isLoopbackAddress || addr.isLinkLocalAddress ||
                    addr.isSiteLocalAddress || addr.isMulticastAddress
                ) {
                    return false
                }
                val b = addr.address
                if (b.size == 4 && isNonPublicIpv4(b)) {
                    return false
                }
                if (b.size == 16) {
                    // Reject IPv6 Unique Local Addresses (fc00::/7)
                    if ((b[0].toInt() and 0xFE) == 0xFC) {
                        return false
                    }
                    // Reject IPv4-mapped IPv6 (::ffff:0:0/96) pointing to non-public IPv4
                    val isV4Mapped = (0..9).all { b[it] == 0.toByte() } &&
                        b[10] == 0xFF.toByte() && b[11] == 0xFF.toByte()
                    if (isV4Mapped && isNonPublicIpv4(b.copyOfRange(12, 16))) {
                        return false
                    }
                }
            }
            true
        } catch (_: Throwable) {
            false
        }
    }

    private fun isNonPublicIpv4(b: ByteArray): Boolean {
        if (b.size != 4) return true
        val b0 = b[0].toInt() and 0xFF
        val b1 = b[1].toInt() and 0xFF
        return b0 == 0 || b0 == 10 || b0 == 127 || b0 >= 224 ||
            (b0 == 100 && b1 in 64..127) ||
            (b0 == 169 && b1 == 254) ||
            (b0 == 172 && b1 in 16..31) ||
            (b0 == 192 && b1 == 168)
    }

    fun isValidTunnelUrl(raw: String): Boolean {
        val u = raw.trim()
        if (u.isEmpty() || u.length > 1024) return false
        if (u.any { it.isWhitespace() || it.code < 0x20 || it.code == 0x7F }) return false
        return u.startsWith("vless://") || u.startsWith("https://") ||
            u.startsWith("http://") || u.startsWith("socks5://")
    }

    fun sanitizeSplitDnsSuffixes(list: List<String>): List<String> {
        val seen = HashSet<String>()
        val out = ArrayList<String>()
        for (raw in list) {
            val clean = raw.trim().trimStart('.').lowercase()
            if (clean.isEmpty() || clean.length > 64) continue
            if (clean.any { !it.isLetterOrDigit() && it != '.' && it != '-' }) continue
            if (seen.add(clean)) {
                out.add(clean)
                if (out.size >= 50) break
            }
        }
        return out
    }

    private fun parseCustomGroups(arr: JSONArray?): List<DomainGroupModel> {
        if (arr == null) return emptyList()
        val seenIds = HashSet<String>()
        return buildList {
            for (i in 0 until arr.length()) {
                if (size >= 50) break
                val obj = arr.optJSONObject(i) ?: continue
                val g = DomainGroupModel.fromJsonObject(obj) ?: continue
                if (seenIds.add(g.id)) add(g)
            }
        }
    }

    private fun sanitizeEnum(value: String, allowed: Set<String>, fallback: String): String {
        val norm = value.trim().lowercase()
        return if (allowed.contains(norm)) norm else fallback
    }

    private fun jsonArrayToList(arr: JSONArray?): List<String> {
        if (arr == null) return emptyList()
        val seen = HashSet<String>()
        return buildList {
            for (i in 0 until arr.length()) {
                if (size >= MAX_LIST_ENTRIES) break
                val v = arr.optString(i, "").trim()
                if (v.isEmpty() || v.length > MAX_ENTRY_LEN) continue
                if (v.any { it.code < 0x20 || it.code == 0x7F }) continue
                if (seen.add(v)) add(v)
            }
        }
    }
}
