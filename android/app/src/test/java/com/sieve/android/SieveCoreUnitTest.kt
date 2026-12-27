package com.sieve.android

import com.sieve.android.core.AndroidConfigModel
import com.sieve.android.core.AppLang
import com.sieve.android.core.FieldTestLogger
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.SieveStrings
import com.sieve.android.core.UpdateChecker
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SieveCoreUnitTest {

    @Test
    fun backupJsonRedactsSecretsAndRoundTripsSafeFields() {
        val cfg = AndroidConfigModel(
            operationMode = "whitelist_only",
            dohProvider = "custom",
            customDohUrl = "https://dns.nextdns.io/secret123",
            upstreamTunnelEnabled = true,
            upstreamTunnelUrl = "vless://11111111-2222-3333-4444-555555555555@relay.example.com:443?security=tls",
            enabledPackIds = listOf("discord"),
            hotspotProxyPort = 9090,
        )
        val exported = SievePrefs.toBackupJson(cfg, includeSecrets = false)
        assertFalse(exported.contains("11111111-2222-3333-4444-555555555555"))
        assertFalse(exported.contains("secret123"))
        assertTrue(exported.contains("vless://***@relay.example.com:443"))

        val imported = SievePrefs.fromBackupJson(exported)
        assertNotNull(imported)
        // Redacted secrets must NOT leave tunnel enabled or custom DoH blank
        assertFalse(imported!!.upstreamTunnelEnabled)
        assertEquals("", imported.upstreamTunnelUrl)
        assertEquals("auto", imported.dohProvider)
        assertEquals("whitelist_only", imported.operationMode)
        assertEquals(listOf("discord"), imported.enabledPackIds)
        assertEquals(9090, imported.hotspotProxyPort)
    }

    @Test
    fun fromBackupJsonPreservesExplicitEmptyPackListAndSanitizesEnums() {
        val json = """
            {
              "schema": "sieve-backup-v1",
              "operation_mode": "bogus_mode",
              "isp_preset": "unknown_isp",
              "bypass_mode": "extreme",
              "doh_provider": "custom",
              "custom_doh_url": "https://127.0.0.1/dns-query",
              "enabled_pack_ids": []
            }
        """.trimIndent()
        val cfg = SievePrefs.fromBackupJson(json, listOf("discord", "roblox"))!!
        assertEquals("smart_auto", cfg.operationMode)
        assertEquals("auto", cfg.ispPreset)
        assertEquals("balanced", cfg.bypassMode)
        assertEquals("auto", cfg.dohProvider)
        assertEquals("", cfg.customDohUrl)
        assertTrue(cfg.enabledPackIds.isEmpty())
    }

    @Test
    fun fromBackupJsonSupportsWindowsSieveConfigSchema() {
        val winJson = """
            {
              "operation_mode": "smart_auto",
              "isp_preset": "superonline",
              "bypass_mode": "balanced",
              "ad_block_enabled": true,
              "strip_quic_https_records": true,
              "enable_ipv6_dns": false,
              "profiles": [
                {"id": "discord", "enabled": true},
                {"id": "roblox", "enabled": false}
              ],
              "custom_groups": [
                {"enabled": true, "domains": ["example.org"]}
              ],
              "hotspot_sharing": {"proxy_port": 8181}
            }
        """.trimIndent()
        val cfg = SievePrefs.fromBackupJson(winJson)!!
        assertEquals("superonline", cfg.ispPreset)
        assertFalse(cfg.ipv6Enabled)
        assertEquals(listOf("discord"), cfg.enabledPackIds)
        assertEquals(listOf("example.org"), cfg.customDomains)
        assertEquals(8181, cfg.hotspotProxyPort)
    }

    @Test
    fun semverPreReleaseAndReleaseUrlSanitization() {
        assertTrue(UpdateChecker.compareSemver("1.1.0-beta.2", "1.1.0") < 0)
        assertTrue(UpdateChecker.compareSemver("1.1.0-alpha.1", "1.1.0-beta.1") < 0)
        assertTrue(UpdateChecker.compareSemver("1.2.0", "1.1.9") > 0)
        assertEquals(0, UpdateChecker.compareSemver("v1.1.0", "1.1.0"))

        assertEquals(
            "https://github.com/conquERROR76/sieve/releases/tag/v1.2.0",
            UpdateChecker.sanitizeReleaseUrl("https://github.com/conquERROR76/sieve/releases/tag/v1.2.0")
        )
        assertEquals(
            "https://github.com/conquERROR76/sieve/releases",
            UpdateChecker.sanitizeReleaseUrl("https://evil.example.com/fake.apk")
        )
    }

    @Test
    fun redactAndValidateHelpersWork() {
        assertEquals(
            "socks5://user:***@1.2.3.4:1080",
            SievePrefs.redactUrlCredentials("socks5://user:pass@1.2.3.4:1080")
        )
        assertTrue(SievePrefs.isValidCustomDohUrl("https://dns.quad9.net/dns-query"))
        assertTrue(SievePrefs.isValidCustomDohUrl("tls://1.1.1.1:853"))
        assertFalse(SievePrefs.isValidCustomDohUrl("https://127.0.0.1/dns-query"))
        assertFalse(SievePrefs.isValidCustomDohUrl("https://192.168.1.1/dns-query"))
        assertFalse(SievePrefs.isValidCustomDohUrl("https://[fd00::1]/dns-query"))
        assertFalse(SievePrefs.isValidCustomDohUrl("https://[::ffff:127.0.0.1]/dns-query"))
        assertFalse(SievePrefs.isValidCustomDohUrl("http://dns.quad9.net/dns-query"))
        assertFalse(SievePrefs.isValidCustomDohUrl("https://dns.quad9.net/dns-query\r\nX-Bad: 1"))
    }

    @Test
    fun fieldTestLoggerRedactsSecrets() {
        val raw = "vless://11111111-2222-3333-4444-555555555555@relay.example.com:443 socks5://ali:sifre123@1.2.3.4:1080 https://dns.nextdns.io/secret99 ssid=EvWiFi bssid=aa:bb:cc:dd:ee:ff ipv6=2001:db8::1 discord.com"
        val clean = FieldTestLogger.sanitizeLine(raw)
        assertFalse(clean.contains("11111111-2222-3333-4444-555555555555"))
        assertFalse(clean.contains("sifre123"))
        assertFalse(clean.contains("secret99"))
        assertFalse(clean.contains("relay.example.com"))
        assertFalse(clean.contains("ali"))
        assertFalse(clean.contains("1.2.3.4"))
        assertFalse(clean.contains("nextdns"))
        assertFalse(clean.contains("EvWiFi"))
        assertFalse(clean.contains("aa:bb:cc:dd:ee:ff"))
        assertFalse(clean.contains("2001:db8"))
        assertFalse(clean.contains("discord.com"))
    }

    @Test
    fun trustedWifiSsidSanitizationAndBackupRedaction() {
        assertEquals("Ev_WiFi", SievePrefs.sanitizeSsid("\"Ev_WiFi\""))
        assertEquals("Ofis 5G", SievePrefs.sanitizeSsid("  Ofis 5G  "))
        assertEquals(null, SievePrefs.sanitizeSsid("<unknown ssid>"))
        assertEquals(null, SievePrefs.sanitizeSsid("0x"))
        assertEquals(null, SievePrefs.sanitizeSsid("Bad\r\nSSID"))
        assertEquals(null, SievePrefs.sanitizeSsid("a".repeat(33)))

        val dedup = SievePrefs.sanitizeSsidList(listOf("\"EvWiFi\"", "evwifi", "Is_Net", "  "))
        assertEquals(listOf("EvWiFi", "Is_Net"), dedup)

        val cfg = AndroidConfigModel(trustedWifiSsids = listOf("EvWiFi", "Is_Net"))
        val exported = SievePrefs.toBackupJson(cfg, includeSecrets = false)
        assertFalse(exported.contains("EvWiFi"))
        assertFalse(exported.contains("Is_Net"))

        val stored = SievePrefs.toBackupJson(cfg, includeSecrets = true)
        val restored = SievePrefs.fromBackupJson(stored)!!
        assertEquals(listOf("EvWiFi", "Is_Net"), restored.trustedWifiSsids)
    }

    @Test
    fun newThemesShowNotificationAndListCapsWork() {
        val themes = listOf("bykyo", "dark", "amoled", "light", "emerald", "crimson", "violet", "ocean", "sunset")
        for (t in themes) {
            val cfg = AndroidConfigModel(themeMode = t, showStatusNotification = false)
            val restored = SievePrefs.fromBackupJson(SievePrefs.toBackupJson(cfg))!!
            assertEquals(t, restored.themeMode)
            assertFalse(restored.showStatusNotification)
        }

        // Oversized & malformed domain lists must be safely capped and control chars stripped
        val hugeDomains = (1..700).map { "site$it.example.com" } + listOf("bad\r\ndomain.com", "a".repeat(300))
        val cfgHuge = AndroidConfigModel(customDomains = hugeDomains)
        val parsed = SievePrefs.fromBackupJson(SievePrefs.toBackupJson(cfgHuge))!!
        assertEquals(500, parsed.customDomains.size)
        assertFalse(parsed.customDomains.any { it.contains("\r") || it.contains("\n") })

        assertTrue(UpdateChecker.compareSemver("1.1.2", "1.1.1") > 0)
    }

    @Test
    fun arabicLanguageRtlAndSelfVersionUpdateNormalization() {
        val arStrings = SieveStrings.resolve("ar")
        assertEquals(AppLang.AR, arStrings.lang)
        assertTrue(arStrings.isRtl)
        assertFalse(arStrings.isEn)
        assertEquals("اتصال", arStrings.connect)

        val cfg = AndroidConfigModel(language = "ar")
        val restored = SievePrefs.fromBackupJson(SievePrefs.toBackupJson(cfg))!!
        assertEquals("ar", restored.language)

        // Installed 1.1.2-fieldtest or 1.1.2 must NEVER falsely treat v1.1.2 as a newer update!
        val normFieldTest = UpdateChecker.normalizeInstalledVersion("1.1.2-fieldtest")
        assertEquals("1.1.2", normFieldTest)
        assertEquals(0, UpdateChecker.compareSemver("1.1.2", normFieldTest))
        assertEquals(0, UpdateChecker.compareSemver("v1.1.2", UpdateChecker.normalizeInstalledVersion("1.1.2")))
        assertTrue(UpdateChecker.compareSemver("1.1.3", normFieldTest) > 0)
        assertEquals("1.2.0-beta.1", UpdateChecker.normalizeInstalledVersion("1.2.0-beta.1"))
    }

    @Test
    fun russianLanguageAndNewPcPortedConfigFieldsRoundTrip() {
        val ruStrings = SieveStrings.resolve("ru")
        assertEquals(AppLang.RU, ruStrings.lang)
        assertTrue(ruStrings.isRu)
        assertFalse(ruStrings.isRtl)
        assertEquals("ПОДКЛЮЧИТЬ", ruStrings.connect)

        val grp = com.sieve.android.core.DomainGroupModel(
            id = "grp_work",
            name = "Work",
            enabled = true,
            alwaysRelay = true,
            domains = listOf("corp.example.com", "git.example.com"),
            note = "Office tools",
        )
        val cfg = AndroidConfigModel(
            language = "ru",
            socialMediaCrisisMode = true,
            customGroups = listOf(grp),
            splitDnsSuffixes = listOf("local", "corp", "office.lan"),
        )
        val backup = SievePrefs.toBackupJson(cfg, includeSecrets = false)
        val restored = SievePrefs.fromBackupJson(backup)!!
        assertEquals("ru", restored.language)
        assertTrue(restored.socialMediaCrisisMode)
        assertEquals(1, restored.customGroups.size)
        assertEquals("Work", restored.customGroups[0].name)
        assertTrue(restored.customGroups[0].alwaysRelay)
        assertEquals(listOf("corp.example.com", "git.example.com"), restored.customGroups[0].domains)
        assertEquals(listOf("local", "corp", "office.lan"), restored.splitDnsSuffixes)

        val rustJson = restored.toRustJson()
        assertTrue(rustJson.contains("\"social_media_crisis_mode\":true"))
        assertTrue(rustJson.contains("\"always_relay\":true"))
        assertTrue(rustJson.contains("\"split_dns_suffixes\""))
        assertTrue(FieldTestLogger.isEnabled)
        assertTrue(restored.diagnosticLogsEnabled)

        val disabledCfg = AndroidConfigModel(diagnosticLogsEnabled = false)
        val restoredDisabled = SievePrefs.fromBackupJson(SievePrefs.toBackupJson(disabledCfg))!!
        assertFalse(restoredDisabled.diagnosticLogsEnabled)
    }

    @Test
    fun githubReleaseParsingExtractsApkAndSha256Safely() {
        val json = """
            {
              "tag_name": "v1.0.2",
              "html_url": "https://github.com/conquERROR76/sieve/releases/tag/v1.0.2",
              "assets": [
                {
                  "name": "SieveSetup-v1.0.0.exe",
                  "size": 6809671,
                  "browser_download_url": "https://github.com/conquERROR76/sieve/releases/download/v1.0.2/SieveSetup-v1.0.0.exe"
                },
                {
                  "name": "Sieve-NetTools-v1.0.2.apk",
                  "size": 22450000,
                  "browser_download_url": "https://github.com/conquERROR76/sieve/releases/download/v1.0.2/Sieve-NetTools-v1.0.2.apk"
                },
                {
                  "name": "Sieve-NetTools-v1.0.2.apk.sha256",
                  "size": 93,
                  "browser_download_url": "https://github.com/conquERROR76/sieve/releases/download/v1.0.2/Sieve-NetTools-v1.0.2.apk.sha256"
                }
              ]
            }
        """.trimIndent()
        val res = UpdateChecker.parseGithubReleaseJson(json, current = "1.0.1", lang = AppLang.TR)
        assertTrue(res.hasUpdate)
        assertEquals("1.0.2", res.latestVersion)
        assertEquals(
            "https://github.com/conquERROR76/sieve/releases/download/v1.0.2/Sieve-NetTools-v1.0.2.apk",
            res.apkDownloadUrl
        )
        assertEquals("Sieve-NetTools-v1.0.2.apk", res.apkFileName)
        assertEquals(22450000L, res.apkSizeBytes)
        assertEquals(
            "https://github.com/conquERROR76/sieve/releases/download/v1.0.2/Sieve-NetTools-v1.0.2.apk.sha256",
            res.apkSha256Url
        )

        assertTrue(
            UpdateChecker.isAllowedApkDownloadUrl(
                "https://github.com/conquERROR76/sieve/releases/download/v1.0.2/Sieve-NetTools-v1.0.2.apk",
                isInitialRequest = true
            )
        )
        assertTrue(
            UpdateChecker.isAllowedApkDownloadUrl(
                "https://objects.githubusercontent.com/github-production-release-asset-2e65be/file.apk",
                isInitialRequest = false
            )
        )
        assertFalse(
            UpdateChecker.isAllowedApkDownloadUrl(
                "http://github.com/conquERROR76/sieve/releases/download/v1.0.2/Sieve-NetTools-v1.0.2.apk",
                isInitialRequest = true
            )
        )
        assertFalse(
            UpdateChecker.isAllowedApkDownloadUrl(
                "https://evil.example.com/Sieve-NetTools-v1.0.2.apk",
                isInitialRequest = false
            )
        )
    }

    @Test
    fun eduroamGamingModeGovPackagesAndPublicLogFolderWork() {
        val cfg = AndroidConfigModel(eduroamGamingMode = true)
        val restored = SievePrefs.fromBackupJson(SievePrefs.toBackupJson(cfg))!!
        assertTrue(restored.eduroamGamingMode)
        assertTrue(restored.toRustJson().contains("\"eduroam_gaming_mode\":true"))
        assertTrue(SievePrefs.GOV_PACKAGES.contains("tr.gov.turkiye.edevlet.kapisi"))
        assertTrue(SievePrefs.GOV_PACKAGES.contains("tr.gov.uyap.vatandas"))
        assertEquals("Download/SieveLog", FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY)
    }
}
