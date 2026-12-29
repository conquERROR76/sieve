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
}
