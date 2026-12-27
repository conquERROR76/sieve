package com.sieve.android.ui

import android.annotation.SuppressLint
import android.content.*
import androidx.core.net.toUri
import android.os.Build
import android.provider.Settings
import android.webkit.*
import android.widget.Toast
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Chat
import androidx.compose.material.icons.automirrored.rounded.MenuBook
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.*
import com.sieve.android.core.*
import com.sieve.android.ui.theme.BykyoGold
import com.sieve.android.ui.theme.BykyoGoldDark
import com.sieve.android.ui.theme.BykyoOnGold
import kotlinx.coroutines.*

@Composable
internal fun Panel(title: String, close: () -> Unit, body: @Composable () -> Unit) {
    Dialog(close, DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.safeDrawingPadding().imePadding().padding(horizontal = 16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
                    IconButton(close) { Icon(Icons.Rounded.Close, "Close") }
                }
                body()
            }
        }
    }
}

@Composable
fun GlossaryButton(lang: AppLang) {
    var open by rememberSaveable { mutableStateOf(false) }
    val title = lang.pick("Terimler sözlüğü", "Glossary", "قاموس المصطلحات", "Словарь терминов")
    IconButton({ open = true }) { Icon(Icons.AutoMirrored.Rounded.MenuBook, title) }
    if (open) Panel(title, { open = false }) {
        var filter by rememberSaveable { mutableStateOf("") }
        OutlinedTextField(
            filter, { filter = it }, Modifier.fillMaxWidth(), singleLine = true,
            label = {
                Text(
                    lang.pick(
                        "Terim veya açıklama ara",
                        "Search terms and definitions",
                        "ابحث في المصطلحات والشرح",
                        "Поиск терминов и описаний"
                    )
                )
            }
        )
        val entries = glossary.filter { it.contains(filter.trim(), true) }
        LazyColumn {
            if (entries.isEmpty()) item { Text(lang.pick("Eşleşme yok", "No matches", "لا توجد نتائج", "Ничего не найдено")) }
            items(entries) {
                val parts = it.split('|')
                val descIdx = when (lang) {
                    AppLang.TR -> 1
                    AppLang.EN -> 2
                    AppLang.AR -> 3
                    AppLang.RU -> 4
                }
                Text(
                    parts[0],
                    Modifier.padding(top = 16.dp),
                    color = MaterialTheme.colorScheme.primary,
                    style = MaterialTheme.typography.titleMedium
                )
                Text(parts.getOrElse(descIdx) { parts[1] }, Modifier.padding(vertical = 8.dp))
                HorizontalDivider()
            }
        }
    }
}

/**
 * Exact PC Sieve sidebar footer layout:
 * - Top row: 2 side-by-side cards ([Öneri / Ulaş] + [GitHub])
 * - Bottom row: Full-width golden shimmer button ([Kahve Ismarla ✨] / buymeacoffee.com/bykyo)
 */
@Composable
fun DeveloperLinks(lang: AppLang) {
    val ctx = LocalContext.current
    fun open(url: String) {
        runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) }
            .onFailure {
                Toast.makeText(
                    ctx,
                    lang.pick("Bağlantı açılamadı", "Cannot open link", "تعذر فتح الرابط", "Не удалось открыть ссылку"),
                    Toast.LENGTH_SHORT
                ).show()
            }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 4.dp, bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
        Spacer(Modifier.height(2.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            OutlinedButton(
                onClick = { open("https://github.com/conquERROR76/sieve/issues/new?title=Question") },
                modifier = Modifier.weight(1f),
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 12.dp)
            ) {
                Icon(Icons.AutoMirrored.Rounded.Chat, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    text = lang.pick("Öneri / Ulaş", "Feedback", "اقتراح / تواصل", "Отзыв / Связь"),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            OutlinedButton(
                onClick = { open("https://github.com/conquERROR76") },
                modifier = Modifier.weight(1f),
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 12.dp)
            ) {
                Icon(Icons.Rounded.Code, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    text = "GitHub",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }

        // PC-style golden "Buy Me a Coffee" full-width card button
        Card(
            onClick = { open("https://buymeacoffee.com/bykyo") },
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(14.dp),
            border = BorderStroke(1.dp, BykyoGold.copy(alpha = 0.65f)),
            colors = CardDefaults.cardColors(containerColor = Color.Transparent)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(
                        Brush.horizontalGradient(
                            listOf(
                                BykyoGold.copy(alpha = 0.22f),
                                BykyoGoldDark.copy(alpha = 0.14f)
                            )
                        )
                    )
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(CircleShape)
                        .background(BykyoGold),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Rounded.LocalCafe,
                        contentDescription = null,
                        tint = BykyoOnGold,
                        modifier = Modifier.size(18.dp)
                    )
                }
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = lang.pick("Kahve Ismarla ✨", "Buy Me a Coffee ✨", "ادعم المطور بقهوة ✨", "Угостить кофе ✨"),
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = BykyoGold
                    )
                    Text(
                        text = "buymeacoffee.com/bykyo",
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Icon(
                    imageVector = Icons.Rounded.ChevronRight,
                    contentDescription = null,
                    tint = BykyoGold
                )
            }
        }
    }
}

