package com.sieve.android.ui

import android.annotation.SuppressLint
import android.content.*
import androidx.core.net.toUri
import android.os.Build
import android.provider.Settings
import android.webkit.*
import android.widget.Toast
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.MenuBook
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.*
import com.sieve.android.core.*
import kotlinx.coroutines.*

private fun Boolean.t(tr: String, en: String) = if (this) en else tr

@Composable
internal fun Panel(title: String, close: () -> Unit, body: @Composable () -> Unit) {
    Dialog(close, DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.safeDrawingPadding().imePadding().padding(horizontal = 16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
                    IconButton(close) { Icon(Icons.Rounded.Close, "Kapat / Close") }
                }
                body()
            }
        }
    }
}

@Composable
fun GlossaryButton(en: Boolean) {
    var open by rememberSaveable { mutableStateOf(false) }
    val title = en.t("Terimler sözlüğü", "Glossary")
    IconButton({ open = true }) { Icon(Icons.AutoMirrored.Rounded.MenuBook, title) }
    if (open) Panel(title, { open = false }) {
        var filter by rememberSaveable { mutableStateOf("") }
        OutlinedTextField(filter, { filter = it }, Modifier.fillMaxWidth(), singleLine = true,
            label = { Text(en.t("Terim veya açıklama ara", "Search terms and definitions")) })
        val entries = glossary.filter { it.contains(filter.trim(), true) }
        LazyColumn {
            if (entries.isEmpty()) item { Text(en.t("Eşleşme yok", "No matches")) }
            items(entries) {
                val parts = it.split('|')
                Text(parts[0], Modifier.padding(top = 16.dp), color = MaterialTheme.colorScheme.primary,
                    style = MaterialTheme.typography.titleMedium)
                Text(parts[if (en) 2 else 1], Modifier.padding(vertical = 8.dp))
                HorizontalDivider()
            }
        }
    }
}

@Composable
fun DeveloperLinks(en: Boolean) {
    val ctx = LocalContext.current
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        HorizontalDivider()
        listOf(
            en.t("Geliştiriciye soru sor", "Ask the developer") to "https://github.com/conquERROR76/sieve/issues/new?title=Question",
            en.t("Geliştiricinin GitHub’ı", "Developer on GitHub") to "https://github.com/conquERROR76",
            en.t("Geliştiriciye bağış yap", "Support the developer") to "https://buymeacoffee.com/bykyo"
        ).forEach { (title, url) ->
            TextButton({
                runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) }
                    .onFailure { Toast.makeText(ctx, en.t("Bağlantı açılamadı", "Cannot open link"), Toast.LENGTH_SHORT).show() }
            }) { Text(title) }
        }
    }
}

@Composable
fun NetworkTools(en: Boolean) {
    var selected by rememberSaveable { mutableIntStateOf(-1) }
    val names = listOf(en.t("DNS sızıntı testi", "DNS leak test"), en.t("İnternet hız testi", "Internet speed test"),
        en.t("DNS hız testi ve Özel DNS", "DNS benchmark and Private DNS"))
    val note = en.t("Testler Sieve tünelinin dışındaki bağlantıyı ölçer. Diğer uygulamaların sonuçları farklı olabilir.",
        "Tests use the connection outside Sieve’s tunnel. Other apps may get different results.")
    if (selected in names.indices) Panel(names[selected], { selected = -1 }) {
        when (selected) {
            0 -> LeakPanel(en, note)
            1 -> SpeedPanel(en, note)
            2 -> BenchmarkPanel(en, note)
        }
    }
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp)) {
            Text(en.t("Ağ araçları", "Network tools"), style = MaterialTheme.typography.titleMedium)
            names.forEachIndexed { i, name ->
                TextButton({ selected = i }, Modifier.fillMaxWidth()) {
                    Icon(listOf(Icons.Rounded.Security, Icons.Rounded.Speed, Icons.Rounded.Dns)[i], null)
                    Text(name, Modifier.weight(1f).padding(horizontal = 12.dp))
                    Icon(Icons.Rounded.ChevronRight, null)
                }
            }
        }
    }
}

