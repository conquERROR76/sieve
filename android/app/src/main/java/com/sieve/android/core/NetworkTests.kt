package com.sieve.android.core

import kotlinx.coroutines.*
import org.json.JSONArray
import java.io.*
import java.net.*
import javax.net.ssl.*
import kotlin.random.Random

data class Resolver(val name: String, val host: String, val tr: String, val en: String)

val resolvers = listOf(
    Resolver("Cloudflare · 1.1.1.1", "one.one.one.one", "Genel kullanım", "General use"),
    Resolver("Cloudflare Security", "security.cloudflare-dns.com", "Zararlı yazılım", "Malware blocking"),
    Resolver("Cloudflare Family", "family.cloudflare-dns.com", "Aile filtresi", "Family filter"),
    Resolver("Google · 8.8.8.8", "dns.google", "Genel kullanım", "General use"),
    Resolver("Quad9 · 9.9.9.9", "dns.quad9.net", "Tehdit engelleme", "Threat blocking"),
    Resolver("Quad9 Unsecured", "dns10.quad9.net", "Filtresiz", "Unfiltered"),
    Resolver("Quad9 ECS", "dns11.quad9.net", "Bölgesel CDN seçimi", "Regional CDN routing"),
    Resolver("AdGuard", "dns.adguard-dns.com", "Reklam ve izleyici", "Ads and trackers"),
    Resolver("AdGuard Family", "family.adguard-dns.com", "Aile ve reklam filtresi", "Family and ad filter"),
    Resolver("AdGuard Unfiltered", "unfiltered.adguard-dns.com", "Filtresiz", "Unfiltered"),
    Resolver("OpenDNS", "dns.opendns.com", "Kimlik avı koruması", "Phishing protection"),
    Resolver("OpenDNS FamilyShield", "familyshield.opendns.com", "Aile filtresi", "Family filter"),
    Resolver("CleanBrowsing Security", "security-filter-dns.cleanbrowsing.org", "Zararlı siteler", "Malicious sites"),
    Resolver("CleanBrowsing Family", "family-filter-dns.cleanbrowsing.org", "Aile ve güvenli arama", "Family and safe search"),
    Resolver("CleanBrowsing Adult", "adult-filter-dns.cleanbrowsing.org", "Yetişkin içerik filtresi", "Adult content filter"),
    Resolver("Mullvad", "dns.mullvad.net", "Filtresiz", "Unfiltered"),
    Resolver("Mullvad Base", "base.dns.mullvad.net", "Reklam, izleyici ve zararlı siteler", "Ads, trackers and malware"),
    Resolver("Mullvad Family", "family.dns.mullvad.net", "Aile filtresi", "Family filter"),
    Resolver("Control D", "p0.freedns.controld.com", "Filtresiz", "Unfiltered"),
    Resolver("Control D Malware", "p1.freedns.controld.com", "Zararlı yazılım", "Malware blocking"),
    Resolver("Control D Ads", "p2.freedns.controld.com", "Reklam ve izleyici", "Ads and trackers"),
    Resolver("Control D Family", "family.freedns.controld.com", "Aile filtresi", "Family filter"),
    Resolver("DNS.SB", "dot.sb", "Genel kullanım", "General use"),
    Resolver("AliDNS", "dns.alidns.com", "Genel kullanım", "General use"),
    Resolver("LibreDNS", "dot.libredns.gr", "Genel kullanım", "General use"),
    Resolver("BebasID", "dns.bebasid.com", "Genel kullanım", "General use"),
    Resolver("Digitale Gesellschaft", "dns.digitale-gesellschaft.ch", "İsviçre merkezli", "Swiss provider"),
)

data class Measurements(val times: List<Long>) {
    val median get() = times.sorted().let {
        if (it.size < 3) null else (it[(it.size - 1) / 2] + it[it.size / 2]) / 2
    }
}

internal fun query(name: String, id: Int): ByteArray {
    val bytes = ByteArrayOutputStream()
    DataOutputStream(bytes).use { out ->
        listOf(id, 256, 1, 0, 0, 0).forEach(out::writeShort)
        name.split('.').forEach { out.writeByte(it.length); out.writeBytes(it) }
        out.writeByte(0)
        out.writeShort(1)
        out.writeShort(1)
    }
    return bytes.toByteArray()
}

