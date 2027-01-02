package com.sieve.android.ui

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PersistableBundle
import android.provider.Settings
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.sieve.android.BuildConfig
import com.sieve.android.core.AppLang
import com.sieve.android.core.DiscordApkManager
import com.sieve.android.core.SieveNative
import kotlinx.coroutines.*
import org.json.JSONObject

class GameToolsModel : ViewModel() {
    var room by mutableStateOf(JSONObject())
    var busy by mutableStateOf(false)
    var error by mutableStateOf(false)
    var diagnostic by mutableStateOf<JSONObject?>(null)
    var testing by mutableStateOf(false)
    var installed by mutableStateOf<DiscordApkManager.Installed?>(null)
    var latest by mutableStateOf<String?>(null)
    var checking by mutableStateOf(false)
    var progress by mutableStateOf<Float?>(null)
    var failed by mutableStateOf(false)
    var untrusted by mutableStateOf(false)

    private var autoRefreshed = false

    /** Runs once per screen lifetime; scrolling the card back into view must not refetch. */
    fun refreshOnce(context: Context) {
        if (autoRefreshed) return
        autoRefreshed = true
        refresh(context)
    }

    fun refresh(context: Context) {
        if (checking) return
        checking = true
        viewModelScope.launch {
            try {
                installed = withContext(Dispatchers.IO) { DiscordApkManager.installed(context) }
                latest = withContext(Dispatchers.IO) { DiscordApkManager.latest() }
            } finally { checking = false }
        }
    }

    fun changeRoom(action: () -> String) {
        if (busy) return
        busy = true
        viewModelScope.launch {
            val value = withContext(Dispatchers.IO) { runCatching { JSONObject(action()) }.getOrNull() }
            error = value == null || value.has("error")
            if (value != null && !error) room = value
            busy = false
        }
    }

    fun test() {
        if (testing) return
        testing = true
        viewModelScope.launch {
            diagnostic = withContext(Dispatchers.IO) {
                runCatching { JSONObject(SieveNative.nativeRunDiscordDiag()) }.getOrDefault(JSONObject())
            }
            testing = false
        }
    }

    fun download(context: Context, blocked: String) {
        if (progress != null) return
        progress = -1f
        failed = false
        untrusted = false
        viewModelScope.launch {
            try {
                withContext(Dispatchers.IO) {
                    DiscordApkManager.install(context, latest) { progress = it }
                }
            } catch (_: DiscordApkManager.Untrusted) {
                untrusted = true
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                failed = true
                Toast.makeText(context, blocked, Toast.LENGTH_LONG).show()
                openMirror(context)
            } finally { progress = null }
        }
    }
}

private fun openMirror(context: Context) {
    runCatching {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(DiscordApkManager.PAGE))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}

@Composable
private fun ToolCard(title: String, content: @Composable ColumnScope.() -> Unit) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            content()
        }
    }
}

