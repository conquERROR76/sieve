package com.sieve.android

import com.sieve.android.core.*
import com.sieve.android.ui.allowedSite
import com.sieve.android.ui.glossary
import org.junit.Assert.*
import org.junit.Test
import java.time.LocalDate

class NetworkToolsTest {
    @Test fun calendarDayAndSafeFilename() {
        val first = LocalDate.parse("2026-12-25")
        val start = first.atTime(9, 47)
        assertEquals("25.12.2026-09.47-1.gün-Pixel 8.txt", FieldTestLogger.archiveName(first, start, "Pixel 8"))
        assertTrue(FieldTestLogger.archiveName(first, start.plusDays(7), "A").contains("-8.gün-"))
        assertFalse(FieldTestLogger.archiveName(first, start.minusDays(1), "../A").contains("/"))
    }

    @Test fun redaction() {
        for (value in listOf("a@site.com", "2001:db8::3", "token=abc", "Authorization: Bearer abc", "ssid=home", "192.168.1.2")) {
            assertFalse(FieldTestLogger.sanitizeLine(value).contains(value))
        }
    }

    @Test fun validPrivateDnsNames() {
        assertEquals(resolvers.size, resolvers.map { it.host }.toSet().size)
        assertTrue(resolvers.all { it.host.matches(Regex("[a-z0-9.-]+")) && it.tr.isNotEmpty() && it.en.isNotEmpty() })
    }

    @Test fun medianRequiresThreeSamples() {
        assertNull(Measurements(listOf(1L, 2L)).median)
        assertEquals(12L, Measurements(listOf(900L, 11L, 13L, 10L)).median)
    }

    @Test fun rejectMalformedReplies() {
        val q = query("example.com", 7)
        val r = q + byteArrayOf(-64,12,0,1,0,1,0,0,0,60,0,4,1,2,3,4)
        r[2] = 0x81.toByte()
        r[7] = 1
        assertTrue(validAnswer(q,r))
        assertFalse(validAnswer(q, byteArrayOf()))
        assertFalse(validAnswer(q, r.copyOf(r.size - 1)))
        assertFalse(validAnswer(q, r.clone().also { it[q.size + 11] = 22 }))
        for (i in listOf(0, 3, 7, 14)) {
            val bad = r.clone()
            bad[i] = (bad[i].toInt() xor 1).toByte()
            assertFalse(validAnswer(q,bad))
        }
    }

    @Test fun leakRequiresObservedResolvers() {
        assertTrue(runCatching { observations("[]") }.isFailure)
        val dns = """{"type":"dns","ip":"2001:db8::1","asn":"AS1"}"""
        val rows = observations("""[{"type":"ip","ip":"192.0.2.1"},$dns,$dns,{"type":"conclusion","ip":"unknown"}]""")
        assertEquals(2, rows.size)
        assertTrue(rows.last().dns)
    }

    @Test fun speedNavigation() {
        assertTrue(allowedSite("https://fast.com/tr/", "fast.com"))
        for (u in listOf("https://fast.com.example", "http://fast.com", "file:///test", "intent://fast.com",
            "https://other@fast.com/", "https://fast.com:8080/")) assertFalse(allowedSite(u, "fast.com"))
    }

    @Test fun dictionaryTranslations() {
        assertTrue(glossary.size >= 30)
        assertTrue(glossary.all { it.split('|').size == com.sieve.android.core.AppLang.entries.size + 1 && it.split('|').none(String::isBlank) })
    }
}