@Composable
private fun LeakPanel(en: Boolean, note: String) {
    var count by remember { mutableIntStateOf(0) }
    var result by remember { mutableStateOf<List<Observation>?>(null) }
    var error by remember { mutableStateOf(false) }
    LaunchedEffect(count) {
        if (count == 0) return@LaunchedEffect
        error = false
        result = null
        try {
            result = withTimeoutOrNull(45000) { leakTest(count) }
            error = result == null
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { error = true }
        FieldTestLogger.logEvent("DNS_TEST", "queries=$count success=" + !error)
        count = 0
    }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item { Text(note) }
        item { Text(en.t("Başlatınca bash.ws, genel IP adresini ve rastgele test alanlarına sorgu gönderen DNS sunucularını görür. Adresler günlüğe yazılmaz.",
            "When started, bash.ws sees your public IP and the resolvers querying random test names. Addresses are not logged.")) }
        item {
            if (count == 0) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button({ count = 6 }) { Text(en.t("Standart · 6", "Standard · 6")) }
                OutlinedButton({ count = 36 }) { Text(en.t("Geniş · 36", "Extended · 36")) }
            } else LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        if (error) item { Text(en.t("Sonuç alınamadı. Sızıntı durumu bilinmiyor.", "No results. Leak status unknown.")) }
        result?.let { rows ->
            item { Text(en.t("Görülen DNS sunucuları", "Observed resolvers") + " · " + rows.count { it.dns },
                style = MaterialTheme.typography.titleMedium) }
            items(rows) {
                Card(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(12.dp)) {
                        Text(if (it.dns) "DNS" else en.t("Genel IP", "Public IP"), color = MaterialTheme.colorScheme.primary)
                        Text(it.address)
                        Text(it.operator, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            item { Text(en.t("Beklediğin sağlayıcıyla karşılaştır. Tanımadığın bir operatör olası sızıntı işaretidir. Tek başına sunucu sayısı veya ülke kanıt değildir.",
                "Compare with your expected provider. Unexpected operators may indicate a leak. Count or country alone is inconclusive.")) }
        }
    }
}

private fun copyDns(ctx: Context, host: String, en: Boolean) {
    ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Private DNS", host))
    val message = if (Build.VERSION.SDK_INT < 28) en.t("Kopyalandı. Özel DNS için Android 9 gerekir.", "Copied. Private DNS requires Android 9.")
    else {
        val opened = listOf("android.settings.PRIVATE_DNS_SETTINGS", Settings.ACTION_WIRELESS_SETTINGS, Settings.ACTION_SETTINGS)
            .any { action -> runCatching { ctx.startActivity(Intent(action)) }.isSuccess }
        if (opened) en.t("Kopyalandı. Özel/Gizli DNS → Sağlayıcı ana makine adı → Yapıştır → Kaydet",
            "Copied. Private DNS → Provider hostname → Paste → Save")
        else en.t("Kopyalandı. Ayarlarda Özel DNS’i ara.", "Copied. Search settings for Private DNS.")
    }
    Toast.makeText(ctx, message, Toast.LENGTH_LONG).show()
}

@Composable
private fun BenchmarkPanel(en: Boolean, note: String) {
    val ctx = LocalContext.current
    val scores = remember { mutableStateMapOf<Resolver, Measurements>() }
    var running by remember { mutableStateOf(false) }
    var filter by remember { mutableStateOf("") }
    LaunchedEffect(running) {
        if (!running) return@LaunchedEffect
        resolvers.shuffled().chunked(4).forEach { group ->
            coroutineScope {
                group.forEach { server -> launch {
                    scores[server] = try { measureDns(server) }
                    catch (e: CancellationException) { throw e }
                    catch (_: Exception) { Measurements(emptyList()) }
                } }
            }
        }
        FieldTestLogger.logEvent("DNS_BENCH", "tested=" + scores.size + " valid=" + scores.values.count { it.median != null })
        running = false
    }
    val visible = resolvers.filter { it.toString().contains(filter.trim(), true) }
    val sorted = if (running) visible else visible.sortedBy { scores[it]?.median ?: Long.MAX_VALUE }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            Text(note)
            Text(en.t("Tüm sağlayıcılara 1 ısınma ve 5 sabit alan adı sorgusu gönderilir. Sıralama en az 3 geçerli yanıtın ortanca süresine göre yapılır. Düşük değer daha hızlıdır.",
                "Each provider receives a warm-up and five fixed queries. Ranked by median of at least three valid replies. Lower is faster."),
                Modifier.padding(vertical = 8.dp), style = MaterialTheme.typography.bodySmall)
            Text(en.t("Kopyala simgesi Android ağ ayarlarını açar. Özel/Gizli DNS → Sağlayıcı ana makine adı alanına yapıştırıp kaydet.",
                "Copy opens Android network settings. Paste into Private DNS → Provider hostname and save."), style = MaterialTheme.typography.bodySmall)
            Button({ if (!running) scores.clear(); running = !running }, Modifier.fillMaxWidth()) {
                Text((if (running) en.t("Durdur", "Stop") else en.t("Tümünü ölç", "Test all")) +
                    " · " + scores.size + "/" + resolvers.size)
            }
            if (running) LinearProgressIndicator({ scores.size.toFloat() / resolvers.size }, Modifier.fillMaxWidth())
            if (!running && scores.isNotEmpty() && scores.values.none { it.median != null })
                Text(en.t("Yeterli yanıt yok. Ağ, TLS 853 bağlantılarını engelliyor olabilir.", "Insufficient replies. Your network may block TLS port 853."))
            OutlinedTextField(filter, { filter = it }, Modifier.fillMaxWidth(), singleLine = true,
                label = { Text(en.t("Sağlayıcı veya filtre ara", "Search providers or filters")) })
        }
        items(sorted, key = { it.host }) { server ->
            Card(Modifier.fillMaxWidth()) {
                Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(server.name, style = MaterialTheme.typography.titleMedium)
                        Text(en.t(server.tr, server.en), style = MaterialTheme.typography.bodySmall)
                        Text(server.host, color = MaterialTheme.colorScheme.primary)
                        scores[server]?.let { score ->
                            val t = score.times
                            Text((score.median?.let { en.t("Ortanca", "Median") + " $it ms" }
                                ?: en.t("Yetersiz yanıt", "Insufficient replies")) + " · " + t.size + "/5")
                            if (t.isNotEmpty()) Text(en.t("Min / Ort / Maks", "Min / Avg / Max") +
                                "  " + t.min() + " / " + t.average().toInt() + " / " + t.max() + " ms", style = MaterialTheme.typography.bodySmall)
                        }
                    }
                    IconButton({ copyDns(ctx, server.host, en) }) {
                        Icon(Icons.Rounded.ContentCopy, en.t("Kopyala ve ayarları aç", "Copy and open settings") + " · " + server.name)
                    }
                }
            }
        }
    }
}

