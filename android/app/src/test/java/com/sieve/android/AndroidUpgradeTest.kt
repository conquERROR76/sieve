package com.sieve.android

import com.sieve.android.core.*
import org.junit.Assert.*
import org.junit.Test

class AndroidUpgradeTest {
    @Test fun localeRoundTrip() {
        assertEquals(12, AppLang.entries.size)
        AppLang.entries.forEach {
            val strings = SieveStrings.resolve(it.code)
            assertEquals(it, strings.lang)
            assertEquals(13, it.options().size)
            val cfg = AndroidConfigModel(language = it.code)
            assertEquals(it.code, SievePrefs.fromBackupJson(SievePrefs.toBackupJson(cfg))?.language)
            if (it != AppLang.EN) assertNotEquals("Settings", strings.tabSettings)
        }
        assertEquals(AppLang.PT_BR, SieveStrings.resolveLang("pt-BR"))
        assertEquals(AppLang.PT, SieveStrings.resolveLang("pt-PT"))
        assertEquals(AppLang.ZH, SieveStrings.resolveLang("zh-Hans-CN"))
    }

    @Test fun successfulChecksAndErrorsHaveDifferentCooldowns() {
        val start = 10_000_000L
        assertFalse(UpdateChecker.cooldownActive(start, 0, 0))
        assertTrue(UpdateChecker.cooldownActive(start + 7_199_999, start, 0))
        assertFalse(UpdateChecker.cooldownActive(start + 7_200_000, start, 0))
        assertTrue(UpdateChecker.cooldownActive(start + 899_999, start - 1, start))
        assertFalse(UpdateChecker.cooldownActive(start + 900_000, start - 1, start))
        assertFalse(UpdateChecker.cooldownActive(start, start + 1, 0))
    }

    @Test fun localizedDynamicMessagesKeepUserValues() {
        for (lang in AppLang.entries.drop(4)) {
            val text = lang.formatText("Trusted Wi-Fi: @0", "WiFi@1")
            assertTrue(text.contains("WiFi@1"))
            assertFalse(text.contains("Trusted Wi-Fi"))
        }
    }

    @Test fun releaseRedirectIsScopedToRepository() {
        val url = "https://github.com/conquERROR76/sieve/releases/tag/v1.1.0"
        assertEquals("v1.1.0", UpdateChecker.releaseRedirectTag(url))
        assertNull(UpdateChecker.releaseRedirectTag(url.replace("github.com", "github.com.example.org")))
        assertNull(UpdateChecker.releaseRedirectTag("$url/other"))
    }

    @Test fun stableDiscordReleasesOnly() {
        assertEquals("321.10", DiscordApkManager.stableVersion("Discord 321.10 - Stable"))
        assertNull(DiscordApkManager.stableVersion("Discord 322.1 - Beta"))
        assertNull(DiscordApkManager.stableVersion("Discord 323.0 Alpha"))
        val rss = "<title>Discord 360.0 - Alpha</title><title>Discord 359.12 - Stable</title>"
        val pure = """{"softwareVersion":"359.24 - Stable"}"""
        assertEquals("359.24", DiscordApkManager.parseLatest(rss, pure))
        assertEquals("359.12", DiscordApkManager.parseLatest(rss, ""))
        assertEquals("359.24", DiscordApkManager.parseLatest("", pure))
        assertNull(DiscordApkManager.parseLatest("Access denied", ""))
        val current = DiscordApkManager.Installed("321.9 - Stable", 100)
        assertTrue(DiscordApkManager.newer("321.10", current))
        assertFalse(DiscordApkManager.newer("321.9", current))
        assertFalse(DiscordApkManager.newer("321.1", current))
    }

    @Test fun encryptedUrlsKeepCustomDnsAndTunnelEnabledAfterReload() {
        val cfg = AndroidConfigModel(
            dohProvider = "custom", customDohUrl = "https://dns.nextdns.io/abc123",
            upstreamTunnelEnabled = true, upstreamTunnelUrl = "socks5://user:pass@203.0.113.7:1080",
        )
        val stored = SievePrefs.toBackupJson(cfg.copy(customDohUrl = "", upstreamTunnelUrl = ""), includeSecrets = true)
        val loaded = SievePrefs.fromBackupJson(SievePrefs.withSecrets(stored, cfg.upstreamTunnelUrl, cfg.customDohUrl))!!
        assertEquals("custom", loaded.dohProvider)
        assertEquals(cfg.customDohUrl, loaded.customDohUrl)
        assertTrue(loaded.upstreamTunnelEnabled)
        assertEquals(cfg.upstreamTunnelUrl, loaded.upstreamTunnelUrl)
        // Keystore failure decrypts to "": fall back to the safe defaults.
        val lost = SievePrefs.fromBackupJson(SievePrefs.withSecrets(stored, "", ""))!!
        assertEquals("auto", lost.dohProvider)
        assertFalse(lost.upstreamTunnelEnabled)
    }

    @Test fun unrelatedJsonIsNotImported() {
        assertNull(SievePrefs.fromImportedJson("{}"))
        assertNull(SievePrefs.fromImportedJson("""{"name":"package","version":"1.0"}"""))
        assertNull(SievePrefs.fromImportedJson("""{"schema":"other-app"}"""))
        assertNull(SievePrefs.fromImportedJson("not json"))
        assertNull(SievePrefs.fromImportedJson("""{"profiles":"unrelated"}"""))
        assertNull(SievePrefs.fromImportedJson("""{"profiles":[{"name":"x"}]}"""))
        assertNull(SievePrefs.fromImportedJson("""{"profiles":[{"id":"abc"}]}"""))
        assertNotNull(SievePrefs.fromImportedJson("""{"isp_preset":"auto","doh_provider":"auto","profiles":[],"custom_groups":[{"name":"a","domains":["a.com"]}]}"""))
        assertNotNull(SievePrefs.fromImportedJson(SievePrefs.toBackupJson(AndroidConfigModel())))
        assertNotNull(SievePrefs.fromImportedJson("""{"isp_preset":"auto","doh_provider":"auto","profiles":[{"id":"discord","enabled":true}]}"""))
    }
}