internal fun validAnswer(q: ByteArray, r: ByteArray): Boolean {
    if (r.size < q.size + 16 || r[0] != q[0] || r[1] != q[1]) return false
    if (r[2].toInt() and 0xfa != 0x80 || r[3].toInt() and 15 != 0) return false
    if (r[4].toInt() != 0 || r[5].toInt() != 1 || (r[6].toInt() or r[7].toInt()) == 0) return false
    if ((12 until q.size).any { q[it] != r[it] }) return false
    fun word(pos: Int) = ((r[pos].toInt() and 255) shl 8) or (r[pos + 1].toInt() and 255)
    var pos = q.size
    repeat(word(6)) {
        while (true) {
            if (pos >= r.size) return false
            val length = r[pos++].toInt() and 255
            if (length == 0) break
            if (length >= 192) {
                if (pos >= r.size || (word(pos - 1) and 0x3fff) >= pos - 1) return false
                pos++
                break
            }
            if (length > 63) return false
            pos += length
        }
        if (pos + 10 > r.size) return false
        val size = word(pos + 8)
        if (pos + 10 + size > r.size) return false
        if (word(pos) == 1 && word(pos + 2) == 1 && size == 4) return true
        pos += 10 + size
    }
    return false
}

// Time only requests on an authenticated, warmed Android Private DNS connection.
suspend fun measureDns(server: Resolver): Measurements = withContext(Dispatchers.IO) {
    val times = mutableListOf<Long>()
    try {
        Socket().use { tcp ->
            tcp.connect(InetSocketAddress(server.host, 853), 2500)
            tcp.soTimeout = 3000
            val factory = SSLSocketFactory.getDefault() as SSLSocketFactory
            (factory.createSocket(tcp, server.host, 853, true) as SSLSocket).use { tls ->
                tls.soTimeout = 3000
                tls.sslParameters = tls.sslParameters.apply { endpointIdentificationAlgorithm = "HTTPS" }
                tls.startHandshake()
                val out = DataOutputStream(tls.outputStream)
                val input = DataInputStream(tls.inputStream)
                listOf("example.org", "example.com", "iana.org", "wikipedia.org", "mozilla.org", "github.com")
                    .forEachIndexed { index, name ->
                        ensureActive()
                        val packet = query(name, Random.nextInt(65536))
                        val start = System.nanoTime()
                        out.writeShort(packet.size)
                        out.write(packet)
                        out.flush()
                        val response = ByteArray(input.readUnsignedShort())
                        input.readFully(response)
                        val ms = (System.nanoTime() - start) / 1_000_000
                        if (index > 0 && validAnswer(packet, response)) times.add(ms)
                    }
            }
        }
    } catch (_: IOException) {
        // Keep completed samples when a provider closes the connection early.
    }
    Measurements(times)
}

private fun observe(path: String): String {
    val connection = URL("https://bash.ws/$path").openConnection() as HttpsURLConnection
    try {
        connection.connectTimeout = 5000
        connection.readTimeout = 6000
        connection.instanceFollowRedirects = false
        connection.useCaches = false
        check(connection.responseCode == 200)
        return connection.inputStream.bufferedReader().use { reader ->
            val buffer = CharArray(2048)
            buildString {
                while (true) {
                    val n = reader.read(buffer)
                    if (n < 0) break
                    append(buffer, 0, n)
                    check(length <= 65536)
                }
            }
        }.trim()
    } finally {
        connection.disconnect()
    }
}

data class Observation(val address: String, val operator: String, val dns: Boolean)

internal fun observations(json: String): List<Observation> {
    val entries = JSONArray(json)
    return buildList {
        for (i in 0 until entries.length()) {
            val row = entries.optJSONObject(i) ?: continue
            val type = row.optString("type")
            val ip = row.optString("ip")
            if (type !in listOf("ip", "dns") || !ip.matches(Regex("[a-fA-F0-9.:]{3,45}"))) continue
            val label = listOf("asn", "country_name", "city_name").map { row.optString(it) }
                .filter { it.isNotBlank() && it != "null" }.joinToString(" · ").take(140)
            add(Observation(ip, label, type == "dns"))
        }
    }.distinctBy { it.dns to it.address }.also { check(it.any(Observation::dns)) }
}

suspend fun leakTest(count: Int): List<Observation> = withContext(Dispatchers.IO) {
    var lastErr: Throwable? = null
    for (attempt in 1..2) {
        try {
            val id = observe("id")
            check(id.matches(Regex("[a-zA-Z0-9]{1,64}")))
            (1..count).chunked(6).forEach { batch ->
                ensureActive()
                batch.map { n -> async {
                    try { InetAddress.getAllByName("$n.$id.bash.ws") } catch (_: UnknownHostException) { }
                } }.awaitAll()
            }
            delay(1500)
            return@withContext observations(observe("dnsleak/test/$id?json=2"))
        } catch (e: CancellationException) {
            throw e
        } catch (t: Throwable) {
            lastErr = t
            if (attempt == 1) delay(600)
        }
    }
    throw (lastErr ?: IOException("DNS leak test failed"))
}