@Composable
fun GameTools(lang: AppLang, model: GameToolsModel = viewModel()) {
    val context = LocalContext.current
    val app = context.applicationContext
    val scope = rememberCoroutineScope()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        if (!BuildConfig.IS_PLAY_STORE) {
            scope.launch { model.installed = withContext(Dispatchers.IO) { DiscordApkManager.installed(app) } }
        }
    }
    val room = model.room
    var code by remember { mutableStateOf("") }
    var port by rememberSaveable { mutableStateOf("25565") }
    var udp by rememberSaveable { mutableStateOf(false) }
    var name by rememberSaveable { mutableStateOf("") }
    var ready by remember { mutableStateOf(false) }
    val lifecycleOwner = LocalLifecycleOwner.current
    LaunchedEffect(lifecycleOwner) {
        if (!BuildConfig.IS_PLAY_STORE) {
            model.refreshOnce(app)
        }
        ready = withContext(Dispatchers.IO) {
            runCatching { SieveNative.ensureInitialized(app.filesDir.absolutePath) }.getOrDefault(false)
        }
        if (!ready) return@LaunchedEffect
        lifecycleOwner.lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                if (!model.busy) {
                    val status = withContext(Dispatchers.IO) {
                        runCatching { JSONObject(SieveNative.nativeVlanStatus()) }.getOrNull()
                    }
                    if (status != null && !model.busy) model.room = status
                }
                delay(2000)
            }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        ToolCard(lang.pick("Sanal LAN / Oyun odası", "Virtual LAN / Game room", "شبكة افتراضية / غرفة لعب", "Виртуальная сеть / Игровая комната")) {
            if (room.optString("mode", "idle") == "idle") {
                OutlinedTextField(name, { name = it.take(60) }, singleLine = true,
                    label = { Text(lang.pick("Oda adı", "Room name", "اسم الغرفة", "Название комнаты")) })
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(port, { port = it.filter(Char::isDigit).take(5) }, Modifier.weight(1f),
                        singleLine = true, label = { Text(lang.pick("Oyun portu", "Game port", "منفذ اللعبة", "Порт игры")) })
                    FilterChip(!udp, { udp = false }, { Text("TCP") })
                    FilterChip(udp, { udp = true }, { Text("UDP") })
                }
                Button({
                    val number = port.toIntOrNull() ?: return@Button
                    model.changeRoom { SieveNative.nativeVlanStartHost(name, number, udp) }
                }, enabled = ready && !model.busy && (port.toIntOrNull() ?: 0) in 1..65535) {
                    Text(lang.pick("Oda kur", "Host room", "إنشاء غرفة", "Создать комнату"))
                }
                OutlinedTextField(code, { code = it.take(4096) }, singleLine = true,
                    label = { Text(lang.pick("Davet kodu", "Invite code", "رمز الدعوة", "Код приглашения")) })
                OutlinedButton({ model.changeRoom { SieveNative.nativeVlanJoin(code) } },
                    enabled = ready && !model.busy && code.isNotBlank()) {
                    Text(lang.pick("Katıl", "Join", "انضمام", "Войти"))
                }
            } else {
                Text(room.optString("room_name") + " · " + room.optString("proto").uppercase() + " · " + room.optInt("game_port"))
                Text(lang.pick("Bağlı oyuncular", "Connected peers", "المتصلون", "Подключено") + " · " + room.optInt("active_peers"))
                if (room.optBoolean("cgnat_warning")) Text("⚠ CGNAT", color = MaterialTheme.colorScheme.error)
                if (!room.isNull("local_connect_addr")) Text(room.optString("local_connect_addr"))
                if (!room.isNull("invite_code")) {
                    val invite = room.optString("invite_code")
                    Row {
                        TextButton({
                            // The invite contains the room key: keep it out of clipboard previews.
                            val clip = ClipData.newPlainText("Sieve LAN", invite)
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                clip.description.extras = PersistableBundle().apply {
                                    putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
                                }
                            }
                            runCatching { context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(clip) }
                        }) { Text(lang.pick("Kodu kopyala", "Copy code", "نسخ الرمز", "Копировать код")) }
                        TextButton({
                            runCatching {
                                context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).apply {
                                    type = "text/plain"
                                    putExtra(Intent.EXTRA_TEXT, invite)
                                }, null))
                            }
                        }) { Text(lang.pick("Paylaş", "Share", "مشاركة", "Поделиться")) }
                    }
                }
                Button({ model.changeRoom { SieveNative.nativeVlanStop() } }, enabled = !model.busy) {
                    Text(lang.pick("Odadan ayrıl", "Leave room", "مغادرة", "Выйти"))
                }
            }
            if (model.busy) LinearProgressIndicator()
            if (model.error) Text(lang.pick("Oda açılamadı", "Cannot open room", "تعذّر فتح الغرفة", "Не удалось открыть комнату"))
        }
        ToolCard(lang.pick("Discord erişim ve ses (UDP)", "Discord access and voice (UDP)", "اتصال وصوت Discord (UDP)", "Доступ и голос Discord (UDP)")) {
            Button({ model.test() }, enabled = ready && !model.testing) {
                Text(lang.pick("Tanıla", "Run diagnostics", "تشخيص", "Диагностика") + " · 3 s")
            }
            if (model.testing) LinearProgressIndicator()
            else model.diagnostic?.let { result ->
                val steps = result.optJSONObject("access")?.optJSONArray("steps")
                if (steps == null) Text("Discord · " + lang.pick("Zaman aşımı", "Timeout", "انتهت المهلة", "Время ожидания истекло"))
                else repeat(steps.length()) { i ->
                    val step = steps.optJSONObject(i) ?: return@repeat
                    Text((if (step.optBoolean("ok")) "✓ " else "✕ ") + step.optString("target") + " · " + step.optLong("latency_ms") + " ms")
                }
                Text(if (result.optBoolean("udp")) "✓ UDP / STUN" else "✕ UDP / STUN")
            }
        }
        if (!BuildConfig.IS_PLAY_STORE) {
        ToolCard(lang.pick("Discord indir / güncelle", "Download / update Discord", "تنزيل / تحديث Discord", "Скачать / обновить Discord")) {
            val blocked = lang.pick("İndirme başarısız. APKMirror açılıyor.", "Download failed. Opening APKMirror.", "فشل التنزيل. جارٍ فتح APKMirror.", "Ошибка загрузки. Открывается APKMirror.")
            val permission = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
                if (app.packageManager.canRequestPackageInstalls()) model.download(app, blocked)
            }
            Text(lang.pick("Yüklü", "Installed", "المثبت", "Установлено") + " · " + (model.installed?.name ?: "—"))
            Text(lang.pick("Son sürüm", "Latest version", "أحدث إصدار", "Последняя версия") + " · " + (model.latest ?: if (model.checking) "…" else "—"))
            if (DiscordApkManager.newer(model.latest, model.installed))
                SuggestionChip({ model.refresh(app) }, { Text(lang.pick("Güncelleme hazır", "Update available", "يتوفر تحديث", "Доступно обновление")) })
            Button({
                if (app.packageManager.canRequestPackageInstalls()) model.download(app, blocked)
                else runCatching {
                    permission.launch(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + app.packageName)))
                }.onFailure {
                    // Some TV / tablet builds have no such settings screen.
                    runCatching { permission.launch(Intent(Settings.ACTION_SECURITY_SETTINGS)) }
                }
            }, enabled = model.progress == null && !model.checking &&
                (model.installed == null || model.latest == null || DiscordApkManager.newer(model.latest, model.installed))) {
                Text(lang.pick("İndir ve kur", "Download and install", "تنزيل وتثبيت", "Скачать и установить"))
            }
            model.progress?.let { if (it < 0) LinearProgressIndicator() else LinearProgressIndicator(progress = { it }) }
            if (model.untrusted) Text(lang.pick("İmza doğrulanamadı. Kurulum durduruldu.", "Unverified signature. Installation stopped.", "توقّف التثبيت لتعذّر التحقق من التوقيع.", "Подпись не подтверждена. Установка остановлена."))
            if (model.failed) Text(blocked)
            Row {
                TextButton({ model.refresh(app) }, enabled = !model.checking) { Text(lang.pick("Kontrol et", "Check", "تحقق", "Проверить")) }
                TextButton({ openMirror(context) }) { Text("APKMirror ↗") }
            }
        }
        }
    }
}