@Composable
fun NetworkTools(
    lang: AppLang,
    onApplyCustomDns: (String) -> Unit = {},
) {
    var selected by rememberSaveable { mutableIntStateOf(-1) }
    val names = listOf(
        lang.pick("DNS sızıntı testi", "DNS leak test", "اختبار تسرب DNS", "Тест утечки DNS"),
        lang.pick("İnternet hız testi", "Internet speed test", "اختبار سرعة الإنترنت", "Тест скорости интернета"),
        lang.pick("DNS hız testi ve Özel DNS", "DNS benchmark & Private DNS", "قياس سرعة DNS و DNS الخاص", "Тест скорости DNS и Частный DNS")
    )
    val note = lang.pick(
        "Testler Sieve tünelinin dışındaki bağlantıyı ölçer. Diğer uygulamaların sonuçları farklı olabilir.",
        "Tests use the connection outside Sieve’s tunnel. Other apps may get different results.",
        "تقيس الاختبارات الاتصال خارج نفق Sieve. قد تختلف النتائج في التطبيقات الأخرى.",
        "Тесты измеряют соединение вне туннеля Sieve. Результаты в других приложениях могут отличаться."
    )
    if (selected in names.indices) Panel(names[selected], { selected = -1 }) {
        when (selected) {
            0 -> LeakPanel(lang, note)
            1 -> SpeedPanel(lang, note)
            2 -> BenchmarkPanel(lang, note, onApplyCustomDns)
        }
    }
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp)) {
            Text(
                lang.pick("Ağ araçları", "Network tools", "أدوات الشبكة", "Сетевые инструменты"),
                style = MaterialTheme.typography.titleMedium
            )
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
private fun LeakPanel(lang: AppLang, note: String) {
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
        item { Text(note, style = MaterialTheme.typography.bodySmall) }
        item {
            Text(
                lang.pick(
                    "Başlatınca bash.ws, genel IP adresini ve rastgele test alanlarına sorgu gönderen DNS sunucularını görür. Adresler günlüğe yazılmaz.",
                    "When started, bash.ws sees your public IP and the resolvers querying random test names. Addresses are not logged.",
                    "عند البدء، يرى bash.ws عنوان IP العام وخوادم DNS التي تستعلم عن نطاقات اختبار عشوائية. لا يتم تسجيل العناوين.",
                    "При запуске bash.ws видит ваш внешний IP и DNS-серверы, запрашивающие случайные тестовые домены. Адреса не сохраняются."
                ),
                style = MaterialTheme.typography.bodySmall
            )
        }
        item {
            if (count == 0) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button({ count = 6 }) { Text(lang.pick("Standart · 6", "Standard · 6", "قياسي · 6", "Стандарт · 6")) }
                OutlinedButton({ count = 36 }) { Text(lang.pick("Geniş · 36", "Extended · 36", "موسّع · 36", "Расширенный · 36")) }
            } else LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        if (error) item {
            Text(
                lang.pick(
                    "Sonuç alınamadı. Sızıntı durumu bilinmiyor.",
                    "No results. Leak status unknown.",
                    "تعذر الحصول على نتائج. حالة التسرب غير معروفة.",
                    "Нет результатов. Статус утечки неизвестен."
                )
            )
        }
        result?.let { rows ->
            item {
                Text(
                    lang.pick("Görülen DNS sunucuları", "Observed resolvers", "خوادم DNS المرصودة", "Обнаруженные DNS-серверы") + " · " + rows.count { it.dns },
                    style = MaterialTheme.typography.titleMedium
                )
            }
            items(rows) {
                Card(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(12.dp)) {
                        Text(
                            if (it.dns) "DNS" else lang.pick("Genel IP", "Public IP", "عنوان IP العام", "Внешний IP"),
                            color = MaterialTheme.colorScheme.primary
                        )
                        Text(it.address)
                        Text(it.operator, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            item {
                Text(
                    lang.pick(
                        "Beklediğin sağlayıcıyla karşılaştır. Tanımadığın bir operatör olası sızıntı işaretidir. Tek başına sunucu sayısı veya ülke kanıt değildir.",
                        "Compare with your expected provider. Unexpected operators may indicate a leak. Count or country alone is inconclusive.",
                        "قارن مع المزود المتوقع. ظهور مزود غير مألوف قد يشير إلى تسرب. العدد أو الدولة وحدهما ليسا دليلاً قاطعاً.",
                        "Сравните с ожидаемым провайдером. Незнакомый оператор может указывать на утечку. Количество серверов или страна сами по себе не доказательство."
                    ),
                    style = MaterialTheme.typography.bodySmall
                )
            }
        }
    }
}

private fun copyDns(ctx: Context, host: String, lang: AppLang) {
    ctx.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("Private DNS", host))
    val message = if (Build.VERSION.SDK_INT < 28) {
        lang.pick(
            "Kopyalandı. Özel DNS için Android 9 gerekir.",
            "Copied. Private DNS requires Android 9.",
            "تم النسخ. يتطلب DNS الخاص نظام أندرويد 9.",
            "Скопировано. Для Частного DNS требуется Android 9."
        )
    } else {
        val opened = listOf("android.settings.PRIVATE_DNS_SETTINGS", Settings.ACTION_WIRELESS_SETTINGS, Settings.ACTION_SETTINGS)
            .any { action -> runCatching { ctx.startActivity(Intent(action)) }.isSuccess }
        if (opened) {
            lang.pick(
                "Kopyalandı. Özel/Gizli DNS → Sağlayıcı ana makine adı → Yapıştır → Kaydet",
                "Copied. Private DNS → Provider hostname → Paste → Save",
                "تم النسخ. DNS الخاص ← اسم مضيف المزود ← لصق ← حفظ",
                "Скопировано. Частный DNS → Имя хоста провайдера → Вставить → Сохранить"
            )
        } else {
            lang.pick(
                "Kopyalandı. Ayarlarda Özel DNS’i ara.",
                "Copied. Search settings for Private DNS.",
                "تم النسخ. ابحث عن DNS الخاص في الإعدادات.",
                "Скопировано. Найдите «Частный DNS» в настройках."
            )
        }
    }
    Toast.makeText(ctx, message, Toast.LENGTH_LONG).show()
}

@Composable
private fun BenchmarkPanel(
    lang: AppLang,
    note: String,
    onApplyCustomDns: (String) -> Unit,
) {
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
    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // Compact header so 5+ DNS cards fit on screen immediately without scrolling
        item {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    lang.pick(
                        "27 DoT (:853) sağlayıcı ölçülür, en hızlısı en üste sıralanır. Kopyala ile Android Özel DNS'e veya Sieve'e uygula.",
                        "Benchmarks 27 DoT (:853) resolvers, sorted fastest first. Copy for Android Private DNS or apply directly to Sieve.",
                        "يقيس 27 خادم DoT (:853) ويرتب الأسرع أولاً. انسخ لـ DNS الخاص أو طبّق مباشرة في Sieve.",
                        "Тестирует 27 серверов DoT (:853) и сортирует по скорости. Скопируйте для Частного DNS или примените в Sieve."
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Button(
                        onClick = { if (!running) scores.clear(); running = !running },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(12.dp)
                    ) {
                        Text(
                            (if (running) lang.pick("Durdur", "Stop", "إيقاف", "Стоп")
                            else lang.pick("Tümünü ölç", "Test all", "اختبار الكل", "Проверить все")) +
                                " · " + scores.size + "/" + resolvers.size,
                            fontSize = 12.sp
                        )
                    }
                    OutlinedTextField(
                        value = filter,
                        onValueChange = { filter = it },
                        modifier = Modifier.weight(1f),
                        singleLine = true,
                        placeholder = { Text(lang.pick("Ara...", "Search...", "بحث...", "Поиск..."), fontSize = 12.sp) },
                        shape = RoundedCornerShape(12.dp)
                    )
                }
                if (running) LinearProgressIndicator({ scores.size.toFloat() / resolvers.size }, Modifier.fillMaxWidth())
                if (!running && scores.isNotEmpty() && scores.values.none { it.median != null }) {
                    Text(
                        lang.pick(
                            "Yeterli yanıt yok. Ağ, TLS 853 bağlantılarını engelliyor olabilir.",
                            "Insufficient replies. Your network may block TLS port 853.",
                            "لا توجد ردود كافية. قد تحظر شبكتك منفذ TLS 853.",
                            "Недостаточно ответов. Возможно, сеть блокирует порт TLS 853."
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error
                    )
                }
            }
        }
        items(sorted, key = { it.host }) { server ->
            Card(Modifier.fillMaxWidth(), shape = RoundedCornerShape(14.dp)) {
                Row(
                    Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(server.name, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                        Text(
                            if (lang == AppLang.TR) server.tr else server.en,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        Text(server.host, color = MaterialTheme.colorScheme.primary, fontSize = 11.sp)
                        scores[server]?.let { score ->
                            val t = score.times
                            Text(
                                (score.median?.let { lang.pick("Ortanca", "Median", "الوسيط", "Медиана") + " $it ms" }
                                    ?: lang.pick("Yetersiz yanıt", "Insufficient replies", "ردود غير كافية", "Мало ответов")) + " · " + t.size + "/5",
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                            if (t.isNotEmpty()) {
                                Text(
                                    lang.pick("Min / Ort / Maks", "Min / Avg / Max", "أدنى / متوسط / أقصى", "Мин / Сред / Макс") +
                                        "  " + t.min() + " / " + t.average().toInt() + " / " + t.max() + " ms",
                                    style = MaterialTheme.typography.bodySmall,
                                    fontSize = 10.sp
                                )
                            }
                        }
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        TextButton(
                            onClick = {
                                onApplyCustomDns("tls://${server.host}:853")
                                Toast.makeText(
                                    ctx,
                                    lang.pick(
                                        "Sieve DNS ayarlandı: ${server.name}",
                                        "Sieve DNS set: ${server.name}",
                                        "تم تعيين DNS في Sieve: ${server.name}",
                                        "DNS в Sieve задан: ${server.name}"
                                    ),
                                    Toast.LENGTH_SHORT
                                ).show()
                            },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                        ) {
                            Text(lang.pick("Sieve'e Uygula", "Use in Sieve", "تطبيق", "В Sieve"), fontSize = 11.sp)
                        }
                        IconButton({ copyDns(ctx, server.host, lang) }, modifier = Modifier.size(32.dp)) {
                            Icon(
                                Icons.Rounded.ContentCopy,
                                lang.pick("Kopyala ve ayarları aç", "Copy and open settings", "نسخ وفتح الإعدادات", "Копировать и открыть настройки") + " · " + server.name,
                                modifier = Modifier.size(18.dp)
                            )
                        }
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
private fun SpeedPanel(lang: AppLang, note: String) {
    val sites = mapOf(
        "Ookla Speedtest" to "www.speedtest.net",
        "FAST.com" to "fast.com",
        "Cloudflare Speed Test" to "speed.cloudflare.com"
    )
    var host by remember { mutableStateOf<String?>(null) }
    var failed by remember { mutableStateOf(false) }
    val site = host
    if (site == null) {
        LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            item { Text(note, style = MaterialTheme.typography.bodySmall) }
            item {
                Text(
                    lang.pick(
                        "Seçtiğin site IP adresini görür. Test otomatik başlayabilir ve yüksek miktarda mobil veri kullanabilir.",
                        "Your chosen site sees your IP. Tests may start automatically and use substantial mobile data.",
                        "يرى الموقع المختار عنوان IP الخاص بك. قد يبدأ الاختبار تلقائياً ويستهلك بيانات جوال عالية.",
                        "Выбранный сайт видит ваш IP. Тест может начаться автоматически и израсходовать много мобильного трафика."
                    ),
                    style = MaterialTheme.typography.bodySmall
                )
            }
            items(sites.keys.toList()) { title ->
                OutlinedButton({ failed = false; host = sites[title] }, Modifier.fillMaxWidth()) { Text(title) }
            }
        }
    } else {
        TextButton({ host = null }) {
            Text(lang.pick("‹ Site seç", "‹ Choose site", "‹ اختر موقعاً", "‹ Выбрать сайт") + "   ·   $site")
        }
        if (failed) {
            Text(
                lang.pick(
                    "Site yüklenemedi. Başka bir test seç.",
                    "Site unavailable. Choose another test.",
                    "تعذر تحميل الموقع. اختر اختباراً آخر.",
                    "Сайт недоступен. Выберите другой тест."
                )
            )
        } else AndroidView(factory = { context ->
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