internal fun allowedSite(url: String, host: String): Boolean = runCatching {
    val uri = java.net.URI(url)
    uri.scheme == "https" && uri.userInfo == null && uri.port in listOf(-1, 443) &&
        (uri.host == host || uri.host == host.removePrefix("www."))
}.getOrDefault(false)

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun SpeedPanel(en: Boolean, note: String) {
    val sites = mapOf("Ookla Speedtest" to "www.speedtest.net", "FAST.com" to "fast.com",
        "Cloudflare Speed Test" to "speed.cloudflare.com")
    var host by remember { mutableStateOf<String?>(null) }
    var failed by remember { mutableStateOf(false) }
    val site = host
    if (site == null) {
        LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            item { Text(note) }
            item { Text(en.t("Seçtiğin site IP adresini görür. Test otomatik başlayabilir ve yüksek miktarda mobil veri kullanabilir.",
                "Your chosen site sees your IP. Tests may start automatically and use substantial mobile data.")) }
            items(sites.keys.toList()) { title ->
                OutlinedButton({ failed = false; host = sites[title] }, Modifier.fillMaxWidth()) { Text(title) }
            }
        }
    } else {
        TextButton({ host = null }) { Text(en.t("‹ Site seç", "‹ Choose site") + "   ·   $site") }
        if (failed) Text(en.t("Site yüklenemedi. Başka bir test seç.", "Site unavailable. Choose another test."))
        else AndroidView(factory = { context ->
            WebView(context).apply {
                settings.apply {
                    allowFileAccess = false
                    allowContentAccess = false
                    mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                    javaScriptEnabled = true
                    domStorageEnabled = true
                    javaScriptCanOpenWindowsAutomatically = false
                    setSupportMultipleWindows(false)
                    setGeolocationEnabled(false)
                }
                CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)
                webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                        if (request.isForMainFrame) !allowedSite(request.url.toString(), site)
                        else request.url.scheme != "https"

                    override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
                        if (request.isForMainFrame) failed = true
                    }

                    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                        failed = true
                        return true
                    }
                }
                loadUrl("https://$site/")
            }
        }, modifier = Modifier.fillMaxSize(), onRelease = { it.stopLoading(); it.destroy() })
    }
}
