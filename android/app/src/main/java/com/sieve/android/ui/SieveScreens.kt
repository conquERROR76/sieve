package com.sieve.android.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Backup
import androidx.compose.material.icons.rounded.BatteryAlert
import androidx.compose.material.icons.rounded.Block
import androidx.compose.material.icons.rounded.Bolt
import androidx.compose.material.icons.rounded.BugReport
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Dns
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.FileDownload
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.Flag
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.FolderSpecial
import androidx.compose.material.icons.rounded.HealthAndSafety
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Public
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material.icons.rounded.Radar
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Router
import androidx.compose.material.icons.rounded.School
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.SportsEsports
import androidx.compose.material.icons.rounded.SyncAlt
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.VpnLock
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.sieve.android.core.DailyLogFileInfo
import com.sieve.android.core.FieldTestLogger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sieve.android.core.AndroidConfigModel
import com.sieve.android.core.AppLang
import com.sieve.android.core.DEFAULT_SPLIT_DNS_SUFFIXES
import com.sieve.android.core.DailyStatPoint
import com.sieve.android.core.DiagnoseResultModel
import com.sieve.android.core.DomainGroupModel
import com.sieve.android.core.EngineStatusModel
import com.sieve.android.core.HealthScanModel
import com.sieve.android.core.InstalledAppInfo
import com.sieve.android.core.LiveTrafficItem
import com.sieve.android.core.MissingCdnCandidateModel
import com.sieve.android.core.ServicePackModel
import com.sieve.android.core.SievePrefs
import com.sieve.android.core.SieveStrings
import com.sieve.android.core.TunnelTestResultModel
import com.sieve.android.core.UpdateCheckResult
import com.sieve.android.core.WifiSecurityAuditModel
import com.sieve.android.ui.theme.BykyoGold
import com.sieve.android.ui.theme.BykyoGoldDark
import com.sieve.android.ui.theme.BykyoOnGold
import com.sieve.android.ui.theme.SieveAmber
import com.sieve.android.ui.theme.SieveAmberDim
import com.sieve.android.ui.theme.SieveBlue
import com.sieve.android.ui.theme.SieveGreen
import com.sieve.android.ui.theme.SieveGreenDim
import com.sieve.android.ui.theme.SievePurple
import com.sieve.android.ui.theme.SieveRed
import com.sieve.android.ui.theme.SieveRedDim

@Composable
fun HomeTab(
    gameTools: @Composable () -> Unit,
    status: EngineStatusModel,
    config: AndroidConfigModel,
    strings: SieveStrings,
    dailyStats: List<DailyStatPoint>,
    transportLabel: String,
    autoKykActive: Boolean,
    isBatteryOptimized: Boolean,
    wifiAudit: WifiSecurityAuditModel?,
    isAuditingWifi: Boolean,
    onToggleVpn: () -> Unit,
    onUpdateConfig: (AndroidConfigModel) -> Unit,
    onUpdateConfigAndRebuildTun: (AndroidConfigModel) -> Unit = onUpdateConfig,
    onRequestBatteryWhitelist: () -> Unit,
    onAuditWifiSecurity: () -> Unit,
    autoKykActiveOverride: Boolean = false,
    autoEduroamActive: Boolean = false,
    autoBankingShieldActive: Boolean = false,
    currentWifiSsid: String? = null,
    isCurrentWifiTrusted: Boolean = false,
    liveDownloadBps: Long = 0L,
    liveUploadBps: Long = 0L,
    connectedSinceMs: Long = 0L,
    onApplyCustomDns: (String) -> Unit = {},
) {
    val lang = strings.lang
    val active = status.running
    val isBykyo = config.themeMode == "bykyo"
    val primaryAccent = MaterialTheme.colorScheme.primary
    val onPrimaryAccent = MaterialTheme.colorScheme.onPrimary
    val ringColor by animateColorAsState(
        targetValue = if (active) SieveGreen else primaryAccent,
        animationSpec = tween(400),
        label = "ringColor"
    )
    val haloScale by animateFloatAsState(
        targetValue = if (active) 1.04f else 1.0f,
        animationSpec = tween(350),
        label = "haloScale"
    )
    val dohDisplayLabel = when (config.dohProvider) {
        "auto" -> lang.pick("Otomatik DoH", "Auto DoH", "DoH تلقائي", "Авто DoH")
        "cloudflare" -> "Cloudflare"
        "google" -> "Google"
        "ad_guard" -> "AdGuard"
        "ad_guard_ad_block" -> lang.pick("AdGuard Reklam Engel", "AdGuard AdBlock", "AdGuard مانع الإعلانات", "AdGuard Блок рекламы")
        "open_dns" -> "OpenDNS"
        "custom" -> lang.pick("Özel DoH", "Custom DoH", "DoH مخصص", "Свой DoH")
        else -> status.dohProvider
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Hero Shield Sieve Connect Button
        item {
            Card(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(24.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 24.dp, horizontal = 20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(
                        text = strings.slogan,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = if (isBykyo) BykyoGold.copy(alpha = 0.9f) else MaterialTheme.colorScheme.primary
                    )
                    Spacer(Modifier.height(14.dp))
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier.size(152.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(146.dp)
                                .graphicsLayer {
                                    scaleX = haloScale
                                    scaleY = haloScale
                                }
                                .clip(CircleShape)
                                .background(ringColor.copy(alpha = if (active) 0.16f else 0.08f))
                        )
                        if (active) {
                            Box(
                                modifier = Modifier
                                    .size(134.dp)
                                    .clip(CircleShape)
                                    .border(1.5.dp, ringColor.copy(alpha = 0.35f), CircleShape)
                            )
                        }
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .size(120.dp)
                                .clip(CircleShape)
                                .background(
                                    Brush.verticalGradient(
                                        when {
                                            active -> listOf(Color(0xFF16A34A), Color(0xFF15803D))
                                            isBykyo -> listOf(BykyoGold, BykyoGoldDark)
                                            else -> listOf(primaryAccent, primaryAccent.copy(alpha = 0.78f))
                                        }
                                    )
                                )
                                .border(
                                    2.dp,
                                    if (!active && isBykyo) Color(0xFFFDE047) else Color.White.copy(alpha = 0.22f),
                                    CircleShape
                                )
                                .clickable { onToggleVpn() }
                        ) {
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                SieveKalkanLogo(
                                    modifier = Modifier.size(46.dp),
                                    active = active,
                                    rimColor = if (active) Color.White else if (isBykyo) BykyoGold else Color.White,
                                    fillColor = Color(0xFF09090B)
                                )
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    text = if (active) strings.stop else strings.connect,
                                    color = if (active) Color.White else if (isBykyo) BykyoOnGold else onPrimaryAccent,
                                    fontWeight = FontWeight.ExtraBold,
                                    fontSize = 13.sp,
                                    letterSpacing = 1.sp
                                )
                            }
                        }
                    }

                    Spacer(Modifier.height(12.dp))
                    Text(
                        text = if (active) strings.statusActive else strings.statusReady,
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                        color = if (active) SieveGreen else MaterialTheme.colorScheme.onSurface
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = if (active)
                            "$transportLabel · $dohDisplayLabel · ${if (config.ipv6Enabled) "IPv4+IPv6" else "IPv4"}"
                        else
                            strings.heroSubIdle,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )

                    Spacer(Modifier.height(10.dp))
                    Surface(
                        shape = RoundedCornerShape(50),
                        color = if (autoKykActive) SieveAmberDim else if (active) SieveGreenDim else MaterialTheme.colorScheme.surfaceVariant
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.SyncAlt,
                                contentDescription = null,
                                tint = if (autoKykActive) SieveAmber else if (active) SieveGreen else MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(15.dp)
                            )
                            Spacer(Modifier.width(6.dp))
                            Text(
                                text = when {
                                    autoKykActive || autoKykActiveOverride -> strings.autoKykBadge
                                    autoEduroamActive -> lang.pick(
                                        "Eduroam modu · Yerel reklam engel açık",
                                        "Eduroam mode · Local AdBlock on",
                                        "وضع Eduroam · مانع الإعلانات المحلي نشط",
                                        "Режим Eduroam · Локальный блок рекламы вкл."
                                    )
                                    autoBankingShieldActive -> lang.pick(
                                        "Bilinmeyen Wi-Fi · Banka modu açık",
                                        "Untrusted Wi-Fi · Bank Shield on",
                                        "واي فاي غير موثوق · درع البنوك نشط",
                                        "Неизвестный Wi-Fi · Щит банков вкл."
                                    )
                                    isCurrentWifiTrusted && !currentWifiSsid.isNullOrBlank() -> lang.pick(
                                        "Güvenli Wi-Fi: $currentWifiSsid",
                                        lang.formatText("Trusted Wi-Fi: @0", "$currentWifiSsid"),
                                        "واي فاي موثوق: $currentWifiSsid",
                                        "Доверенный Wi-Fi: $currentWifiSsid"
                                    )
                                    else -> strings.netGuardBadge
                                },
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Medium,
                                color = if (autoKykActive || autoEduroamActive || autoBankingShieldActive) SieveAmber else if (active) SieveGreen else MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }
            }
        }

        // Live Counters (3 metrics)
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                MetricTile(
                    modifier = Modifier.weight(1f),
                    title = strings.metricTls,
                    value = "${status.bypassedCount}",
                    accent = SieveGreen
                )
                MetricTile(
                    modifier = Modifier.weight(1f),
                    title = strings.metricAds,
                    value = "${status.adsBlocked}",
                    accent = SieveAmber
                )
                MetricTile(
                    modifier = Modifier.weight(1f),
                    title = strings.metricLatency,
                    value = if (status.avgLatencyMs > 0) "${status.avgLatencyMs} ms" else "—",
                    accent = MaterialTheme.colorScheme.primary
                )
            }
        }

        // Session Download & Upload Indicator + Uptime
        item {
            SessionTrafficCard(
                active = active,
                downloadBytes = status.rxBytes,
                uploadBytes = status.txBytes,
                downloadBps = liveDownloadBps,
                uploadBps = liveUploadBps,
                connectedSinceMs = connectedSinceMs,
                lang = lang,
            )
        }

        // 2x2 Quick Controls
        item {
            Text(
                text = strings.quickControls,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 4.dp)
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = lang.pick(
                    "Not: Aşağıdaki 4 hızlı kontrol ve Wi-Fi / Banka Kalkanı, yalnızca yukarıdaki BAĞLAN tuşuyla Sieve açıldığında aktif olur.",
                    "Note: The 4 quick controls below and Wi-Fi / Bank Shield only take effect when Sieve is connected above.",
                    "ملاحظة: عناصر التحكم الأربعة أدناه ودرع الواي فاي / البنوك تعمل فقط عند تشغيل Sieve من زر الاتصال أعلاه.",
                    "Примечание: быстрые переключатели и Щит Wi-Fi / банков работают только при подключённом Sieve."
                ),
                fontSize = 11.sp,
                lineHeight = 15.sp,
                color = if (active) MaterialTheme.colorScheme.onSurfaceVariant else SieveAmber,
                modifier = Modifier.padding(horizontal = 4.dp)
            )
            Spacer(Modifier.height(8.dp))
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    QuickToggleCard(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Block,
                        title = strings.adBlock,
                        subtitle = if (config.adBlockEnabled) strings.adBlockOnSub else strings.off,
                        checked = config.adBlockEnabled,
                        accent = SieveAmber,
                        onToggle = {
                            onUpdateConfig(config.copy(adBlockEnabled = !config.adBlockEnabled))
                        }
                    )
                    QuickToggleCard(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.School,
                        title = strings.kykMode,
                        subtitle = if (config.kykMode || autoKykActive) strings.kykModeOnSub else strings.kykModeOffSub,
                        checked = config.kykMode || autoKykActive,
                        accent = SievePurple,
                        onToggle = {
                            onUpdateConfig(config.copy(kykMode = !config.kykMode))
                        }
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    QuickToggleCard(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Bolt,
                        title = strings.quicGuard,
                        subtitle = if (config.blockQuic) strings.quicOnSub else strings.quicOffSub,
                        checked = config.blockQuic,
                        accent = MaterialTheme.colorScheme.primary,
                        onToggle = {
                            onUpdateConfig(config.copy(blockQuic = !config.blockQuic))
                        }
                    )
                    QuickToggleCard(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Public,
                        title = strings.smartAuto,
                        subtitle = if (config.operationMode == "smart_auto") strings.smartAutoOnSub else strings.smartAutoOffSub,
                        checked = config.operationMode == "smart_auto",
                        accent = SieveGreen,
                        onToggle = {
                            val next = if (config.operationMode == "smart_auto") "whitelist_only" else "smart_auto"
                            onUpdateConfig(config.copy(operationMode = next))
                        }
                    )
                }
            }
        }

        // 1-Tap Social Media Crisis Mode Card
        item {
            val crisisOn = config.socialMediaCrisisMode
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable {
                        onUpdateConfig(config.copy(socialMediaCrisisMode = !crisisOn))
                    },
                shape = RoundedCornerShape(18.dp),
                colors = CardDefaults.cardColors(
                    containerColor = if (crisisOn) SieveRedDim else MaterialTheme.colorScheme.surface
                ),
                border = BorderStroke(
                    1.dp,
                    if (crisisOn) SieveRed.copy(alpha = 0.65f) else MaterialTheme.colorScheme.outline
                )
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Bolt,
                        contentDescription = null,
                        tint = if (crisisOn) SieveRed else SieveAmber,
                        modifier = Modifier.size(26.dp)
                    )
                    Spacer(Modifier.width(12.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = lang.pick(
                                "Sosyal Medya Kriz Modu (Tek Dokunuş)",
                                "Social Media Crisis Mode (1-Tap)",
                                "وضع أزمة التواصل الاجتماعي (بلمسة واحدة)",
                                "Кризисный режим соцсетей (в 1 касание)"
                            ),
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp,
                            color = if (crisisOn) SieveRed else MaterialTheme.colorScheme.onSurface
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = lang.pick(
                                "Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok ve Telegram için anında DPI aşımı",
                                "Instant DPI bypass for Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok & Telegram",
                                "تجاوز DPI فوري لـ Instagram و YouTube و WhatsApp و Ekşi Sözlük و X و TikTok و Telegram",
                                "Мгновенный обход DPI для Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok и Telegram"
                            ),
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    Spacer(Modifier.width(8.dp))
                    Switch(
                        checked = crisisOn,
                        onCheckedChange = { enabled ->
                            onUpdateConfig(config.copy(socialMediaCrisisMode = enabled))
                        }
                    )
                }
            }
        }

        // Eduroam / Campus Gaming Mode Card
        item {
            val gameOn = config.eduroamGamingMode
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable {
                        onUpdateConfigAndRebuildTun(config.copy(eduroamGamingMode = !gameOn))
                    },
                shape = RoundedCornerShape(18.dp),
                colors = CardDefaults.cardColors(
                    containerColor = if (gameOn) SievePurple.copy(alpha = 0.14f) else MaterialTheme.colorScheme.surface
                ),
                border = BorderStroke(
                    1.dp,
                    if (gameOn || autoEduroamActive) SievePurple.copy(alpha = 0.65f) else MaterialTheme.colorScheme.outline
                )
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        imageVector = Icons.Rounded.SportsEsports,
                        contentDescription = null,
                        tint = if (gameOn || autoEduroamActive) SievePurple else MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(26.dp)
                    )
                    Spacer(Modifier.width(12.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = lang.pick(
                                "Eduroam / Kampüs Oyun Modu",
                                "Eduroam / Campus Gaming Mode",
                                "وضع ألعاب Eduroam / الجامعة",
                                "Игровой режим Eduroam / Кампус"
                            ),
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp,
                            color = if (gameOn) SievePurple else MaterialTheme.colorScheme.onSurface
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = lang.pick(
                                "Oyunları Sieve'e dahil eder, kampüs FortiGate DPI + DNS engelini aşar. Üniversite UDP portlarını kesiyorsa Ayarlar → Özel Tünel'e port-443 VLESS/SOCKS5 bağla (TCP+UDP destekli).",
                                "Routes games through Sieve to bypass campus FortiGate DPI & DNS blocks. If your university blocks UDP ports at L4, connect a port-443 VLESS/SOCKS5 tunnel in Settings (TCP+UDP).",
                                "يمرّر الألعاب عبر Sieve لتجاوز حظر DPI و DNS الجامعي. إذا حظرت الجامعة منافذ UDP، اربط نفق VLESS/SOCKS5 بمنفذ 443 في الإعدادات (يدعم TCP+UDP).",
                                "Проводит игры через Sieve для обхода DPI и DNS Eduroam. Если кампус режет UDP-порты, подключите туннель VLESS/SOCKS5:443 в Настройках (TCP+UDP)."
                            ),
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    Spacer(Modifier.width(8.dp))
                    Switch(
                        checked = gameOn,
                        onCheckedChange = { enabled ->
                            onUpdateConfigAndRebuildTun(config.copy(eduroamGamingMode = enabled))
                        }
                    )
                }
            }
        }

        item { NetworkTools(lang, onApplyCustomDns) }
        item(key = "game-tools") { gameTools() }

        // Wi-Fi & Bank Shield Card
        item {
            PublicWifiBankShieldCard(
                config = config,
                strings = strings,
                status = status,
                wifiAudit = wifiAudit,
                isAuditing = isAuditingWifi,
                autoBankingActive = autoBankingShieldActive,
                autoEduroamActive = autoEduroamActive,
                currentWifiSsid = currentWifiSsid,
                isCurrentWifiTrusted = isCurrentWifiTrusted,
                onAuditClick = onAuditWifiSecurity,
                onToggleShield = { enabled ->
                    onUpdateConfig(config.copy(publicWifiShieldEnabled = enabled))
                }
            )
        }

        // Last 7 Days Statistics Bar Chart
        item {
            SevenDayStatsCard(
                title = strings.last7DaysTitle,
                points = dailyStats,
                lang = lang,
            )
        }

        // Battery Optimization Warning Card
        if (isBatteryOptimized) {
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = SieveAmberDim),
                    border = BorderStroke(1.dp, SieveAmber.copy(alpha = 0.4f))
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.BatteryAlert,
                            contentDescription = null,
                            tint = SieveAmber,
                            modifier = Modifier.size(28.dp)
                        )
                        Spacer(Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = strings.batteryTitle,
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 14.sp
                            )
                            Text(
                                text = strings.batterySub,
                                fontSize = 12.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Spacer(Modifier.width(8.dp))
                        OutlinedButton(onClick = onRequestBatteryWhitelist) {
                            Text(strings.batteryBtn, fontSize = 12.sp)
                        }
                    }
                }
            }
        }
        item { DeveloperLinks(lang) }
    }
}

@Composable
private fun SessionTrafficCard(
    active: Boolean,
    downloadBytes: Long,
    uploadBytes: Long,
    downloadBps: Long,
    uploadBps: Long,
    connectedSinceMs: Long = 0L,
    lang: AppLang = AppLang.TR,
) {
    var elapsedSec by remember(active, connectedSinceMs) { mutableStateOf(0L) }
    LaunchedEffect(active, connectedSinceMs) {
        if (!active || connectedSinceMs <= 0L) {
            elapsedSec = 0L
            return@LaunchedEffect
        }
        while (true) {
            elapsedSec = ((System.currentTimeMillis() - connectedSinceMs) / 1000L).coerceAtLeast(0L)
            delay(1000L)
        }
    }
    val uptimeText = if (active && connectedSinceMs > 0L) {
        val h = elapsedSec / 3600L
        val m = (elapsedSec % 3600L) / 60L
        val s = elapsedSec % 60L
        String.format(java.util.Locale.US, "%02d:%02d:%02d", h, m, s)
    } else "00:00:00"

    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(
            1.dp,
            if (active) SieveGreen.copy(alpha = 0.35f) else MaterialTheme.colorScheme.outline
        )
    ) {
        Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = lang.pick("↓ İndirme", "↓ Download", "↓ التنزيل", "↓ Загрузка"),
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = formatBytesUi(downloadBytes),
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        color = SieveGreen
                    )
                    Text(
                        text = if (active) formatRateUi(downloadBps) else lang.pick("Beklemede", "Idle", "خامل", "Ожидание"),
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Box(
                    modifier = Modifier
                        .width(1.dp)
                        .height(38.dp)
                        .background(MaterialTheme.colorScheme.outline)
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = lang.pick("↑ Yükleme", "↑ Upload", "↑ الرفع", "↑ Отдача"),
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = formatBytesUi(uploadBytes),
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.primary
                    )
                    Text(
                        text = if (active) formatRateUi(uploadBps) else lang.pick("Beklemede", "Idle", "خامل", "Ожидание"),
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            HorizontalDivider(color = MaterialTheme.colorScheme.outline.copy(alpha = 0.5f))
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = lang.pick("Bağlantı Süresi", "Session Uptime", "مدة الاتصال", "Время сессии"),
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Text(
                    text = uptimeText,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    fontFamily = FontFamily.Monospace,
                    color = if (active) SieveGreen else MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

private fun formatBytesUi(bytes: Long): String {
    val b = bytes.coerceAtLeast(0L)
    return when {
        b >= 1024L * 1024L * 1024L -> String.format(java.util.Locale.US, "%.2f GB", b / (1024.0 * 1024.0 * 1024.0))
        b >= 1024L * 1024L -> String.format(java.util.Locale.US, "%.1f MB", b / (1024.0 * 1024.0))
        b >= 1024L -> String.format(java.util.Locale.US, "%.1f KB", b / 1024.0)
        else -> "$b B"
    }
}

private fun formatRateUi(bytesPerSec: Long): String {
    val b = bytesPerSec.coerceAtLeast(0L)
    return when {
        b >= 1024L * 1024L -> String.format(java.util.Locale.US, "%.1f MB/s", b / (1024.0 * 1024.0))
        b >= 1024L -> "${b / 1024L} KB/s"
        else -> "$b B/s"
    }
}

@Composable
private fun MetricTile(
    modifier: Modifier = Modifier,
    title: String,
    value: String,
    accent: Color,
) {
    Card(
        modifier = modifier,
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            horizontalAlignment = Alignment.Start
        ) {
            Text(
                text = title,
                fontSize = 11.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = value,
                fontSize = 19.sp,
                fontWeight = FontWeight.Bold,
                color = accent
            )
        }
    }
}

@Composable
private fun QuickToggleCard(
    modifier: Modifier = Modifier,
    icon: ImageVector,
    title: String,
    subtitle: String,
    checked: Boolean,
    accent: Color,
    onToggle: () -> Unit,
) {
    Card(
        modifier = modifier.clickable { onToggle() },
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(
            containerColor = if (checked) accent.copy(alpha = 0.13f) else MaterialTheme.colorScheme.surface
        ),
        border = BorderStroke(
            1.dp,
            if (checked) accent.copy(alpha = 0.5f) else MaterialTheme.colorScheme.outline
        )
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = title,
                    tint = if (checked) accent else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(22.dp)
                )
                Box(
                    modifier = Modifier
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(if (checked) accent else MaterialTheme.colorScheme.outline)
                )
            }
            Spacer(Modifier.height(10.dp))
            Text(
                text = title,
                fontWeight = FontWeight.SemiBold,
                fontSize = 14.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = subtitle,
                fontSize = 11.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
fun PacksTab(
    packs: List<ServicePackModel>,
    config: AndroidConfigModel,
    strings: SieveStrings,
    onUpdateConfig: (AndroidConfigModel) -> Unit,
) {
    val lang = strings.lang
    var newDomain by remember { mutableStateOf("") }
    var newAdRule by remember { mutableStateOf("") }
    var adRuleIsWhitelist by remember { mutableStateOf(true) }
    var editingGroup by remember { mutableStateOf<DomainGroupModel?>(null) }
    var showGroupDialog by remember { mutableStateOf(false) }

    if (showGroupDialog) {
        val existing = editingGroup
        var grpName by remember(existing) { mutableStateOf(existing?.name ?: "") }
        var grpDomains by remember(existing) { mutableStateOf(existing?.domains?.joinToString("\n") ?: "") }
        var grpNote by remember(existing) { mutableStateOf(existing?.note ?: "") }
        var grpAlwaysRelay by remember(existing) { mutableStateOf(existing?.alwaysRelay ?: false) }

        AlertDialog(
            onDismissRequest = { showGroupDialog = false },
            title = {
                Text(
                    text = if (existing == null) lang.pick(
                        "Yeni Domain Grubu",
                        "New Domain Group",
                        "مجموعة نطاقات جديدة",
                        "Новая группа доменов"
                    ) else lang.pick(
                        "Domain Grubunu Düzenle",
                        "Edit Domain Group",
                        "تعديل مجموعة النطاقات",
                        "Редактировать группу доменов"
                    ),
                    fontWeight = FontWeight.Bold,
                    fontSize = 16.sp
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = grpName,
                        onValueChange = { grpName = it.take(80) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(lang.pick("Grup Adı", "Group Name", "اسم المجموعة", "Название группы")) },
                        placeholder = { Text(lang.pick("ör. İş Siteleri", "e.g. Work Sites", "مثلاً مواقع العمل", "напр. Рабочие сайты")) }
                    )
                    OutlinedTextField(
                        value = grpDomains,
                        onValueChange = { grpDomains = it },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(110.dp),
                        label = {
                            Text(
                                lang.pick(
                                    "Alan Adları (satır veya virgül ile)",
                                    "Domains (newline or comma separated)",
                                    "النطاقات (سطر جديد أو فاصلة)",
                                    "Домены (по строкам или через запятую)"
                                )
                            )
                        },
                        placeholder = { Text("example.com\napi.example.org") }
                    )
                    OutlinedTextField(
                        value = grpNote,
                        onValueChange = { grpNote = it.take(200) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(lang.pick("Not (isteğe bağlı)", "Note (optional)", "ملاحظة (اختياري)", "Заметка (необязательно)")) }
                    )
                    SettingsSwitchRow(
                        title = lang.pick(
                            "Her Zaman Tünelden Geçir (always_relay)",
                            "Always Route via Tunnel (always_relay)",
                            "التوجيه دائماً عبر النفق (always_relay)",
                            "Всегда через туннель (always_relay)"
                        ),
                        subtitle = lang.pick(
                            "BYO Tünel açıkken bu gruptaki siteler doğrudan tünel üzerinden çıkar",
                            "Routes this group through your BYO Tunnel when enabled",
                            "يوجّه هذه المجموعة عبر نفق BYO عند تفعيله",
                            "Направляет эту группу через ваш BYO-туннель при его включении"
                        ),
                        checked = grpAlwaysRelay,
                        onCheckedChange = { grpAlwaysRelay = it }
                    )
                }
            },
            confirmButton = {
                Button(onClick = {
                    val cleanName = grpName.trim()
                    val parsedDoms = grpDomains
                        .split('\n', ',', ';', ' ')
                        .mapNotNull { cleanDomainInput(it) }
                        .distinct()
                    if (cleanName.isNotEmpty() && parsedDoms.isNotEmpty()) {
                        val id = existing?.id ?: ("grp_" + cleanName.lowercase().replace(Regex("[^a-z0-9]+"), "_").trim('_').ifEmpty { "custom" } + "_" + (System.currentTimeMillis() % 10000))
                        val newGroup = DomainGroupModel(
                            id = id,
                            name = cleanName,
                            enabled = existing?.enabled ?: true,
                            alwaysRelay = grpAlwaysRelay,
                            domains = parsedDoms,
                            note = grpNote.trim(),
                        )
                        val updatedList = if (existing == null) {
                            config.customGroups + newGroup
                        } else {
                            config.customGroups.map { if (it.id == existing.id) newGroup else it }
                        }
                        onUpdateConfig(config.copy(customGroups = updatedList))
                        showGroupDialog = false
                    }
                }) {
                    Text(strings.save)
                }
            },
            dismissButton = {
                TextButton(onClick = { showGroupDialog = false }) {
                    Text(lang.pick("İptal", "Cancel", "إلغاء", "Отмена"))
                }
            }
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Text(
                text = strings.packsTitle,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )
            Text(
                text = strings.packsSub,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        // Custom DPI domain add
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedTextField(
                    value = newDomain,
                    onValueChange = { newDomain = it },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                    placeholder = {
                        Text(lang.pick(
                            "Özel DPI sitesi ekle (ör. discord.com)",
                            "Add custom DPI domain (e.g. discord.com)",
                            "أضف نطاق DPI مخصص (مثلاً discord.com)",
                            "Добавить свой домен DPI (напр. discord.com)"
                        ))
                    },
                    shape = RoundedCornerShape(14.dp)
                )
                Button(
                    onClick = {
                        val cleaned = cleanDomainInput(newDomain)
                        if (cleaned != null && !config.customDomains.contains(cleaned)) {
                            onUpdateConfig(config.copy(customDomains = config.customDomains + cleaned))
                            newDomain = ""
                        }
                    },
                    shape = RoundedCornerShape(14.dp),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp)
                ) {
                    Icon(Icons.Rounded.Add, contentDescription = lang.pick("Ekle", "Add", "إضافة", "Добавить"))
                }
            }
        }

        if (config.customDomains.isNotEmpty()) {
            item {
                DomainListCard(
                    title = lang.pick(
                        "Özel DPI Siteleri (${config.customDomains.size})",
                        lang.formatText("Custom DPI Sites (@0)", "${config.customDomains.size}"),
                        "مواقع DPI المخصصة (${config.customDomains.size})",
                        "Свои домены DPI (${config.customDomains.size})"
                    ),
                    domains = config.customDomains,
                    accent = SieveBlue,
                    lang = lang,
                    onRemove = { d ->
                        onUpdateConfig(config.copy(customDomains = config.customDomains - d))
                    }
                )
            }
        }

        // Custom Domain Groups & Per-Group always_relay
        item {
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Column(modifier = Modifier.padding(14.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                            Icon(Icons.Rounded.FolderSpecial, contentDescription = null, tint = SievePurple, modifier = Modifier.size(20.dp))
                            Spacer(Modifier.width(8.dp))
                            Column {
                                Text(
                                    text = lang.pick(
                                        "Özel Domain Grupları (${config.customGroups.size})",
                                        lang.formatText("Custom Domain Groups (@0)", "${config.customGroups.size}"),
                                        "مجموعات النطاقات المخصصة (${config.customGroups.size})",
                                        "Группы доменов (${config.customGroups.size})"
                                    ),
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 14.sp
                                )
                                Text(
                                    text = lang.pick(
                                        "Grup bazlı aç/kapa ve BYO Tünel (always_relay) yönlendirmesi",
                                        "Per-group toggle and BYO Tunnel (always_relay) routing",
                                        "تبديل لكل مجموعة وتوجيه نفق BYO (always_relay)",
                                        "Управление по группам и маршрутизация через туннель (always_relay)"
                                    ),
                                    fontSize = 11.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                        FilledTonalButtonOrOutlined(
                            label = lang.pick("+ Grup", "+ Group", "+ مجموعة", "+ Группа"),
                            onClick = {
                                editingGroup = null
                                showGroupDialog = true
                            }
                        )
                    }
                    if (config.customGroups.isNotEmpty()) {
                        Spacer(Modifier.height(10.dp))
                        config.customGroups.forEach { grp ->
                            Surface(
                                shape = RoundedCornerShape(12.dp),
                                color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f),
                                border = BorderStroke(
                                    1.dp,
                                    if (grp.enabled) SievePurple.copy(alpha = 0.4f) else MaterialTheme.colorScheme.outline
                                ),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 4.dp)
                            ) {
                                Column(modifier = Modifier.padding(10.dp)) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Row(verticalAlignment = Alignment.CenterVertically) {
                                                Text(grp.name, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                                if (grp.alwaysRelay) {
                                                    Spacer(Modifier.width(6.dp))
                                                    Surface(
                                                        color = SievePurple.copy(alpha = 0.18f),
                                                        shape = RoundedCornerShape(6.dp)
                                                    ) {
                                                        Text(
                                                            text = lang.pick("TÜNEL", "RELAY", "نفق", "ТУННЕЛЬ"),
                                                            color = SievePurple,
                                                            fontSize = 9.sp,
                                                            fontWeight = FontWeight.ExtraBold,
                                                            modifier = Modifier.padding(horizontal = 5.dp, vertical = 2.dp)
                                                        )
                                                    }
                                                }
                                            }
                                            Text(
                                                text = "${grp.domains.size} ${lang.pick("alan adı", "domains", "نطاق", "домен.")}" +
                                                    if (grp.note.isNotBlank()) " · ${grp.note}" else "",
                                                fontSize = 11.sp,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                        IconButton(
                                            onClick = {
                                                editingGroup = grp
                                                showGroupDialog = true
                                            },
                                            modifier = Modifier.size(30.dp)
                                        ) {
                                            Icon(Icons.Rounded.Edit, contentDescription = lang.pick("Düzenle", "Edit", "تعديل", "Изменить"), modifier = Modifier.size(16.dp))
                                        }
                                        IconButton(
                                            onClick = {
                                                onUpdateConfig(config.copy(customGroups = config.customGroups.filterNot { it.id == grp.id }))
                                            },
                                            modifier = Modifier.size(30.dp)
                                        ) {
                                            Icon(Icons.Rounded.Close, contentDescription = lang.pick("Sil", "Delete", "حذف", "Удалить"), tint = SieveRed, modifier = Modifier.size(16.dp))
                                        }
                                        Switch(
                                            checked = grp.enabled,
                                            onCheckedChange = { on ->
                                                onUpdateConfig(
                                                    config.copy(
                                                        customGroups = config.customGroups.map {
                                                            if (it.id == grp.id) it.copy(enabled = on) else it
                                                        }
                                                    )
                                                )
                                            }
                                        )
                                    }
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween
                                    ) {
                                        Text(
                                            text = lang.pick(
                                                "Her zaman tünelden geçir (always_relay)",
                                                "Always route via tunnel (always_relay)",
                                                "التوجيه دائماً عبر النفق (always_relay)",
                                                "Всегда через туннель (always_relay)"
                                            ),
                                            fontSize = 11.sp,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant
                                        )
                                        Switch(
                                            checked = grp.alwaysRelay,
                                            onCheckedChange = { relay ->
                                                onUpdateConfig(
                                                    config.copy(
                                                        customGroups = config.customGroups.map {
                                                            if (it.id == grp.id) it.copy(alwaysRelay = relay) else it
                                                        }
                                                    )
                                                )
                                            }
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // AdBlock Whitelist & Custom Blocklist
        item {
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Column(modifier = Modifier.padding(14.dp)) {
                    Text(
                        text = lang.pick(
                            "Reklam Engelleyici İzin & Özel Engel Listesi",
                            "Ad Blocker Allowlist & Custom Blocklist",
                            "قائمة السماح والحظر المخصص للإعلانات",
                            "Исключения и свой список блокировки рекламы"
                        ),
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 14.sp
                    )
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(
                            selected = adRuleIsWhitelist,
                            onClick = { adRuleIsWhitelist = true },
                            label = {
                                Text(
                                    lang.pick(
                                        "İzin Ver (${config.adblockWhitelist.size})",
                                        lang.formatText("Allow (@0)", "${config.adblockWhitelist.size}"),
                                        "سماح (${config.adblockWhitelist.size})",
                                        "Разрешить (${config.adblockWhitelist.size})"
                                    ),
                                    fontSize = 12.sp
                                )
                            }
                        )
                        FilterChip(
                            selected = !adRuleIsWhitelist,
                            onClick = { adRuleIsWhitelist = false },
                            label = {
                                Text(
                                    lang.pick(
                                        "Engelle (${config.adblockCustomBlock.size})",
                                        lang.formatText("Block (@0)", "${config.adblockCustomBlock.size}"),
                                        "حظر (${config.adblockCustomBlock.size})",
                                        "Блокировать (${config.adblockCustomBlock.size})"
                                    ),
                                    fontSize = 12.sp
                                )
                            }
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        OutlinedTextField(
                            value = newAdRule,
                            onValueChange = { newAdRule = it },
                            modifier = Modifier.weight(1f),
                            singleLine = true,
                            placeholder = {
                                Text(
                                    if (adRuleIsWhitelist) lang.pick(
                                        "Reklam engelinden muaf tut (ör. ads.example.com)",
                                        "Exempt from AdBlock (e.g. ads.example.com)",
                                        "استثناء من مانع الإعلانات (مثلاً ads.example.com)",
                                        "Исключить из блокировки (напр. ads.example.com)"
                                    ) else lang.pick(
                                        "Özel reklam/takipçi engelle (ör. tracker.site.com)",
                                        "Block custom ad/tracker (e.g. tracker.site.com)",
                                        "حظر إعلان/متتبع مخصص (مثلاً tracker.site.com)",
                                        "Заблокировать трекер (напр. tracker.site.com)"
                                    )
                                )
                            },
                            shape = RoundedCornerShape(12.dp)
                        )
                        Button(
                            onClick = {
                                val cleaned = cleanDomainInput(newAdRule) ?: return@Button
                                if (adRuleIsWhitelist) {
                                    if (!config.adblockWhitelist.contains(cleaned)) {
                                        onUpdateConfig(config.copy(adblockWhitelist = config.adblockWhitelist + cleaned))
                                    }
                                } else {
                                    if (!config.adblockCustomBlock.contains(cleaned)) {
                                        onUpdateConfig(config.copy(adblockCustomBlock = config.adblockCustomBlock + cleaned))
                                    }
                                }
                                newAdRule = ""
                            },
                            shape = RoundedCornerShape(12.dp)
                        ) {
                            Icon(Icons.Rounded.Add, contentDescription = lang.pick("Ekle", "Add", "إضافة", "Добавить"))
                        }
                    }

                    val activeList = if (adRuleIsWhitelist) config.adblockWhitelist else config.adblockCustomBlock
                    if (activeList.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        activeList.forEach { d ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 3.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = d,
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 12.sp,
                                    color = if (adRuleIsWhitelist) SieveGreen else SieveAmber
                                )
                                IconButton(
                                    onClick = {
                                        if (adRuleIsWhitelist) {
                                            onUpdateConfig(config.copy(adblockWhitelist = config.adblockWhitelist - d))
                                        } else {
                                            onUpdateConfig(config.copy(adblockCustomBlock = config.adblockCustomBlock - d))
                                        }
                                    },
                                    modifier = Modifier.size(28.dp)
                                ) {
                                    Icon(Icons.Rounded.Close, contentDescription = lang.pick("Sil", "Remove", "حذف", "Удалить"), tint = SieveRed, modifier = Modifier.size(16.dp))
                                }
                            }
                        }
                    }
                }
            }
        }

        items(packs, key = { it.id }) { pack ->
            val enabled = config.enabledPackIds.contains(pack.id)
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(
                    1.dp,
                    if (enabled) SieveBlue.copy(alpha = 0.5f) else MaterialTheme.colorScheme.outline
                )
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            val next = if (enabled) config.enabledPackIds - pack.id else config.enabledPackIds + pack.id
                            onUpdateConfig(config.copy(enabledPackIds = next))
                        }
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(pack.name, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                        Text(
                            text = "${pack.category} · ${pack.domains.size} ${lang.pick("alan adı", "domains", "نطاق", "доменов")}",
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    Switch(
                        checked = enabled,
                        onCheckedChange = { on ->
                            val next = if (on) config.enabledPackIds + pack.id else config.enabledPackIds - pack.id
                            onUpdateConfig(config.copy(enabledPackIds = next.distinct()))
                        }
                    )
                }
            }
        }
    }
}

@Composable
private fun FilledTonalButtonOrOutlined(label: String, onClick: () -> Unit) {
    OutlinedButton(
        onClick = onClick,
        shape = RoundedCornerShape(10.dp),
        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
    ) {
        Text(label, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun DomainListCard(
    title: String,
    domains: List<String>,
    accent: Color,
    lang: AppLang = AppLang.TR,
    onRemove: (String) -> Unit,
) {
    Card(
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, accent.copy(alpha = 0.4f))
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, color = accent)
            Spacer(Modifier.height(6.dp))
            domains.forEach { domain ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(domain, fontFamily = FontFamily.Monospace, fontSize = 13.sp)
                    IconButton(
                        onClick = { onRemove(domain) },
                        modifier = Modifier.size(28.dp)
                    ) {
                        Icon(Icons.Rounded.Close, contentDescription = lang.pick("Sil", "Remove", "حذف", "Удалить"), tint = SieveRed, modifier = Modifier.size(16.dp))
                    }
                }
            }
        }
    }
}

@Composable
fun AppsTab(
    apps: List<InstalledAppInfo>,
    strings: SieveStrings,
    appRoutingMode: String,
    excludedPackages: List<String>,
    includedPackages: List<String>,
    onChangeRoutingMode: (String) -> Unit,
    onTogglePackage: (String, Boolean) -> Unit,
) {
    var query by remember { mutableStateOf("") }
    var showSystem by remember { mutableStateOf(false) }

    val isIncludeOnly = appRoutingMode == "include_only"
    val activeSelection = if (isIncludeOnly) includedPackages else excludedPackages

    val filtered = remember(apps, query, showSystem, activeSelection) {
        val q = query.trim().lowercase()
        apps.filter { app ->
            (showSystem || !app.isSystem || activeSelection.contains(app.packageName)) &&
                (q.isEmpty() || app.label.lowercase().contains(q) || app.packageName.lowercase().contains(q))
        }.sortedWith(
            compareByDescending<InstalledAppInfo> { activeSelection.contains(it.packageName) }
                .thenBy { it.label.lowercase() }
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        item {
            Text(
                text = strings.appsTitle,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = !isIncludeOnly,
                    onClick = { onChangeRoutingMode("exclude_selected") },
                    label = { Text(strings.appsExcludeChip, fontSize = 12.sp) }
                )
                FilterChip(
                    selected = isIncludeOnly,
                    onClick = { onChangeRoutingMode("include_only") },
                    label = { Text(strings.appsIncludeChip, fontSize = 12.sp) }
                )
            }
            Spacer(Modifier.height(4.dp))
            val lang = strings.lang
            Text(
                text = if (isIncludeOnly) lang.pick(
                    "Ters Mod: Yalnızca işaretlediğin uygulamalar (ör. Discord, Roblox, Chrome) Sieve üzerinden geçer; diğer tüm uygulamalar dokunulmadan çalışır.",
                    "Include-Only Mode: Only selected apps (e.g. Discord, Roblox, Chrome) go through Sieve; all other apps remain untouched.",
                    "وضع التضمين فقط: التطبيقات المحددة فقط (مثل Discord و Roblox و Chrome) تمر عبر Sieve؛ وتبقى باقي التطبيقات دون تغيير.",
                    "Режим включения: через Sieve проходят только выбранные приложения (напр. Discord, Roblox, Chrome); остальные работают напрямую."
                ) else lang.pick(
                    "Hariç Tutma Modu: İşaretli uygulamalar (Türk bankaları, e-Devlet, oyunlar) sıfır gecikmeyle Sieve tüneli dışında kalır.",
                    "Exclude Mode: Selected apps (banks, e-Gov, games) bypass the Sieve tunnel with zero latency.",
                    "وضع الاستثناء: التطبيقات المحددة (البنوك، الحكومة الإلكترونية، الألعاب) تتجاوز نفق Sieve بدون أي تأخير.",
                    "Режим исключения: выбранные приложения (банки, госуслуги, игры) идут напрямую в обход туннеля Sieve с нулевой задержкой."
                ),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            if (isIncludeOnly && apps.isNotEmpty() && apps.none {
                it.packageName in includedPackages && it.packageName !in SievePrefs.GOV_PACKAGES
            }) {
                Spacer(Modifier.height(4.dp))
                Text(
                    text = lang.pick(
                        "Henüz uygulama seçmedin. Seçene kadar tüm uygulamalar Sieve üzerinden geçer.",
                        "No app selected yet. Until you select one, all apps go through Sieve.",
                        "لم تحدد أي تطبيق بعد. حتى تحدد تطبيقاً، تمر كل التطبيقات عبر Sieve.",
                        "Приложения ещё не выбраны. Пока выбор пуст, через Sieve проходят все приложения."
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error
                )
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                placeholder = { Text(strings.appsSearchHint) },
                shape = RoundedCornerShape(14.dp)
            )
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = if (isIncludeOnly) lang.pick(
                        "Sieve'e dahil: ${activeSelection.size} uygulama",
                        lang.formatText("Included in Sieve: @0 apps", "${activeSelection.size}"),
                        "مُضمّن في Sieve: ${activeSelection.size} تطبيق",
                        "Включено в Sieve: ${activeSelection.size} прилож."
                    ) else lang.pick(
                        "Hariç tutulan: ${activeSelection.size} paket",
                        lang.formatText("Excluded: @0 apps", "${activeSelection.size}"),
                        "مستثنى: ${activeSelection.size} تطبيق",
                        "Исключено: ${activeSelection.size} прилож."
                    ),
                    fontSize = 12.sp,
                    color = if (isIncludeOnly) SieveBlue else SieveGreen,
                    fontWeight = FontWeight.Medium
                )
                FilterChip(
                    selected = showSystem,
                    onClick = { showSystem = !showSystem },
                    label = { Text(strings.appsSystemChip, fontSize = 12.sp) }
                )
            }
        }

        items(filtered, key = { it.packageName }) { app ->
            val checked = activeSelection.contains(app.packageName)
            val accent = if (isIncludeOnly) SieveBlue else SieveGreen
            Card(
                shape = RoundedCornerShape(14.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(
                    1.dp,
                    if (checked) accent.copy(alpha = 0.45f) else MaterialTheme.colorScheme.outline
                )
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onTogglePackage(app.packageName, !checked) }
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = app.label,
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 14.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (!isIncludeOnly && app.isDefaultProtected) {
                                Spacer(Modifier.width(6.dp))
                                Surface(
                                    color = SieveGreenDim,
                                    shape = RoundedCornerShape(6.dp)
                                ) {
                                    Text(
                                        text = strings.lang.pick("Kalkan", "Shield", "درع", "Щит"),
                                        color = SieveGreen,
                                        fontSize = 10.sp,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                                    )
                                }
                            }
                        }
                        Text(
                            text = app.packageName,
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    Switch(
                        checked = checked,
                        onCheckedChange = { onTogglePackage(app.packageName, it) }
                    )
                }
            }
        }
    }
}

@Composable
fun LiveTab(
    status: EngineStatusModel,
    strings: SieveStrings,
    healthScan: HealthScanModel?,
    isScanning: Boolean,
    testResult: DiagnoseResultModel?,
    isTestingDomain: Boolean,
    customDomains: List<String> = emptyList(),
    missingCdns: List<MissingCdnCandidateModel> = emptyList(),
    isScanningCdns: Boolean = false,
    hasScannedCdns: Boolean = false,
    learnedStrategies: Map<String, String> = emptyMap(),
    isLoadingStrategies: Boolean = false,
    onRunHealthScan: () -> Unit,
    onScanMissingCdns: () -> Unit = {},
    onLoadLearnedStrategies: () -> Unit = {},
    onResetStrategy: (String) -> Unit = {},
    onResetAllStrategies: () -> Unit = {},
    onTestDomain: (String) -> Unit,
    onAddCustomDomain: (String) -> Unit,
    onAllowAdDomain: (String) -> Unit,
    onBlockAdDomain: (String) -> Unit,
    onClearLogs: () -> Unit,
    diagLogFileCount: Int = 0,
    onOpenPastLogs: () -> Unit = {},
) {
    val lang = strings.lang
    var testInput by remember { mutableStateOf("discord.com") }
    var selectedItem by remember { mutableStateOf<LiveTrafficItem?>(null) }
    var showLogsMode by remember { mutableStateOf(false) }
    var showStrategiesDialog by remember { mutableStateOf(false) }

    if (showStrategiesDialog) {
        AlertDialog(
            onDismissRequest = { showStrategiesDialog = false },
            title = {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = lang.pick(
                            "Öğrenilen Stratejiler (${learnedStrategies.size})",
                            lang.formatText("Learned Strategies (@0)", "${learnedStrategies.size}"),
                            "الاستراتيجيات المتعلمة (${learnedStrategies.size})",
                            "Изученные стратегии (${learnedStrategies.size})"
                        ),
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f)
                    )
                    IconButton(onClick = onLoadLearnedStrategies, modifier = Modifier.size(30.dp)) {
                        Icon(Icons.Rounded.Refresh, contentDescription = lang.pick("Yenile", "Refresh", "تحديث", "Обновить"), modifier = Modifier.size(18.dp))
                    }
                }
            },
            text = {
                Column(modifier = Modifier.fillMaxWidth()) {
                    if (isLoadingStrategies) {
                        Box(modifier = Modifier.fillMaxWidth().padding(20.dp), contentAlignment = Alignment.Center) {
                            CircularProgressIndicator(modifier = Modifier.size(28.dp))
                        }
                    } else if (learnedStrategies.isEmpty()) {
                        Text(
                            text = lang.pick(
                                "Henüz kaydedilmiş domain stratejisi yok. Engelli bir site açtığında çalışan strateji burada görünür.",
                                "No learned domain strategies yet. Working strategies appear here after opening restricted sites.",
                                "لا توجد استراتيجيات متعلمة بعد. تظهر الاستراتيجيات الناجحة هنا عند فتح المواقع المحجوبة.",
                                "Изученных стратегий пока нет. Рабочие стратегии появятся здесь после открытия заблокированных сайтов."
                            ),
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(260.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            items(learnedStrategies.entries.toList(), key = { it.key }) { (domain, strat) ->
                                Surface(
                                    shape = RoundedCornerShape(10.dp),
                                    color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f),
                                    modifier = Modifier.fillMaxWidth()
                                ) {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(horizontal = 10.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = domain,
                                                fontSize = 12.sp,
                                                fontWeight = FontWeight.SemiBold,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                            Text(
                                                text = strat,
                                                fontSize = 11.sp,
                                                fontFamily = FontFamily.Monospace,
                                                color = SieveGreen
                                            )
                                        }
                                        IconButton(
                                            onClick = { onResetStrategy(domain) },
                                            modifier = Modifier.size(28.dp)
                                        ) {
                                            Icon(
                                                Icons.Rounded.DeleteOutline,
                                                contentDescription = lang.pick("Sıfırla", "Reset", "إعادة تعيين", "Сбросить"),
                                                tint = SieveRed,
                                                modifier = Modifier.size(16.dp)
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                if (learnedStrategies.isNotEmpty()) {
                    TextButton(onClick = { onResetAllStrategies() }) {
                        Text(
                            lang.pick("Tümünü Sıfırla", "Reset All", "إعادة تعيين الكل", "Сбросить все"),
                            color = SieveRed,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }
            },
            dismissButton = {
                TextButton(onClick = { showStrategiesDialog = false }) {
                    Text(strings.close)
                }
            }
        )
    }

    // One-tap action dialog from Live Traffic Feed
    selectedItem?.let { item ->
        AlertDialog(
            onDismissRequest = { selectedItem = null },
            title = {
                Text(
                    text = item.domain,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = lang.pick(
                            "Son işlem: ${item.strategy} (${item.time})",
                            lang.formatText("Last action: @0 (@1)", "${item.strategy}", "${item.time}"),
                            "آخر إجراء: ${item.strategy} (${item.time})",
                            "Последнее действие: ${item.strategy} (${item.time})"
                        ),
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    OutlinedButton(
                        onClick = {
                            testInput = item.domain
                            onTestDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(lang.pick("DPI Stratejisini Test Et", "Test DPI Strategy", "اختبار استراتيجية DPI", "Проверить стратегию DPI"))
                    }
                    OutlinedButton(
                        onClick = {
                            onAddCustomDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(lang.pick("Özel DPI Listesine Ekle", "Add to Custom DPI List", "إضافة إلى قائمة DPI المخصصة", "Добавить в список DPI"))
                    }
                    OutlinedButton(
                        onClick = {
                            onAllowAdDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(lang.pick("Reklam Engelinden Muaf Tut (İzin Ver)", "Exempt from AdBlock (Allow)", "استثناء من مانع الإعلانات (سماح)", "Исключить из блокировки рекламы"))
                    }
                    OutlinedButton(
                        onClick = {
                            onBlockAdDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(lang.pick("Özel Reklam Engeline Ekle", "Add to Custom AdBlock List", "إضافة إلى حظر الإعلانات المخصص", "Добавить в блок рекламы"), color = SieveAmber)
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { selectedItem = null }) {
                    Text(strings.close)
                }
            }
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        // 3-Second Health Scan Card
        item {
            Card(
                shape = RoundedCornerShape(18.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(Icons.Rounded.HealthAndSafety, contentDescription = null, tint = SieveBlue)
                            Spacer(Modifier.width(8.dp))
                            Text(strings.liveHealthTitle, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                        }
                        Button(
                            onClick = onRunHealthScan,
                            enabled = !isScanning,
                            shape = RoundedCornerShape(12.dp),
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp)
                        ) {
                            if (isScanning) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(16.dp),
                                    strokeWidth = 2.dp,
                                    color = Color.White
                                )
                            } else {
                                Text(strings.liveScanBtn, fontSize = 13.sp)
                            }
                        }
                    }

                    if (healthScan != null) {
                        Spacer(Modifier.height(12.dp))
                        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = lang.pick(
                                "En Hızlı DoH: ${healthScan.fastestDoh ?: "Ölçülemedi"}",
                                "Fastest DoH: ${healthScan.fastestDoh ?: "Unreachable"}",
                                "أسرع DoH: ${healthScan.fastestDoh ?: "غير متاح"}",
                                "Самый быстрый DoH: ${healthScan.fastestDoh ?: "Недоступно"}"
                            ),
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = SieveGreen
                        )
                        Text(
                            text = lang.pick(
                                "Önerilen Strateji: ${healthScan.recommendedStrategy ?: "Otomatik"} (${healthScan.elapsedMs} ms)",
                                "Recommended Strategy: ${healthScan.recommendedStrategy ?: "Auto"} (${healthScan.elapsedMs} ms)",
                                "الاستراتيجية الموصى بها: ${healthScan.recommendedStrategy ?: "تلقائي"} (${healthScan.elapsedMs} ms)",
                                "Рекомендуемая стратегия: ${healthScan.recommendedStrategy ?: "Авто"} (${healthScan.elapsedMs} мс)"
                            ),
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurface
                        )
                        Text(
                            text = healthScan.strategyDetail,
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        if (healthScan.dohPings.isNotEmpty()) {
                            Spacer(Modifier.height(8.dp))
                            healthScan.dohPings.take(4).forEach { ping ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Text(ping.name, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    Text(
                                        text = if (ping.ok) "${ping.latencyMs} ms" else lang.pick("Zaman aşımı", "Timeout", "انتهت المهلة", "Таймаут"),
                                        fontSize = 11.sp,
                                        fontFamily = FontFamily.Monospace,
                                        color = if (ping.ok) SieveGreen else SieveRed
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // Quick Domain DPI Test
        item {
            Card(
                shape = RoundedCornerShape(18.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(strings.liveDomainTestTitle, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = testInput,
                            onValueChange = { testInput = it },
                            modifier = Modifier.weight(1f),
                            singleLine = true,
                            placeholder = { Text("discord.com") },
                            shape = RoundedCornerShape(12.dp)
                        )
                        Button(
                            onClick = { if (testInput.isNotBlank()) onTestDomain(testInput.trim()) },
                            enabled = !isTestingDomain,
                            shape = RoundedCornerShape(12.dp)
                        ) {
                            if (isTestingDomain) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(16.dp),
                                    strokeWidth = 2.dp,
                                    color = Color.White
                                )
                            } else {
                                Text(strings.liveTestBtn)
                            }
                        }
                    }
                    if (testResult != null) {
                        Spacer(Modifier.height(10.dp))
                        Surface(
                            color = if (testResult.success) SieveGreenDim else SieveRedDim,
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(
                                    imageVector = if (testResult.success) Icons.Rounded.CheckCircle else Icons.Rounded.Warning,
                                    contentDescription = null,
                                    tint = if (testResult.success) SieveGreen else SieveRed,
                                    modifier = Modifier.size(18.dp)
                                )
                                Spacer(Modifier.width(8.dp))
                                Column {
                                    Text(
                                        text = "${testResult.domain ?: testResult.input}: ${testResult.status} (${testResult.latencyMs} ms)",
                                        fontWeight = FontWeight.SemiBold,
                                        fontSize = 12.sp
                                    )
                                    if (!testResult.strategy.isNullOrBlank()) {
                                        Text(
                                            text = lang.pick(
                                                "Strateji: ${testResult.strategy} · IP: ${testResult.resolvedIp ?: "-"}",
                                                "Strategy: ${testResult.strategy} · IP: ${testResult.resolvedIp ?: "-"}",
                                                "الاستراتيجية: ${testResult.strategy} · IP: ${testResult.resolvedIp ?: "-"}",
                                                "Стратегия: ${testResult.strategy} · IP: ${testResult.resolvedIp ?: "-"}"
                                            ),
                                            fontSize = 11.sp,
                                            fontFamily = FontFamily.Monospace
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Missing CDN Catcher (Last 30s DNS)
        item {
            Card(
                shape = RoundedCornerShape(18.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                            Icon(Icons.Rounded.Radar, contentDescription = null, tint = SieveAmber)
                            Spacer(Modifier.width(8.dp))
                            Column {
                                Text(
                                    text = lang.pick(
                                        "Eksik CDN Yakalayıcı (Son 30 sn)",
                                        "Missing CDN Catcher (Last 30s)",
                                        "كاشف CDN المفقود (آخر 30 ثانية)",
                                        "Поиск пропущенных CDN (30 сек)"
                                    ),
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 14.sp
                                )
                                Text(
                                    text = lang.pick(
                                        "Yarım açılan sitelerin engelli yan alan adlarını tarar",
                                        "Scans recent DNS queries for blocked sub-domains",
                                        "يفحص استعلامات DNS الأخيرة لاكتشاف النطاقات الفرعية المحجوبة",
                                        "Ищет заблокированные поддомены и CDN в недавних DNS-запросах"
                                    ),
                                    fontSize = 11.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                        Spacer(Modifier.width(8.dp))
                        Button(
                            onClick = onScanMissingCdns,
                            enabled = !isScanningCdns,
                            shape = RoundedCornerShape(12.dp),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                        ) {
                            if (isScanningCdns) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(16.dp),
                                    strokeWidth = 2.dp,
                                    color = Color.White
                                )
                            } else {
                                Text(lang.pick("Yakala", "Scan", "فحص", "Найти"), fontSize = 12.sp)
                            }
                        }
                    }

                    if (hasScannedCdns) {
                        Spacer(Modifier.height(10.dp))
                        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
                        Spacer(Modifier.height(8.dp))
                        if (missingCdns.isEmpty()) {
                            Text(
                                text = lang.pick(
                                    "Son 30 saniyede engelli eksik CDN adayı bulunamadı. Önce sorunlu siteyi açıp tekrar tara.",
                                    "No blocked CDN candidates found in the last 30s. Open the target site first, then scan again.",
                                    "لم يتم العثور على نطاقات CDN محجوبة في آخر 30 ثانية. افتح الموقع أولاً ثم افحص مجدداً.",
                                    "За последние 30 сек заблокированных CDN не найдено. Откройте нужный сайт и повторите поиск."
                                ),
                                fontSize = 11.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        } else {
                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                missingCdns.forEach { cand ->
                                    val badgeColor = when (cand.status) {
                                        "blocked_by_dpi" -> SieveRed
                                        "failed_or_reset" -> SieveAmber
                                        else -> SieveGreen
                                    }
                                    val badgeText = when (cand.status) {
                                        "blocked_by_dpi" -> lang.pick("DPI ENGEL", "DPI BLOCK", "حظر DPI", "БЛОК DPI")
                                        "failed_or_reset" -> lang.pick("KESİLDİ", "RESET", "مقطوع", "СБРОС")
                                        else -> lang.pick("AÇIK", "OPEN", "مفتوح", "ОТКРЫТ")
                                    }
                                    val alreadyAdded = customDomains.contains(cand.domain)
                                    Surface(
                                        shape = RoundedCornerShape(10.dp),
                                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f),
                                        modifier = Modifier.fillMaxWidth()
                                    ) {
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(horizontal = 10.dp, vertical = 8.dp),
                                            verticalAlignment = Alignment.CenterVertically
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Row(verticalAlignment = Alignment.CenterVertically) {
                                                    Surface(
                                                        color = badgeColor.copy(alpha = 0.16f),
                                                        shape = RoundedCornerShape(5.dp)
                                                    ) {
                                                        Text(
                                                            text = badgeText,
                                                            color = badgeColor,
                                                            fontSize = 9.sp,
                                                            fontWeight = FontWeight.ExtraBold,
                                                            modifier = Modifier.padding(horizontal = 5.dp, vertical = 2.dp)
                                                        )
                                                    }
                                                    Spacer(Modifier.width(6.dp))
                                                    Text(
                                                        text = cand.domain,
                                                        fontSize = 12.sp,
                                                        fontWeight = FontWeight.SemiBold,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis
                                                    )
                                                }
                                                if (cand.detail.isNotBlank()) {
                                                    Text(
                                                        text = cand.detail + (if (!cand.strategy.isNullOrBlank()) " · ${cand.strategy}" else ""),
                                                        fontSize = 10.sp,
                                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis
                                                    )
                                                }
                                            }
                                            Spacer(Modifier.width(6.dp))
                                            OutlinedButton(
                                                onClick = { onAddCustomDomain(cand.domain) },
                                                enabled = !alreadyAdded,
                                                shape = RoundedCornerShape(8.dp),
                                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                            ) {
                                                Text(
                                                    text = if (alreadyAdded) lang.pick("Eklendi", "Added", "مضاف", "Добавлен")
                                                    else lang.pick("+ Ekle", "+ Add", "+ إضافة", "+ Добавить"),
                                                    fontSize = 11.sp
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Learned Strategies Viewer & Reset Card
        item {
            Card(
                shape = RoundedCornerShape(18.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(Icons.Rounded.Memory, contentDescription = null, tint = SievePurple)
                    Spacer(Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = lang.pick(
                                "Öğrenilen Stratejiler (${status.learnedStrategies})",
                                lang.formatText("Learned Strategies (@0)", "${status.learnedStrategies}"),
                                "الاستراتيجيات المتعلمة (${status.learnedStrategies})",
                                "Изученные стратегии (${status.learnedStrategies})"
                            ),
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp
                        )
                        Text(
                            text = lang.pick(
                                "Siteler için kaydedilmiş DPI stratejilerini görüntüle veya sıfırla",
                                "View or reset cached DPI strategies per domain",
                                "عرض أو إعادة تعيين استراتيجيات DPI المحفوظة لكل نطاق",
                                "Просмотр и сброс сохранённых стратегий DPI по доменам"
                            ),
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    Spacer(Modifier.width(8.dp))
                    OutlinedButton(
                        onClick = {
                            onLoadLearnedStrategies()
                            showStrategiesDialog = true
                        },
                        shape = RoundedCornerShape(10.dp),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                    ) {
                        Text(lang.pick("Yönet", "Manage", "إدارة", "Открыть"), fontSize = 12.sp)
                    }
                }
            }
        }

        // Live Traffic Stream / System Logs Toggle Header
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(
                            selected = !showLogsMode,
                            onClick = { showLogsMode = false },
                            label = { Text("${strings.liveTrafficTab} (${status.recentTraffic.size})", fontSize = 11.sp) }
                        )
                        FilterChip(
                            selected = showLogsMode,
                            onClick = { showLogsMode = true },
                            label = { Text("${strings.liveLogsTab} (${status.recentLogs.size})", fontSize = 11.sp) }
                        )
                    }
                    IconButton(onClick = onClearLogs) {
                        Icon(Icons.Rounded.DeleteOutline, contentDescription = lang.pick("Temizle", "Clear", "مسح", "Очистить"))
                    }
                }
                OutlinedButton(
                    onClick = onOpenPastLogs,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp)
                ) {
                    Icon(Icons.Rounded.History, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = lang.pick(
                            "Eski Günlerin Loglarını Gör" + (if (diagLogFileCount > 0) " ($diagLogFileCount gün · Download/SieveLog)" else " (Download/SieveLog)"),
                            "View Past Days' Logs" + (if (diagLogFileCount > 0) " ($diagLogFileCount days · Download/SieveLog)" else " (Download/SieveLog)"),
                            "عرض سجلات الأيام السابقة" + (if (diagLogFileCount > 0) " ($diagLogFileCount يوم · Download/SieveLog)" else " (Download/SieveLog)"),
                            "Журналы за прошлые дни" + (if (diagLogFileCount > 0) " ($diagLogFileCount дн. · Download/SieveLog)" else " (Download/SieveLog)")
                        ),
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }

        if (showLogsMode) {
            if (status.recentLogs.isEmpty()) {
                item {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(14.dp),
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)
                    ) {
                        Text(
                            text = strings.liveLogsEmpty,
                            modifier = Modifier.padding(16.dp),
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            } else {
                items(status.recentLogs.indices.toList(), key = { "log_$it" }) { idx ->
                    val line = status.recentLogs[idx]
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(8.dp),
                        color = MaterialTheme.colorScheme.surface,
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
                    ) {
                        Text(
                            text = line,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp)
                        )
                    }
                }
            }
        } else if (status.recentTraffic.isEmpty()) {
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(14.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)
                ) {
                    Text(
                        text = if (status.running) strings.liveEmptyRunning else strings.liveEmptyIdle,
                        modifier = Modifier.padding(16.dp),
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        } else {
            items(status.recentTraffic, key = { it.seq }) { item ->
                val tagColor = when (item.action) {
                    "bypass" -> SieveGreen
                    "adblock" -> SieveAmber
                    "bank_safe" -> BykyoGold
                    "tunnel" -> SievePurple
                    "shield_http" -> SieveRed
                    "fail" -> SieveRed
                    else -> SieveBlue
                }
                val tagLabel = when (item.action) {
                    "bypass" -> "TLS"
                    "adblock" -> "AD"
                    "bank_safe" -> lang.pick("BANKA", "BANK", "بنك", "БАНК")
                    "tunnel" -> lang.pick("TÜNEL", "TUNNEL", "نفق", "ТУННЕЛЬ")
                    "shield_http" -> lang.pick("KALKAN", "SHIELD", "درع", "ЩИТ")
                    "fail" -> lang.pick("HATA", "ERR", "خطأ", "ОШИБ")
                    else -> lang.pick("DİREKT", "DIRECT", "مباشر", "ПРЯМО")
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(MaterialTheme.colorScheme.surface)
                        .border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(10.dp))
                        .clickable { selectedItem = item }
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Surface(
                        color = tagColor.copy(alpha = 0.16f),
                        shape = RoundedCornerShape(6.dp)
                    ) {
                        Text(
                            text = tagLabel,
                            color = tagColor,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                        )
                    }
                    Spacer(Modifier.width(8.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = item.domain,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            text = "${item.time} · ${item.strategy}",
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    if (item.latencyMs > 0) {
                        Text(
                            text = "${item.latencyMs}ms",
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            color = SieveGreen
                        )
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsTab(
    config: AndroidConfigModel,
    strings: SieveStrings,
    status: EngineStatusModel,
    localLanIp: String,
    isWifiClientConnected: Boolean = false,
    isBatteryOptimized: Boolean,
    onUpdateConfig: (AndroidConfigModel) -> Unit,
    onUpdateConfigAndRebuildTun: (AndroidConfigModel) -> Unit,
    onToggleIpv6: (Boolean) -> Unit,
    tunnelTestResult: TunnelTestResultModel?,
    isTestingTunnel: Boolean,
    onTestTunnel: (String) -> Unit,
    onRequestBatteryWhitelist: () -> Unit,
    onOpenAlwaysOnVpnSettings: () -> Unit,
    onExportConfigFile: () -> Unit = {},
    onImportConfigFile: () -> Unit = {},
    onExportConfigShare: () -> Unit,
    onCopyConfigJson: () -> Unit,
    onCopyText: (String, String) -> Unit = { _, _ -> },
    onImportConfigJson: (String) -> Boolean,
    backupJsonProvider: () -> String,
    installSourceLabel: String,
    currentVersion: String,
    updateResult: UpdateCheckResult?,
    isCheckingUpdate: Boolean,
    isDownloadingUpdate: Boolean = false,
    updateDownloadBytes: Long = 0L,
    updateTotalBytes: Long = 0L,
    downloadedApkFile: java.io.File? = null,
    updateDownloadError: String? = null,
    onCheckUpdate: () -> Unit,
    onDownloadAndInstallUpdate: (UpdateCheckResult) -> Unit = {},
    onCancelUpdateDownload: () -> Unit = {},
    onOpenDownloadedApk: (java.io.File) -> Unit = {},
    onOpenUrl: (String) -> Unit,
    onAddCurrentTrustedWifi: () -> Unit = {},
    onReplayOnboarding: () -> Unit = {},
    currentWifiSsid: String? = null,
    diagLogSizeKb: Long = 0L,
    diagLogFileCount: Int = 0,
    onToggleDiagnosticLogs: (Boolean) -> Unit = {},
    onOpenDiagMarkerDialog: () -> Unit = {},
    onOpenDiagLogsViewer: () -> Unit = {},
    onShareDiagReport: () -> Unit = {},
    onShareDiagReportWhatsApp: () -> Unit = {},
    onCopyDiagReport: () -> Unit = {},
    onSaveDiagReportFile: () -> Unit = {},
) {
    val lang = strings.lang
    var showImportDialog by remember { mutableStateOf(false) }
    var importText by remember { mutableStateOf("") }
    var importError by remember { mutableStateOf<String?>(null) }
    var showBackupQr by remember { mutableStateOf(false) }

    if (showImportDialog) {
        AlertDialog(
            onDismissRequest = { showImportDialog = false },
            title = {
                Text(
                    lang.pick(
                        "Ayar Yedeğini İçe Aktar",
                        "Import Settings Backup",
                        "استيراد نسخة الإعدادات الاحتياطية",
                        "Импорт резервной копии настроек"
                    )
                )
            },
            text = {
                Column {
                    OutlinedTextField(
                        value = importText,
                        onValueChange = {
                            importText = it
                            importError = null
                        },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(140.dp),
                        placeholder = {
                            Text(
                                lang.pick(
                                    "Sieve JSON yedeğini buraya yapıştır...",
                                    "Paste Sieve JSON backup here...",
                                    "الصق نسخة Sieve JSON الاحتياطية هنا...",
                                    "Вставьте резервную копию Sieve JSON сюда..."
                                )
                            )
                        }
                    )
                    if (importError != null) {
                        Spacer(Modifier.height(6.dp))
                        Text(importError!!, color = SieveRed, fontSize = 12.sp)
                    }
                }
            },
            confirmButton = {
                Button(onClick = {
                    if (onImportConfigJson(importText)) {
                        showImportDialog = false
                        importText = ""
                    } else {
                        importError = lang.pick(
                            "Geçersiz Sieve JSON formatı.",
                            "Invalid Sieve JSON format.",
                            "تنسيق Sieve JSON غير صالح.",
                            "Некорректный формат Sieve JSON."
                        )
                    }
                }) {
                    Text(lang.pick("Geri Yükle", "Restore", "استعادة", "Восстановить"))
                }
            },
            dismissButton = {
                TextButton(onClick = { showImportDialog = false }) {
                    Text(lang.pick("İptal", "Cancel", "إلغاء", "Отмена"))
                }
            }
        )
    }

    if (showBackupQr) {
        var qrBmp by remember { mutableStateOf<ImageBitmap?>(null) }
        var qrReady by remember { mutableStateOf(false) }
        LaunchedEffect(config) {
            qrReady = false
            qrBmp = withContext(Dispatchers.Default) {
                generateQrBitmap(backupJsonProvider(), 520)
            }
            qrReady = true
        }
        AlertDialog(
            onDismissRequest = { showBackupQr = false },
            title = {
                Text(
                    lang.pick(
                        "Ayar Senkronizasyon QR Kodu",
                        "Settings Sync QR Code",
                        "رمز QR لمزامنة الإعدادات",
                        "QR-код синхронизации настроек"
                    )
                )
            },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                    when {
                        !qrReady -> CircularProgressIndicator(modifier = Modifier.size(32.dp))
                        qrBmp != null -> Image(
                            bitmap = qrBmp!!,
                            contentDescription = lang.pick("Ayar QR", "Settings QR", "رمز QR للإعدادات", "QR настроек"),
                            modifier = Modifier
                                .size(220.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(Color.White)
                                .padding(8.dp)
                        )
                        else -> Text(
                            text = strings.qrTooLarge,
                            fontSize = 12.sp,
                            color = SieveAmber
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = lang.pick(
                            "Sırlar gizlenmiş yedek QR kodu. Bu QR kodu veya JSON paylaşımını kullanarak ayarlarını başka bir telefona ya da Windows Sieve'e aktarabilirsin.",
                            "Secrets-redacted backup QR code. Scan this QR or share JSON to transfer your settings to another phone or Windows Sieve.",
                            "رمز QR احتياطي مع إخفاء الأسرار. امسح هذا الرمز أو شارك JSON لنقل إعداداتك إلى هاتف آخر أو Windows Sieve.",
                            "QR-код без секретных ключей. Отсканируйте его или передайте JSON на другой телефон или Windows Sieve."
                        ),
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { showBackupQr = false }) { Text(strings.close) }
            }
        )
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Theme Picker (9 Color Themes)
        item {
            SettingsSectionCard(title = strings.themeTitle, icon = Icons.Rounded.Tune) {
                val themes = listOf(
                    "bykyo" to lang.pick("Siyah Altın", "Black & Gold", "أسود وذهبي", "Чёрно-золотая"),
                    "dark" to lang.pick("Koyu Mavi", "Dark Blue", "أزرق داكن", "Тёмно-синяя"),
                    "amoled" to "AMOLED",
                    "light" to lang.pick("Açık", "Light", "فاتح", "Светлая"),
                    "emerald" to lang.pick("Zümrüt", "Emerald", "زمردي", "Изумрудная"),
                    "crimson" to lang.pick("Kızıl", "Crimson", "قرمزي", "Малиновая"),
                    "violet" to lang.pick("Mor Gece", "Violet", "بنفسجي", "Фиолетовая"),
                    "ocean" to lang.pick("Okyanus", "Ocean", "محيطي", "Океан"),
                    "sunset" to lang.pick("Gün Batımı", "Sunset", "غروب", "Закат"),
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    themes.forEach { (id, label) ->
                        FilterChip(
                            selected = config.themeMode == id,
                            onClick = { onUpdateConfig(config.copy(themeMode = id)) },
                            label = { Text(label, fontSize = 12.sp) }
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text(strings.languageTitle, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.primary)
                Spacer(Modifier.height(4.dp))
                val langs = lang.options()
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    langs.forEach { (id, label) ->
                        FilterChip(
                            selected = config.language == id,
                            onClick = { onUpdateConfig(config.copy(language = id)) },
                            label = { Text(label, fontSize = 12.sp) }
                        )
                    }
                }
            }
        }

        // Trusted Wi-Fi List & Bank Security Mode
        item {
            var newSsid by remember { mutableStateOf("") }
            SettingsSectionCard(
                title = strings.wifiShieldTitle,
                icon = Icons.Rounded.Security
            ) {
                Text(
                    text = lang.pick(
                        "Güvenli listende olmayan her Wi-Fi ağında banka güvenlik modu otomatik açılır. e-Devlet doğrudan bağlanır.",
                        "Bank Security Mode automatically activates on any Wi-Fi network not in your trusted list. e-Gov apps connect directly.",
                        "يتم تفعيل وضع أمان البنوك تلقائياً على أي شبكة واي فاي غير موجودة في قائمتك الموثوقة. تتصل التطبيقات الحكومية مباشرة.",
                        "Режим защиты банков включается автоматически в любой незнакомой сети Wi-Fi. Госсервисы подключаются напрямую."
                    ),
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                Text(
                    text = lang.pick(
                        "Güvenli Wi-Fi Ağları (${config.trustedWifiSsids.size})",
                        lang.formatText("Trusted Wi-Fi Networks (@0)", "${config.trustedWifiSsids.size}"),
                        "شبكات الواي فاي الموثوقة (${config.trustedWifiSsids.size})",
                        "Доверенные сети Wi-Fi (${config.trustedWifiSsids.size})"
                    ),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.primary
                )
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = newSsid,
                        onValueChange = { newSsid = it.take(32) },
                        modifier = Modifier.weight(1f),
                        singleLine = true,
                        placeholder = {
                            Text(
                                lang.pick(
                                    "Wi-Fi adı (ör. Ev_WiFi)",
                                    "Wi-Fi name (e.g. Home_WiFi)",
                                    "اسم الواي فاي (مثلاً Home_WiFi)",
                                    "Имя Wi-Fi (напр. Home_WiFi)"
                                ),
                                fontSize = 12.sp
                            )
                        },
                        shape = RoundedCornerShape(12.dp)
                    )
                    Button(
                        onClick = {
                            val clean = SievePrefs.sanitizeSsid(newSsid)
                            if (clean != null) {
                                val next = SievePrefs.sanitizeSsidList(config.trustedWifiSsids + clean)
                                onUpdateConfig(config.copy(trustedWifiSsids = next))
                                newSsid = ""
                            }
                        },
                        shape = RoundedCornerShape(12.dp),
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 14.dp)
                    ) {
                        Icon(Icons.Rounded.Add, contentDescription = lang.pick("Ekle", "Add", "إضافة", "Добавить"))
                    }
                }
                Spacer(Modifier.height(8.dp))
                OutlinedButton(
                    onClick = onAddCurrentTrustedWifi,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp)
                ) {
                    Icon(Icons.Rounded.Wifi, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = if (!currentWifiSsid.isNullOrBlank()) lang.pick(
                            "Şu anki ağı ekle: $currentWifiSsid",
                            lang.formatText("Add current network: @0", "$currentWifiSsid"),
                            "إضافة الشبكة الحالية: $currentWifiSsid",
                            "Добавить текущую сеть: $currentWifiSsid"
                        ) else lang.pick(
                            "Şu anki Wi-Fi'yı güvenli ekle",
                            "Add current Wi-Fi as trusted",
                            "إضافة الواي فاي الحالي كموثوق",
                            "Добавить текущий Wi-Fi в доверенные"
                        ),
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                if (config.trustedWifiSsids.isNotEmpty()) {
                    Spacer(Modifier.height(8.dp))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        config.trustedWifiSsids.forEach { ssid ->
                            FilterChip(
                                selected = true,
                                onClick = {
                                    onUpdateConfig(config.copy(trustedWifiSsids = config.trustedWifiSsids - ssid))
                                },
                                label = { Text(ssid, fontSize = 11.sp) },
                                trailingIcon = {
                                    Icon(Icons.Rounded.Close, contentDescription = lang.pick("Sil", "Remove", "حذف", "Удалить"), modifier = Modifier.size(14.dp))
                                }
                            )
                        }
                    }
                } else {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = lang.pick(
                            "Henüz güvenli Wi-Fi eklenmedi. Tüm Wi-Fi ağlarında banka güvenlik modu açık çalışır.",
                            "No trusted Wi-Fi added yet. Bank Security Mode stays active on all Wi-Fi networks.",
                            "لم تتم إضافة واي فاي موثوق بعد. يظل وضع أمان البنوك نشطاً على جميع شبكات الواي فاي.",
                            "Доверенные сети не добавлены. Режим защиты банков активен во всех сетях Wi-Fi."
                        ),
                        fontSize = 11.sp,
                        color = SieveAmber
                    )
                }
                Spacer(Modifier.height(8.dp))
                HorizontalDivider(color = MaterialTheme.colorScheme.outline)
                Spacer(Modifier.height(6.dp))
                SettingsSwitchRow(
                    title = lang.pick("Yabancı Wi-Fi Kalkanı", "Public Wi-Fi Shield", "درع الواي فاي العام", "Щит публичного Wi-Fi"),
                    subtitle = lang.pick("DNS ve sertifika kontrolü yapar", "Checks DNS integrity and TLS certificates", "يتحقق من سلامة DNS وشهادات TLS", "Проверяет целостность DNS и TLS-сертификаты"),
                    checked = config.publicWifiShieldEnabled,
                    onCheckedChange = { onUpdateConfig(config.copy(publicWifiShieldEnabled = it)) }
                )
                SettingsSwitchRow(
                    title = lang.pick("Bankalara Şifreli DNS", "Encrypted DNS for Banks", "DNS مشفّر للبنوك", "Шифрованный DNS для банков"),
                    subtitle = lang.pick("Banka trafiğine DPI uygulamaz, sadece şifreli DNS kullanır", "No DPI mutation on banking traffic, encrypted DNS only", "بدون تعديل DPI لحركة البنوك، DNS مشفّر فقط", "Без DPI-модификации для банков — только шифрованный DNS"),
                    checked = config.bankSafeDnsEnabled,
                    onCheckedChange = { onUpdateConfigAndRebuildTun(config.copy(bankSafeDnsEnabled = it)) }
                )
                SettingsSwitchRow(
                    title = lang.pick("Şifresiz HTTP:80 Engeli", "Block Unencrypted HTTP:80", "حظر HTTP:80 غير المشفّر", "Блокировать HTTP:80 без шифрования"),
                    subtitle = lang.pick("Yabancı Wi-Fi'da şifresiz HTTP bağlantılarını keser", "Blocks plaintext HTTP on untrusted public Wi-Fi", "يحظر اتصالات HTTP غير المشفّرة على الواي فاي العام", "Блокирует незашифрованный HTTP в незнакомом Wi-Fi"),
                    checked = config.strictHttpsPublicWifi,
                    onCheckedChange = { onUpdateConfig(config.copy(strictHttpsPublicWifi = it)) }
                )
            }
        }

        // Optional BYO Tunnel (VLESS / HTTPS / HTTP / SOCKS5)
        item {
            var tunnelInput by remember(config.upstreamTunnelUrl) { mutableStateOf(config.upstreamTunnelUrl) }
            SettingsSectionCard(
                title = lang.pick("Özel Tünel (İsteğe Bağlı)", "Custom Tunnel (Optional)", "نفق مخصص (اختياري)", "Свой туннель (необязательно)"),
                icon = Icons.Rounded.VpnLock
            ) {
                Text(
                    text = lang.pick(
                        "Kendi vless://, https://, http:// veya socks5:// sunucunu bağlayabilirsin. vless:// ve socks5:// tam TCP+UDP destekler (Eduroam oyunları için ideal). e-Devlet her zaman doğrudan çıkar.",
                        "Connect your own vless://, https://, http:// or socks5:// server. vless:// and socks5:// support full TCP+UDP (ideal for Eduroam gaming). e-Gov apps always bypass directly.",
                        "اربط خادمك الخاص عبر vless:// أو https:// أو http:// أو socks5://. يدعم vless:// و socks5:// بروتوكولي TCP+UDP بالكامل (مثالي لألعاب Eduroam). التطبيقات الحكومية تتصل مباشرة.",
                        "Подключите свой сервер vless://, https://, http:// или socks5://. vless:// и socks5:// поддерживают TCP+UDP (идеально для игр в Eduroam). Госсервисы идут напрямую."
                    ),
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(8.dp))
                SettingsSwitchRow(
                    title = lang.pick("BYO Gizlilik Tünelini Etkinleştir", "Enable BYO Privacy Tunnel", "تفعيل نفق الخصوصية المخصص", "Включить BYO-туннель"),
                    subtitle = if (config.upstreamTunnelEnabled && config.upstreamTunnelUrl.isNotBlank()) lang.pick(
                        "Aktif · e-Devlet hariç şifreli tünel",
                        "Active · Encrypted tunnel (e-Gov excluded)",
                        "نشط · نفق مشفّر (باستثناء التطبيقات الحكومية)",
                        "Активен · Шифрованный туннель (кроме госсервисов)"
                    ) else lang.pick(
                        "Kapalı (yerel DPI + DoH modu)",
                        "Off (local DPI + DoH mode)",
                        "متوقف (وضع DPI + DoH المحلي)",
                        "Выкл (локальный режим DPI + DoH)"
                    ),
                    checked = config.upstreamTunnelEnabled,
                    onCheckedChange = { enabled ->
                        onUpdateConfigAndRebuildTun(config.copy(upstreamTunnelEnabled = enabled))
                    }
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    lang.pick("Tünel Yönlendirme Modu", "Tunnel Routing Mode", "وضع توجيه النفق", "Режим маршрутизации туннеля"),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.primary
                )
                Spacer(Modifier.height(4.dp))
                val modes = listOf(
                    "all_except_gov" to lang.pick("e-Devlet Hariç Tümü", "All Except e-Gov", "الكل عدا الحكومية", "Все кроме госсервисов"),
                    "banks_only" to lang.pick("Sadece Bankalar", "Banks Only", "البنوك فقط", "Только банки"),
                    "fallback_only" to lang.pick("Sadece DPI Yetmezse", "DPI Fallback Only", "بديل DPI فقط", "Только резерв DPI")
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp)
                ) {
                    modes.forEach { (id, label) ->
                        FilterChip(
                            selected = config.upstreamTunnelMode == id,
                            onClick = { onUpdateConfig(config.copy(upstreamTunnelMode = id)) },
                            label = { Text(label, fontSize = 11.sp) }
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = tunnelInput,
                    onValueChange = { tunnelInput = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    placeholder = { Text("vless://uuid@server:443?security=tls&sni=...", fontSize = 11.sp) },
                    shape = RoundedCornerShape(12.dp)
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    OutlinedButton(
                        onClick = {
                            onUpdateConfigAndRebuildTun(config.copy(upstreamTunnelUrl = tunnelInput.trim()))
                        },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(12.dp)
                    ) {
                        Text(strings.save, fontSize = 12.sp)
                    }
                    Button(
                        onClick = {
                            val trimmed = tunnelInput.trim()
                            if (trimmed.isNotEmpty()) {
                                onUpdateConfigAndRebuildTun(config.copy(upstreamTunnelUrl = trimmed))
                                onTestTunnel(trimmed)
                            }
                        },
                        enabled = !isTestingTunnel && tunnelInput.isNotBlank(),
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(12.dp)
                    ) {
                        if (isTestingTunnel) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(16.dp),
                                strokeWidth = 2.dp,
                                color = Color.White
                            )
                        } else {
                            Text(lang.pick("Tüneli Test Et", "Test Tunnel", "اختبار النفق", "Проверить туннель"), fontSize = 12.sp)
                        }
                    }
                }
                if (tunnelTestResult != null) {
                    Spacer(Modifier.height(8.dp))
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = if (tunnelTestResult.ok) SieveGreenDim else SieveRedDim,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = "${tunnelTestResult.protocol}: ${tunnelTestResult.detail}",
                            fontSize = 11.sp,
                            color = if (tunnelTestResult.ok) SieveGreen else SieveRed,
                            modifier = Modifier.padding(10.dp)
                        )
                    }
                }
            }
        }

        // Automation, Notifications & Always-On VPN & IPv6
        item {
            SettingsSectionCard(
                title = lang.pick("Otomasyon, Bildirim & Tünel", "Automation, Notifications & Tunnel", "الأتمتة والإشعارات والنفق", "Автоматизация, уведомления и туннель"),
                icon = Icons.Rounded.VpnLock
            ) {
                SettingsSwitchRow(
                    title = lang.pick("Açılışta Otomatik Başlat", "Auto-Start on Boot", "التشغيل التلقائي عند الإقلاع", "Автозапуск при включении"),
                    subtitle = lang.pick("Telefon yeniden başladığında Sieve otomatik devreye girer", "Starts Sieve automatically after device restart", "يبدأ Sieve تلقائياً بعد إعادة تشغيل الجهاز", "Sieve запускается автоматически после перезагрузки устройства"),
                    checked = config.bootAutoStart,
                    onCheckedChange = { onUpdateConfig(config.copy(bootAutoStart = it)) }
                )
                SettingsSwitchRow(
                    title = lang.pick("Otomatik KYK / Captive Portal Algılama", "Auto KYK / Captive Portal Detection", "اكتشاف KYK / بوابة الدخول تلقائياً", "Автоопределение KYK / Captive Portal"),
                    subtitle = lang.pick("Yurt/okul ağına bağlanınca otomatik KYK moduna geçer", "Automatically enables dorm mode on campus/dorm Wi-Fi", "يفعّل وضع السكن تلقائياً على شبكات الجامعات والسكن", "Автоматически включает режим общежития в сетях кампусов"),
                    checked = config.autoKykDetect,
                    onCheckedChange = { onUpdateConfig(config.copy(autoKykDetect = it)) }
                )
                SettingsSwitchRow(
                    title = lang.pick("Dual-Stack IPv6 Desteği", "Dual-Stack IPv6 Support", "دعم Dual-Stack IPv6", "Поддержка Dual-Stack IPv6"),
                    subtitle = lang.pick("IPv4 + IPv6 tam tünel (operatör IPv6 sızıntısını önler)", "Full IPv4 + IPv6 tunnel (prevents carrier IPv6 leaks)", "نفق IPv4 + IPv6 كامل (يمنع تسرب IPv6 للمزود)", "Полный туннель IPv4 + IPv6 (защита от утечек IPv6 оператора)"),
                    checked = config.ipv6Enabled,
                    onCheckedChange = onToggleIpv6
                )
                SettingsSwitchRow(
                    title = lang.pick("Üst Durum Bildirimini Göster", "Show Status Notification", "إظهار إشعار الحالة", "Показывать уведомление о статусе"),
                    subtitle = lang.pick(
                        "Sieve açıkken üst bildirim çubuğunda durum kartı göster (kapatılsa da sessiz ön plan servisiyle bağlantı kesilmez)",
                        "Show Sieve card in notification bar while active (uses silent foreground service when off so internet never freezes)",
                        "عرض بطاقة Sieve في شريط الإشعارات أثناء التشغيل (يستخدم خدمة صامتة في الخلفية عند الإيقاف لضمان استمرار الإنترنت)",
                        "Показывать карточку Sieve в шторке (при выключении работает тихий фоновый режим без разрыва сети)"
                    ),
                    checked = config.showStatusNotification,
                    onCheckedChange = { onUpdateConfig(config.copy(showStatusNotification = it)) }
                )
                if (config.showStatusNotification) {
                    SettingsSwitchRow(
                        title = lang.pick("Bildirimde Canlı Hız & Sayaç", "Live Speed & Counters in Notification", "السرعة المباشرة والعدادات في الإشعار", "Скорость и счётчики в уведомлении"),
                        subtitle = lang.pick("↓↑ KB/s hızı, aşılan TLS ve reklam sayacını bildirimde göster", "Show ↓↑ KB/s speed, bypassed TLS and ad count in notification", "عرض سرعة ↓↑ وعدد تجاوز TLS والإعلانات في الإشعار", "Показывать скорость ↓↑, обходы TLS и блокировку рекламы"),
                        checked = config.liveNotificationStats,
                        onCheckedChange = { onUpdateConfig(config.copy(liveNotificationStats = it)) }
                    )
                }
                Spacer(Modifier.height(8.dp))
                OutlinedButton(
                    onClick = onOpenAlwaysOnVpnSettings,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp)
                ) {
                    Text(
                        lang.pick("Her Zaman Açık VPN (Always-On) Ayarını Aç", "Open Always-On VPN Settings", "فتح إعدادات VPN الدائم", "Открыть настройки постоянного VPN"),
                        fontSize = 12.sp
                    )
                }
            }
        }

        // Per-Network ISP Profiles (Wi-Fi vs Mobile 4.5G/5G)
        item {
            val isps = listOf(
                "auto" to lang.pick("Otomatik", "Auto", "تلقائي", "Авто"),
                "superonline" to "Superonline",
                "turk_telecom" to "Türk Telekom",
                "vodafone" to "Vodafone",
                "turk_net" to "TurkNet",
                "kablonet" to "Kablonet",
                "gsb_wifi" to "GSBWIFI"
            )
            SettingsSectionCard(
                title = lang.pick("Ağ Profiline Göre Otomatik ISS", "Per-Network ISP Profile", "ملف المزود حسب الشبكة", "Профиль провайдера по типу сети"),
                icon = Icons.Rounded.Wifi
            ) {
                Text(
                    lang.pick("Wi-Fi Ağı ISS Profili", "Wi-Fi Network ISP Profile", "ملف مزود شبكة الواي فاي", "Профиль провайдера для Wi-Fi"),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = SieveBlue
                )
                Spacer(Modifier.height(4.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp)
                ) {
                    isps.forEach { (id, label) ->
                        FilterChip(
                            selected = config.wifiIspPreset == id,
                            onClick = { onUpdateConfig(config.copy(wifiIspPreset = id)) },
                            label = { Text(label, fontSize = 11.sp) }
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    lang.pick("4.5G / 5G Mobil Veri ISS Profili", "4.5G / 5G Mobile Data ISP Profile", "ملف مزود بيانات الجوال 4.5G / 5G", "Профиль провайдера для мобильной сети 4G/5G"),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = SieveGreen
                )
                Spacer(Modifier.height(4.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp)
                ) {
                    isps.forEach { (id, label) ->
                        FilterChip(
                            selected = config.mobileIspPreset == id,
                            onClick = { onUpdateConfig(config.copy(mobileIspPreset = id)) },
                            label = { Text(label, fontSize = 11.sp) }
                        )
                    }
                }
            }
        }

        // Android Hotspot / LAN Proxy Sharing (Cellular->Hotspot & Wi-Fi->Hotspot)
        item {
            var portInput by remember(config.hotspotProxyPort) { mutableStateOf(config.hotspotProxyPort.toString()) }
            SettingsSectionCard(
                title = lang.pick("Hotspot Paylaşımı (Mobil & Wi-Fi → Hotspot)", "Hotspot Sharing (Cellular & Wi-Fi → Hotspot)", "مشاركة نقطة الاتصال (الجوال والواي فاي → Hotspot)", "Раздача через точку доступа (Hotspot)"),
                icon = Icons.Rounded.Router
            ) {
                SettingsSwitchRow(
                    title = lang.pick("Hotspot Üzerinden Sansürsüz Sieve Paylaş", "Share Uncensored Sieve Over Hotspot", "مشاركة Sieve بلا قيود عبر نقطة الاتصال", "Раздавать Sieve через точку доступа"),
                    subtitle = lang.pick(
                        "Hem Mobil Veri → Hotspot hem Wi-Fi → Hotspot için çalışır. Yalnızca aktif Hotspot arayüzünde açılır; halka açık Wi-Fi'da açılmaz.",
                        "Works for both Cellular → Hotspot and Wi-Fi → Hotspot. Automatically binds to your active Hotspot interface only (never public Wi-Fi).",
                        "يعمل لبيانات الجوال → نقطة الاتصال وكذلك الواي فاي → نقطة الاتصال. يرتبط بواجهة نقطة الاتصال النشطة فقط.",
                        "Работает для мобильной сети и Wi-Fi → Hotspot. Привязывается только к активной точке доступа."
                    ),
                    checked = config.hotspotProxyEnabled,
                    onCheckedChange = { onUpdateConfig(config.copy(hotspotProxyEnabled = it)) }
                )
                if (config.hotspotProxyEnabled) {
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = portInput,
                            onValueChange = { s -> portInput = s.filter { it.isDigit() }.take(5) },
                            modifier = Modifier.weight(1f),
                            singleLine = true,
                            label = { Text(strings.hotspotPortLabel, fontSize = 11.sp) },
                            shape = RoundedCornerShape(12.dp)
                        )
                        Button(
                            onClick = {
                                val parsedPort = portInput.toIntOrNull()?.coerceIn(1024, 65535) ?: 8080
                                portInput = parsedPort.toString()
                                onUpdateConfig(config.copy(hotspotProxyPort = parsedPort))
                            },
                            shape = RoundedCornerShape(12.dp)
                        ) {
                            Text(strings.save, fontSize = 12.sp)
                        }
                    }
                    Spacer(Modifier.height(10.dp))
                    if (localLanIp.isBlank()) {
                        Surface(
                            color = SieveAmberDim,
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(
                                text = strings.hotspotNoIface,
                                fontSize = 11.sp,
                                color = SieveAmber,
                                modifier = Modifier.padding(12.dp)
                            )
                        }
                    } else {
                        val pacUrl = "http://$localLanIp:${config.hotspotProxyPort}/sieve.pac"
                        val setupUrl = "http://$localLanIp:${config.hotspotProxyPort}/setup"
                        val modeTag = if (isWifiClientConnected) "Wi-Fi → Hotspot"
                        else lang.pick("Mobil Veri → Hotspot", "Cellular → Hotspot", "بيانات الجوال → Hotspot", "Мобильная сеть → Hotspot")
                        var qrBmp by remember(pacUrl) { mutableStateOf<ImageBitmap?>(null) }
                        LaunchedEffect(pacUrl) {
                            qrBmp = withContext(Dispatchers.Default) { generateQrBitmap(setupUrl, 400) }
                        }
                        Surface(
                            color = MaterialTheme.colorScheme.surfaceVariant,
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Column(
                                modifier = Modifier.padding(12.dp),
                                horizontalAlignment = Alignment.CenterHorizontally
                            ) {
                                Text(
                                    text = if (status.hotspotProxyRunning) lang.pick(
                                        "Hotspot Proxy Aktif · $modeTag",
                                        lang.formatText("Hotspot Proxy Active · @0", "$modeTag"),
                                        "وكيل نقطة الاتصال نشط · $modeTag",
                                        "Прокси точки доступа активен · $modeTag"
                                    ) else lang.pick(
                                        "Sieve açılınca aktifleşir · $modeTag",
                                        lang.formatText("Activates when Sieve connects · @0", "$modeTag"),
                                        "يتفعل عند اتصال Sieve · $modeTag",
                                        "Включится при подключении Sieve · $modeTag"
                                    ),
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = if (status.hotspotProxyRunning) SieveGreen else SieveAmber
                                )
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    text = "Proxy: $localLanIp:${config.hotspotProxyPort}\nPAC: $pacUrl",
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.sp
                                )
                                Spacer(Modifier.height(6.dp))
                                Text(
                                    text = lang.pick(
                                        "Bağlanan cihazda Wi-Fi Proxy ayarını $localLanIp:${config.hotspotProxyPort} (veya yukarıdaki Otomatik PAC adresini) girince sansürsüz Sieve çalışır.",
                                        lang.formatText("On the connected device, set Wi-Fi Proxy to @0:@1 (or Auto-Proxy PAC URL above) to route through Sieve.", "$localLanIp", "${config.hotspotProxyPort}"),
                                        "على الجهاز المتصل، اضبط وكيل الواي فاي على $localLanIp:${config.hotspotProxyPort} (أو رابط PAC التلقائي أعلاه) للمرور عبر Sieve.",
                                        "На подключённом устройстве укажите Wi-Fi прокси $localLanIp:${config.hotspotProxyPort} (или авто-PAC выше)."
                                    ),
                                    fontSize = 11.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                Spacer(Modifier.height(8.dp))
                                FlowRow(
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    OutlinedButton(onClick = { onCopyText("Proxy", "$localLanIp:${config.hotspotProxyPort}") }) {
                                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(14.dp))
                                        Spacer(Modifier.width(4.dp))
                                        Text(lang.pick("IP:Port Kopyala", "Copy IP:Port", "نسخ IP:Port", "Копировать IP:Port"), fontSize = 11.sp)
                                    }
                                    OutlinedButton(onClick = { onCopyText("PAC URL", pacUrl) }) {
                                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(14.dp))
                                        Spacer(Modifier.width(4.dp))
                                        Text(lang.pick("PAC Kopyala", "Copy PAC", "نسخ PAC", "Копировать PAC"), fontSize = 11.sp)
                                    }
                                }
                                if (qrBmp != null) {
                                    Spacer(Modifier.height(10.dp))
                                    Image(
                                        bitmap = qrBmp!!,
                                        contentDescription = "Hotspot Setup QR",
                                        modifier = Modifier
                                            .size(150.dp)
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(Color.White)
                                            .padding(6.dp)
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bypass Mode & DoH
        item {
            SettingsSectionCard(
                title = lang.pick("DPI Bypass Modu", "DPI Bypass Mode", "وضع تجاوز DPI", "Режим обхода DPI"),
                icon = Icons.Rounded.Speed
            ) {
                val modes = listOf(
                    "turbo" to lang.pick("Turbo (Hızlı)", "Turbo (Fast)", "تيربو (سريع)", "Турбо (Быстрый)"),
                    "balanced" to lang.pick("Dengeli (Önerilen)", "Balanced (Recommended)", "متوازن (موصى به)", "Сбалансированный"),
                    "strong" to lang.pick("Güçlü (OOB)", "Strong (OOB)", "قوي (OOB)", "Сильный (OOB)")
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    modes.forEach { (id, label) ->
                        FilterChip(
                            selected = config.bypassMode == id,
                            onClick = { onUpdateConfig(config.copy(bypassMode = id)) },
                            label = { Text(label, fontSize = 12.sp) }
                        )
                    }
                }
            }
        }

        item {
            var customDohInput by remember(config.customDohUrl) { mutableStateOf(config.customDohUrl) }
            var showCustomDohField by remember(config.dohProvider) { mutableStateOf(config.dohProvider == "custom") }
            var customDohError by remember { mutableStateOf<String?>(null) }
            SettingsSectionCard(
                title = lang.pick("Şifreli DNS (DoH)", "Encrypted DNS (DoH)", "DNS مشفّر (DoH)", "Шифрованный DNS (DoH)"),
                icon = Icons.Rounded.Dns
            ) {
                val providers = listOf(
                    "auto" to lang.pick("Otomatik", "Auto", "تلقائي", "Авто"),
                    "cloudflare" to "Cloudflare 1.1.1.1",
                    "google" to "Google 8.8.8.8",
                    "ad_guard" to "AdGuard",
                    "ad_guard_ad_block" to lang.pick("AdGuard Reklam Engel", "AdGuard AdBlock", "AdGuard مانع الإعلانات", "AdGuard Блок рекламы"),
                    "open_dns" to "OpenDNS",
                    "custom" to lang.pick("Özel DoH / DoT", "Custom DoH / DoT", "DoH / DoT مخصص", "Свой DoH / DoT")
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    providers.forEach { (id, label) ->
                        FilterChip(
                            selected = if (id == "custom") showCustomDohField else (!showCustomDohField && config.dohProvider == id),
                            onClick = {
                                customDohError = null
                                if (id == "custom") {
                                    showCustomDohField = true
                                    if (SievePrefs.isValidCustomDohUrl(customDohInput)) {
                                        onUpdateConfig(config.copy(dohProvider = "custom", customDohUrl = customDohInput.trim()))
                                    }
                                } else {
                                    showCustomDohField = false
                                    onUpdateConfig(config.copy(dohProvider = id))
                                }
                            },
                            label = { Text(label, fontSize = 12.sp) }
                        )
                    }
                }
                if (showCustomDohField) {
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = customDohInput,
                            onValueChange = {
                                customDohInput = it
                                customDohError = null
                            },
                            modifier = Modifier.weight(1f),
                            singleLine = true,
                            isError = customDohError != null,
                            placeholder = { Text(strings.customDohHint, fontSize = 11.sp) },
                            shape = RoundedCornerShape(12.dp)
                        )
                        Button(
                            onClick = {
                                val trimmed = customDohInput.trim()
                                if (SievePrefs.isValidCustomDohUrl(trimmed)) {
                                    customDohError = null
                                    onUpdateConfig(config.copy(dohProvider = "custom", customDohUrl = trimmed))
                                } else {
                                    customDohError = lang.pick(
                                        "Geçerli bir herkese açık https://, tls:// veya dot:// URL girin.",
                                        "Enter a valid public https://, tls:// or dot:// URL.",
                                        "أدخل رابط https:// أو tls:// أو dot:// عاماً وصالحاً.",
                                        "Введите корректный публичный URL https://, tls:// или dot://."
                                    )
                                }
                            },
                            shape = RoundedCornerShape(12.dp)
                        ) {
                            Text(strings.save, fontSize = 12.sp)
                        }
                    }
                    if (customDohError != null) {
                        Spacer(Modifier.height(4.dp))
                        Text(customDohError!!, fontSize = 11.sp, color = SieveRed)
                    }
                }
            }
        }

        // Split-DNS Suffixes (Local / LAN / Corporate domains)
        item {
            var newSuffix by remember { mutableStateOf("") }
            SettingsSectionCard(
                title = lang.pick("Split-DNS Yerel Uzantıları", "Split-DNS Local Suffixes", "لاحقات Split-DNS المحلية", "Локальные суффиксы Split-DNS"),
                icon = Icons.Rounded.Dns
            ) {
                Text(
                    text = lang.pick(
                        "Bu uzantılarla biten yerel ağ / şirket alan adları DoH yerine doğrudan yerel ağ DNS sunucusuna sorulur.",
                        "Local or corporate domains ending with these suffixes are resolved via your local network DNS instead of DoH.",
                        "يتم حل النطاقات المحلية أو المؤسسية التي تنتهي بهذه اللاحقات عبر DNS الشبكة المحلية بدلاً من DoH.",
                        "Локальные и корпоративные домены с этими суффиксами разрешаются через локальный DNS вместо DoH."
                    ),
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = newSuffix,
                        onValueChange = { newSuffix = it.take(64) },
                        modifier = Modifier.weight(1f),
                        singleLine = true,
                        placeholder = {
                            Text(
                                lang.pick("ör. corp, office.lan", "e.g. corp, office.lan", "مثلاً corp, office.lan", "напр. corp, office.lan"),
                                fontSize = 12.sp
                            )
                        },
                        shape = RoundedCornerShape(12.dp)
                    )
                    Button(
                        onClick = {
                            val additions = newSuffix.split(',', ' ', ';').map { it.trim() }
                            val merged = SievePrefs.sanitizeSplitDnsSuffixes(config.splitDnsSuffixes + additions)
                            if (merged != config.splitDnsSuffixes) {
                                onUpdateConfig(config.copy(splitDnsSuffixes = merged))
                                newSuffix = ""
                            }
                        },
                        shape = RoundedCornerShape(12.dp),
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 14.dp)
                    ) {
                        Icon(Icons.Rounded.Add, contentDescription = lang.pick("Ekle", "Add", "إضافة", "Добавить"))
                    }
                }
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    config.splitDnsSuffixes.forEach { suf ->
                        FilterChip(
                            selected = true,
                            onClick = {
                                onUpdateConfig(config.copy(splitDnsSuffixes = config.splitDnsSuffixes - suf))
                            },
                            label = { Text(".$suf", fontSize = 11.sp, fontFamily = FontFamily.Monospace) },
                            trailingIcon = {
                                Icon(Icons.Rounded.Close, contentDescription = lang.pick("Sil", "Remove", "حذف", "Удалить"), modifier = Modifier.size(14.dp))
                            }
                        )
                    }
                }
                if (config.splitDnsSuffixes != DEFAULT_SPLIT_DNS_SUFFIXES) {
                    Spacer(Modifier.height(6.dp))
                    TextButton(
                        onClick = { onUpdateConfig(config.copy(splitDnsSuffixes = DEFAULT_SPLIT_DNS_SUFFIXES)) },
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                    ) {
                        Text(
                            lang.pick("Varsayılanlara Sıfırla", "Reset to Defaults", "إعادة للافتراضي", "Сбросить по умолчанию"),
                            fontSize = 11.sp
                        )
                    }
                }
            }
        }

        // Backup & Sync (Windows <-> Android)
        item {
            SettingsSectionCard(
                title = lang.pick("Ayar Yedekleme & Senkronizasyon", "Backup & Sync", "النسخ الاحتياطي والمزامنة", "Резервная копия и синхронизация"),
                icon = Icons.Rounded.Backup
            ) {
                Text(
                    text = lang.pick(
                        "Özel site listeni, gruplarını, paketlerini, reklam kurallarını ve DoH ayarlarını JSON dosyası veya QR kod ile başka cihaza / Windows Sieve'e taşı.",
                        "Transfer your custom sites, groups, packs, ad rules and DoH settings to another phone or Windows Sieve via JSON file or QR code.",
                        "انقل مواقعك المخصصة ومجموعاتك وحزمك وقواعد الإعلانات وإعدادات DoH إلى هاتف آخر أو Windows Sieve عبر ملف JSON أو رمز QR.",
                        "Перенесите свои сайты, группы, пакеты, правила рекламы и настройки DoH на другое устройство или Windows Sieve через JSON-файл или QR-код."
                    ),
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Button(onClick = onExportConfigFile) {
                        Icon(Icons.Rounded.FileDownload, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(lang.pick("Dışa Aktar (JSON)", "Export (JSON)", "تصدير (JSON)", "Экспорт (JSON)"), fontSize = 12.sp)
                    }
                    Button(onClick = onImportConfigFile) {
                        Icon(Icons.Rounded.FileUpload, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(lang.pick("İçe Aktar (JSON)", "Import (JSON)", "استيراد (JSON)", "Импорт (JSON)"), fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = onExportConfigShare) {
                        Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(lang.pick("Paylaş", "Share", "مشاركة", "Поделиться"), fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = onCopyConfigJson) {
                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(lang.pick("Kopyala", "Copy", "نسخ", "Копировать"), fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = { showBackupQr = true }) {
                        Icon(Icons.Rounded.QrCode2, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(lang.pick("QR Kod", "QR Code", "رمز QR", "QR-код"), fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = { showImportDialog = true }) {
                        Text(lang.pick("JSON Yapıştır", "Paste JSON", "لصق JSON", "Вставить JSON"), fontSize = 12.sp)
                    }
                }
            }
        }

        // Source-Aware Update Checker (GitHub / F-Droid / Google Play)
        item {
            SettingsSectionCard(title = strings.updateTitle, icon = Icons.Rounded.SyncAlt) {
                Text(
                    text = "v$currentVersion · $installSourceLabel",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = SieveBlue
                )
                Spacer(Modifier.height(3.dp))
                Text(
                    text = strings.slogan,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    color = MaterialTheme.colorScheme.primary
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = strings.updateSub,
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Button(
                        onClick = onCheckUpdate,
                        enabled = !isCheckingUpdate && !isDownloadingUpdate,
                        shape = RoundedCornerShape(12.dp)
                    ) {
                        if (isCheckingUpdate) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(16.dp),
                                strokeWidth = 2.dp,
                                color = Color.White
                            )
                        } else {
                            Text(strings.checkUpdates, fontSize = 12.sp)
                        }
                    }
                    val canDirectApkUpdate = updateResult != null &&
                        updateResult.hasUpdate &&
                        updateResult.source == com.sieve.android.core.InstallSource.GITHUB_OR_DIRECT &&
                        !updateResult.apkDownloadUrl.isNullOrBlank()
                    val url = updateResult?.downloadUrl
                    if (canDirectApkUpdate) {
                        if (isDownloadingUpdate) {
                            OutlinedButton(
                                onClick = onCancelUpdateDownload,
                                shape = RoundedCornerShape(12.dp)
                            ) {
                                Text(
                                    text = lang.pick("İptal", "Cancel", "إلغاء", "Отмена"),
                                    fontSize = 12.sp
                                )
                            }
                        } else {
                            Button(
                                onClick = { onDownloadAndInstallUpdate(updateResult) },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = SieveGreen,
                                    contentColor = Color.Black
                                ),
                                shape = RoundedCornerShape(12.dp)
                            ) {
                                Text(
                                    text = lang.pick("Güncelle", "Update", "تحديث", "Обновить"),
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                        if (downloadedApkFile != null && downloadedApkFile.exists() && !isDownloadingUpdate) {
                            OutlinedButton(
                                onClick = { onOpenDownloadedApk(downloadedApkFile) },
                                shape = RoundedCornerShape(12.dp)
                            ) {
                                Text(
                                    text = lang.pick("Kurulumu Aç", "Install APK", "فتح التثبيت", "Установить APK"),
                                    fontSize = 12.sp
                                )
                            }
                        }
                    } else if (url != null) {
                        OutlinedButton(
                            onClick = { onOpenUrl(url) },
                            shape = RoundedCornerShape(12.dp)
                        ) {
                            Text(
                                text = if (updateResult.hasUpdate) lang.pick("Güncelle", "Update", "تحديث", "Обновить")
                                else lang.pick("Sayfayı Aç", "Open Page", "فتح الصفحة", "Открыть страницу"),
                                fontSize = 12.sp
                            )
                        }
                    }
                }
                if (isDownloadingUpdate) {
                    Spacer(Modifier.height(10.dp))
                    val hasTotal = updateTotalBytes > 0L
                    val fraction = if (hasTotal) {
                        (updateDownloadBytes.toFloat() / updateTotalBytes.toFloat()).coerceIn(0f, 1f)
                    } else 0f
                    val dlMb = updateDownloadBytes / (1024.0 * 1024.0)
                    val totMb = updateTotalBytes / (1024.0 * 1024.0)
                    val pct = (fraction * 100f).toInt()
                    val statusLabel = if (hasTotal) {
                        lang.pick(
                            "Güncelleme indiriliyor... %%$pct (%.1f / %.1f MB)".format(dlMb, totMb),
                            "Downloading update... $pct%% (%.1f / %.1f MB)".format(dlMb, totMb),
                            "جارٍ تنزيل التحديث... %%$pct (%.1f / %.1f MB)".format(dlMb, totMb),
                            "Скачивание обновления... $pct%% (%.1f / %.1f MB)".format(dlMb, totMb)
                        )
                    } else {
                        lang.pick(
                            "Güncelleme indiriliyor... (%.1f MB)".format(dlMb),
                            "Downloading update... (%.1f MB)".format(dlMb),
                            "جارٍ تنزيل التحديث... (%.1f MB)".format(dlMb),
                            "Скачивание обновления... (%.1f MB)".format(dlMb)
                        )
                    }
                    Text(
                        text = statusLabel,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = SieveAmber
                    )
                    Spacer(Modifier.height(6.dp))
                    if (hasTotal) {
                        LinearProgressIndicator(
                            progress = { fraction },
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(6.dp)
                                .clip(RoundedCornerShape(4.dp)),
                            color = SieveAmber,
                            trackColor = MaterialTheme.colorScheme.surfaceVariant
                        )
                    } else {
                        LinearProgressIndicator(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(6.dp)
                                .clip(RoundedCornerShape(4.dp)),
                            color = SieveAmber,
                            trackColor = MaterialTheme.colorScheme.surfaceVariant
                        )
                    }
                }
                if (!updateDownloadError.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Surface(
                        color = SieveRedDim,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = updateDownloadError,
                            fontSize = 12.sp,
                            color = SieveRed,
                            modifier = Modifier.padding(10.dp)
                        )
                    }
                }
                if (updateResult != null) {
                    Spacer(Modifier.height(8.dp))
                    Surface(
                        color = if (updateResult.hasUpdate) SieveAmberDim else SieveGreenDim,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = updateResult.message,
                            fontSize = 12.sp,
                            color = if (updateResult.hasUpdate) SieveAmber else SieveGreen,
                            modifier = Modifier.padding(10.dp)
                        )
                    }
                }
            }
        }

        // System, Battery & Tour
        item {
            SettingsSectionCard(
                title = lang.pick("Sistem", "System", "النظام", "Система"),
                icon = Icons.Rounded.Security
            ) {
                Text(
                    text = lang.pick(
                        "• Hızlı Ayarlar ve Ana Ekran widget'ı desteklenir.\n• Eduroam ve GSBWiFi'da reklam engelleyici yerel çalışır.",
                        "• Quick Settings tile & Home Screen widget supported.\n• Ad blocker works locally on Eduroam and GSBWiFi.",
                        "• يدعم زر الإعدادات السريعة وودجت الشاشة الرئيسية.\n• يعمل مانع الإعلانات محلياً على Eduroam و GSBWiFi.",
                        "• Поддерживается плитка быстрых настроек и виджет рабочего стола.\n• Блокировщик рекламы работает локально в Eduroam и GSBWiFi."
                    ),
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Button(
                        onClick = onRequestBatteryWhitelist,
                        enabled = isBatteryOptimized,
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = if (isBatteryOptimized) SieveAmber else SieveGreen
                        )
                    ) {
                        Text(
                            text = if (isBatteryOptimized) lang.pick("Pil Kısıtlamasını Kapat", "Disable Battery Restriction", "إيقاف قيود البطارية", "Отключить ограничения батареи")
                            else lang.pick("Pil Muafiyeti Açık", "Battery Exempt Active", "استثناء البطارية نشط", "Исключение батареи активно"),
                            color = Color.Black,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 12.sp
                        )
                    }
                    OutlinedButton(
                        onClick = onReplayOnboarding,
                        shape = RoundedCornerShape(12.dp)
                    ) {
                        Text(lang.pick("Uygulama Turu", "App Tour", "جولة التطبيق", "Обзор приложения"), fontSize = 12.sp)
                    }
                }
            }
        }

        // Privacy-Focused Diagnostic Logs (Always at the bottom of Settings)
        item {
            DiagnosticLogsSettingsCard(
                lang = lang,
                enabled = config.diagnosticLogsEnabled,
                logSizeKb = diagLogSizeKb,
                fileCount = diagLogFileCount,
                onToggleEnabled = onToggleDiagnosticLogs,
                onMarkIssue = onOpenDiagMarkerDialog,
                onViewLogs = onOpenDiagLogsViewer,
                onShareReport = onShareDiagReport,
                onShareWhatsApp = onShareDiagReportWhatsApp,
                onCopyReport = onCopyDiagReport,
                onSaveReportFile = onSaveDiagReportFile,
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DiagnosticLogsSettingsCard(
    lang: AppLang,
    enabled: Boolean,
    logSizeKb: Long,
    fileCount: Int,
    onToggleEnabled: (Boolean) -> Unit,
    onMarkIssue: () -> Unit,
    onViewLogs: () -> Unit,
    onShareReport: () -> Unit,
    onShareWhatsApp: () -> Unit,
    onCopyReport: () -> Unit,
    onSaveReportFile: () -> Unit,
) {
    SettingsSectionCard(
        title = lang.pick(
            "Gizlilik Odaklı Tanı Kayıtları",
            "Privacy-Focused Diagnostic Logs",
            "سجلات التشخيص الخصوصية",
            "Приватные журналы диагностики"
        ),
        icon = Icons.Rounded.BugReport
    ) {
        Surface(
            color = SieveGreenDim,
            shape = RoundedCornerShape(10.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier.padding(10.dp),
                verticalAlignment = Alignment.Top,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.Shield,
                    contentDescription = null,
                    tint = SieveGreen,
                    modifier = Modifier.size(16.dp).padding(top = 2.dp)
                )
                Text(
                    text = lang.pick(
                        "Mahrem Kayıt Garantisi: Alan adları, URL'ler, IP adresleri, Wi-Fi adları ve tüm kişisel veriler asla kaydedilmez / otomatik maskelenir. Gün gün Download/SieveLog klasöründe (en fazla 30 gün) tutulur; siz paylaşmadıkça dışarı çıkmaz.",
                        "Privacy Guarantee: Domain names, URLs, IP addresses, Wi-Fi names, and secrets are never recorded / auto-masked. Saved daily in Download/SieveLog (max 30 days); never leaves your device unless you share it.",
                        "ضمان الخصوصية: لا يتم تسجيل النطاقات أو الروابط أو عناوين IP أو أسماء الواي فاي أبداً. تُحفظ يومياً في مجلد Download/SieveLog (حتى 30 يوماً) ولا تغادر جهازك إلا بمشاركتك.",
                        "Гарантия приватности: домены, URL, IP-адреса, имена Wi-Fi и секреты не записываются. Сохраняются по дням в папке Download/SieveLog (до 30 дней)."
                    ),
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurface
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        SettingsSwitchRow(
            title = lang.pick(
                "Detaylı Tanı Kaydı",
                "Detailed Diagnostic Logging",
                "تسجيل التشخيص التفصيلي",
                "Подробная диагностика"
            ),
            subtitle = lang.pick(
                "Bağlantı yaşam döngüsü, ağ geçişleri, DPI strateji sayaçları, pil/bellek durumu ve çökme kayıtlarını anonim olarak tutar.",
                "Anonymously records VPN lifecycle, network switches, DPI strategy counters, power/memory health, and crash traces.",
                "يسجل دورة حياة VPN وتبديلات الشبكة وعدّادات استراتيجيات DPI وحالة الطاقة والذاكرة والأعطال بشكل مجهول.",
                "Анонимно записывает цикл VPN, смену сети, счетчики стратегий DPI, питание/память и сбои."
            ),
            checked = enabled,
            onCheckedChange = onToggleEnabled
        )
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = lang.pick(
                        "Depolama: $logSizeKb KB · $fileCount gün",
                        lang.formatText("Storage: @0 KB · @1 days", "$logSizeKb", "$fileCount"),
                        "التخزين: $logSizeKb KB · $fileCount يوم",
                        "Хранилище: $logSizeKb КБ · $fileCount дн."
                    ),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.primary
                )
                Text(
                    text = lang.pick(
                        "Klasör: ${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY} (gün gün kaydedilir)",
                        lang.formatText("Folder: @0 (saved daily)", "${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY}"),
                        "المجلد: ${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY} (حفظ يومي)",
                        "Папка: ${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY} (по дням)"
                    ),
                    fontSize = 10.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            if (FieldTestLogger.writeFailed) {
                Text(
                    text = lang.pick("Yazma hatası", "Write error", "خطأ كتابة", "Ошибка записи"),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    color = SieveRed
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Button(
                onClick = onViewLogs,
                shape = RoundedCornerShape(12.dp)
            ) {
                Icon(Icons.Rounded.History, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    lang.pick("Eski Günlerin Loglarını Gör", "View Past Days' Logs", "سجلات الأيام السابقة", "Прошлые дни"),
                    fontSize = 12.sp
                )
            }
            OutlinedButton(
                onClick = onShareReport,
                shape = RoundedCornerShape(12.dp)
            ) {
                Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    lang.pick("Raporu Paylaş", "Share Report", "مشاركة التقرير", "Поделиться"),
                    fontSize = 12.sp
                )
            }
            OutlinedButton(
                onClick = onShareWhatsApp,
                shape = RoundedCornerShape(12.dp)
            ) {
                Text("WhatsApp", fontSize = 12.sp)
            }
            OutlinedButton(
                onClick = onMarkIssue,
                shape = RoundedCornerShape(12.dp)
            ) {
                Icon(Icons.Rounded.Flag, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    lang.pick("Sorun İşaretle", "Mark Issue", "تحديد مشكلة", "Отметить сбой"),
                    fontSize = 12.sp
                )
            }
            OutlinedButton(
                onClick = onCopyReport,
                shape = RoundedCornerShape(12.dp)
            ) {
                Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    lang.pick("Panoya Kopyala", "Copy", "نسخ", "Копировать"),
                    fontSize = 12.sp
                )
            }
            OutlinedButton(
                onClick = onSaveReportFile,
                shape = RoundedCornerShape(12.dp)
            ) {
                Icon(Icons.Rounded.FileDownload, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    lang.pick("Dosyaya Kaydet", "Save .txt", "حفظ ملف", "Сохранить .txt"),
                    fontSize = 12.sp
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DiagnosticMarkerDialog(
    lang: AppLang = AppLang.TR,
    onDismiss: () -> Unit,
    onSubmit: (category: String, note: String) -> Unit,
) {
    val presets = when (lang) {
        AppLang.TR -> listOf(
            "Bağlantı koptu",
            "Site açılmıyor",
            "Yavaş / 0 byte",
            "Wi-Fi ↔ 4.5G geçişi",
            "Pil / Arka plan donması",
            "Reklam / Yanlış engel",
            "Hotspot sorunu",
            "Diğer"
        )
        AppLang.EN, AppLang.DE, AppLang.SL, AppLang.ES, AppLang.ZH, AppLang.PT, AppLang.PT_BR, AppLang.FR, AppLang.HI -> listOf(
            lang.formatText("Connection dropped"),
            lang.formatText("Site won't load"),
            lang.formatText("Slow / 0 byte"),
            lang.formatText("Wi-Fi ↔ Cellular switch"),
            lang.formatText("Battery / Background freeze"),
            lang.formatText("AdBlock false positive"),
            lang.formatText("Hotspot issue"),
            lang.formatText("Other")
        )
        AppLang.AR -> listOf(
            "انقطع الاتصال",
            "الموقع لا يفتح",
            "بطيء / 0 بايت",
            "تبديل Wi-Fi ↔ بيانات",
            "توقف في الخلفية",
            "حظر خاطئ",
            "مشكلة نقطة الاتصال",
            "أخرى"
        )
        AppLang.RU -> listOf(
            "Разрыв соединения",
            "Сайт не открывается",
            "Медленно / 0 байт",
            "Переключение Wi-Fi ↔ 4G",
            "Зависание в фоне",
            "Ложная блокировка",
            "Проблема точки доступа",
            "Другое"
        )
    }
    var selected by remember { mutableStateOf(presets.first()) }
    var note by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Text(
                lang.pick(
                    "Sorun İşaretle",
                    "Mark Issue",
                    "تحديد مشكلة",
                    "Отметить проблему"
                ),
                fontWeight = FontWeight.Bold
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    lang.pick(
                        "Bu ana özel bir tanı işareti ekler (anlık bellek, pil, ağ ve motor sayaçlarıyla). Yazacağınız nottaki site/IP/URL bilgileri otomatik gizlenir.",
                        "Drops a timestamped diagnostic marker with live memory, power, network, and engine counters. Any URL/domain/IP in your note is auto-masked.",
                        "يضيف علامة تشخيصية مؤرخة مع عدادات الذاكرة والطاقة والشبكة. يتم إخفاء أي نطاق أو IP تلقائياً.",
                        "Добавляет метку диагностики со счетчиками памяти, питания и сети. Любые домены/IP в заметке скрываются автоматически."
                    ),
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    presets.forEach { preset ->
                        FilterChip(
                            selected = selected == preset,
                            onClick = { selected = preset },
                            label = { Text(preset, fontSize = 11.sp) }
                        )
                    }
                }
                OutlinedTextField(
                    value = note,
                    onValueChange = { note = it.take(200) },
                    label = {
                        Text(
                            lang.pick(
                                "Kısa not (isteğe bağlı)",
                                "Short note (optional)",
                                "ملاحظة قصيرة (اختياري)",
                                "Короткая заметка (необязательно)"
                            ),
                            fontSize = 12.sp
                        )
                    },
                    singleLine = false,
                    maxLines = 3,
                    modifier = Modifier.fillMaxWidth()
                )
            }
        },
        confirmButton = {
            Button(onClick = { onSubmit(selected, note) }) {
                Text(lang.pick("İşaretle", "Save Marker", "حفظ", "Сохранить"))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(lang.pick("İptal", "Cancel", "إلغاء", "Отмена"))
            }
        }
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DiagnosticLogsViewerDialog(
    lang: AppLang = AppLang.TR,
    files: List<DailyLogFileInfo>,
    selectedFile: DailyLogFileInfo?,
    onSelectFile: (DailyLogFileInfo) -> Unit,
    onShareFile: (DailyLogFileInfo) -> Unit,
    onShareAll: () -> Unit,
    onCopyPage: (String) -> Unit,
    onClearAll: () -> Unit,
    onDismiss: () -> Unit,
) {
    var confirmClear by remember { mutableStateOf(false) }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            title = {
                Text(
                    lang.pick(
                        "Tüm Tanı Kayıtları Silinsin mi?",
                        "Clear All Diagnostic Logs?",
                        "مسح جميع سجلات التشخيص؟",
                        "Удалить все журналы диагностики?"
                    )
                )
            },
            text = {
                Text(
                    lang.pick(
                        "Cihazda saklanan tüm günlük tanı kayıtları kalıcı olarak temizlenecektir.",
                        "All locally stored daily diagnostic logs will be permanently cleared.",
                        "سيتم مسح جميع سجلات التشخيص المخزنة محلياً بشكل دائم.",
                        "Все локальные журналы диагностики будут удалены."
                    ),
                    fontSize = 12.sp
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        confirmClear = false
                        onClearAll()
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = SieveRed)
                ) {
                    Text(lang.pick("Temizle", "Clear", "مسح", "Очистить"), color = Color.White)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) {
                    Text(lang.pick("İptal", "Cancel", "إلغاء", "Отмена"))
                }
            }
        )
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            modifier = Modifier
                .fillMaxSize()
                .padding(12.dp),
            shape = RoundedCornerShape(20.dp),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(16.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            Icons.Rounded.Description,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary
                        )
                        Spacer(Modifier.width(8.dp))
                        Text(
                            text = lang.pick(
                                "Tanı Kayıtları (Mahrem)",
                                "Diagnostic Logs (Private)",
                                "سجلات التشخيص (خاصة)",
                                "Журналы диагностики"
                            ),
                            fontWeight = FontWeight.Bold,
                            fontSize = 16.sp
                        )
                    }
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Rounded.Close, contentDescription = null)
                    }
                }

                Text(
                    text = if (FieldTestLogger.writeFailed) lang.pick(
                        "Yazma hatası oluştu. Cihaz depolama alanını kontrol et.",
                        "Write failed. Check device storage space.",
                        "فشلت الكتابة. تحقق من مساحة التخزين.",
                        "Ошибка записи. Проверьте свободное место."
                    ) else lang.pick(
                        "Günlük kayıtlar otomatik olarak ${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY} klasöründe saklanır. Aşağıdan istediğin günü seçip inceleyebilirsin.",
                        lang.formatText("Daily logs are automatically saved in @0. Pick any day below to inspect.", "${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY}"),
                        "تُحفظ السجلات اليومية تلقائياً في ${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY}. اختر أي يوم أدناه للفحص.",
                        "Ежедневные журналы сохраняются в ${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY}. Выберите любой день ниже."
                    ),
                    fontSize = 11.sp,
                    color = if (FieldTestLogger.writeFailed) SieveRed else MaterialTheme.colorScheme.onSurfaceVariant
                )

                Spacer(Modifier.height(10.dp))

                if (files.isEmpty()) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth(),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = lang.pick(
                                "Henüz kayıtlı tanı dosyası yok.",
                                "No diagnostic log files yet.",
                                "لا توجد ملفات سجل حتى الآن.",
                                "Файлов журналов пока нет."
                            ),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            fontSize = 13.sp
                        )
                    }
                } else {
                    val todayStr = remember { java.time.LocalDate.now().toString() }
                    val yesterdayStr = remember { java.time.LocalDate.now().minusDays(1).toString() }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(
                                Icons.Rounded.FolderOpen,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(14.dp)
                            )
                            Spacer(Modifier.width(4.dp))
                            Text(
                                text = "${FieldTestLogger.PUBLIC_LOG_FOLDER_DISPLAY} · ${files.size} " + lang.pick("gün", "days", "يوم", "дн."),
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.primary
                            )
                        }
                        Text(
                            text = lang.pick("← Kaydır →", "← Scroll →", "← مرر →", "← Листайте →"),
                            fontSize = 10.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    LazyRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        items(files, key = { it.fileName }) { info ->
                            val friendly = when (info.dateLabel) {
                                todayStr -> lang.pick("Bugün", "Today", "اليوم", "Сегодня") + " · ${info.dateLabel}"
                                yesterdayStr -> lang.pick("Dün", "Yesterday", "أمس", "Вчера") + " · ${info.dateLabel}"
                                else -> info.dateLabel
                            }
                            FilterChip(
                                selected = selectedFile?.fileName == info.fileName,
                                onClick = { onSelectFile(info) },
                                label = { Text("$friendly (${info.sizeKb} KB)", fontSize = 11.sp) }
                            )
                        }
                    }

                    Spacer(Modifier.height(8.dp))

                    selectedFile?.let { info ->
                        val lastPage = (((info.byteCount - 1L).coerceAtLeast(0L)) / FieldTestLogger.PAGE_BYTES).toInt()
                        var page by remember(info) { androidx.compose.runtime.mutableIntStateOf(lastPage) }
                        var preview by remember(info, page) { mutableStateOf("") }
                        LaunchedEffect(info, page) {
                            preview = withContext(Dispatchers.IO) { FieldTestLogger.readPage(info.file, page) }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            TextButton(onClick = { page-- }, enabled = page > 0) {
                                Text(lang.pick("‹ Önceki", "‹ Prev", "‹ السابق", "‹ Назад"), fontSize = 12.sp)
                            }
                            Text(
                                text = "${page + 1} / ${lastPage + 1}",
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                            TextButton(onClick = { page++ }, enabled = page < lastPage) {
                                Text(lang.pick("Sonraki ›", "Next ›", "التالي ›", "Далее ›"), fontSize = 12.sp)
                            }
                        }

                        Surface(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = MaterialTheme.colorScheme.background,
                            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
                        ) {
                            val scrollState = rememberScrollState()
                            Text(
                                text = preview.ifBlank { "..." },
                                fontFamily = FontFamily.Monospace,
                                fontSize = 10.sp,
                                lineHeight = 14.sp,
                                modifier = Modifier
                                    .fillMaxSize()
                                    .verticalScroll(scrollState)
                                    .padding(10.dp)
                            )
                        }

                        Spacer(Modifier.height(10.dp))

                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Button(
                                onClick = { onShareFile(info) },
                                shape = RoundedCornerShape(10.dp)
                            ) {
                                Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(lang.pick("Bu Günü Paylaş", "Share Day", "مشاركة اليوم", "Отправить день"), fontSize = 11.sp)
                            }
                            OutlinedButton(
                                onClick = onShareAll,
                                shape = RoundedCornerShape(10.dp)
                            ) {
                                Text(lang.pick("Tam Raporu Paylaş", "Share Full Report", "مشاركة التقرير الكامل", "Полный отчет"), fontSize = 11.sp)
                            }
                            OutlinedButton(
                                onClick = { onCopyPage(preview) },
                                enabled = preview.isNotBlank(),
                                shape = RoundedCornerShape(10.dp)
                            ) {
                                Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(lang.pick("Sayfayı Kopyala", "Copy Page", "نسخ الصفحة", "Копировать"), fontSize = 11.sp)
                            }
                            TextButton(
                                onClick = { confirmClear = true },
                                colors = ButtonDefaults.textButtonColors(contentColor = SieveRed)
                            ) {
                                Icon(Icons.Rounded.DeleteOutline, contentDescription = null, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(lang.pick("Temizle", "Clear All", "مسح الكل", "Очистить"), fontSize = 11.sp)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsSwitchRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onCheckedChange(!checked) }
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
            Text(subtitle, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.width(8.dp))
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun SettingsSectionCard(
    title: String,
    icon: ImageVector,
    content: @Composable () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
    ) {
        Column(modifier = Modifier.padding(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(icon, contentDescription = null, tint = SieveBlue, modifier = Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text(title, fontWeight = FontWeight.Bold, fontSize = 15.sp)
            }
            Spacer(Modifier.height(10.dp))
            content()
        }
    }
}

@Composable
private fun SevenDayStatsCard(
    title: String,
    points: List<DailyStatPoint>,
    lang: AppLang = AppLang.TR,
) {
    val maxVal = (points.maxOfOrNull { maxOf(it.tlsBypassed, it.adsBlocked) } ?: 1L).coerceAtLeast(1L)
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = title,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "● TLS",
                        fontSize = 10.sp,
                        color = SieveGreen,
                        fontWeight = FontWeight.Bold,
                        softWrap = false,
                        maxLines = 1
                    )
                    Text(
                        text = lang.pick("● Reklam", "● Ads", "● إعلانات", "● Реклама"),
                        fontSize = 10.sp,
                        color = SieveAmber,
                        fontWeight = FontWeight.Bold,
                        softWrap = false,
                        maxLines = 1
                    )
                }
            }
            Spacer(Modifier.height(12.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(74.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Bottom
            ) {
                points.forEach { pt ->
                    val tlsH = ((pt.tlsBypassed.toFloat() / maxVal) * 46f).coerceAtLeast(3f)
                    val adH = ((pt.adsBlocked.toFloat() / maxVal) * 46f).coerceAtLeast(3f)
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Bottom,
                        modifier = Modifier.weight(1f)
                    ) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(3.dp),
                            verticalAlignment = Alignment.Bottom
                        ) {
                            Box(
                                modifier = Modifier
                                    .width(8.dp)
                                    .height(tlsH.dp)
                                    .clip(RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp))
                                    .background(SieveGreen)
                            )
                            Box(
                                modifier = Modifier
                                    .width(8.dp)
                                    .height(adH.dp)
                                    .clip(RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp))
                                    .background(SieveAmber)
                            )
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = pt.dayLabel,
                            fontSize = 10.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun PublicWifiBankShieldCard(
    config: AndroidConfigModel,
    strings: SieveStrings,
    status: EngineStatusModel,
    wifiAudit: WifiSecurityAuditModel?,
    isAuditing: Boolean,
    autoBankingActive: Boolean,
    autoEduroamActive: Boolean,
    currentWifiSsid: String?,
    isCurrentWifiTrusted: Boolean,
    onAuditClick: () -> Unit,
    onToggleShield: (Boolean) -> Unit,
) {
    val lang = strings.lang
    val riskColor = when {
        wifiAudit?.riskLevel == "danger" -> SieveRed
        wifiAudit?.riskLevel == "caution" || autoBankingActive -> SieveAmber
        else -> SieveGreen
    }
    val riskBg = when (wifiAudit?.riskLevel) {
        "danger" -> SieveRedDim
        "caution" -> SieveAmberDim
        else -> SieveGreenDim
    }
    val subtitleText = when {
        !status.running -> lang.pick(
            "Etkinleşmesi için yukarıdan Sieve'i bağla",
            "Connect Sieve above to activate shield",
            "قم بتشغيل Sieve أعلاه لتفعيل الدرع",
            "Подключите Sieve выше для активации щита"
        )
        autoBankingActive && currentWifiSsid == null -> lang.pick(
            "Bilinmeyen Wi-Fi · Banka modu otomatik açık",
            "Unknown Wi-Fi · Bank mode auto-enabled",
            "واي فاي غير معروف · وضع البنوك نشط تلقائياً",
            "Неизвестный Wi-Fi · Режим банков вкл."
        )
        autoBankingActive -> lang.pick(
            "Güvenli liste dışı Wi-Fi · Banka modu otomatik açık",
            "Untrusted Wi-Fi · Bank mode auto-enabled",
            "واي فاي غير موثوق · وضع البنوك نشط تلقائياً",
            "Недоверенный Wi-Fi · Режим банков вкл."
        )
        isCurrentWifiTrusted && !currentWifiSsid.isNullOrBlank() -> lang.pick(
            "Güvenli Wi-Fi ($currentWifiSsid) · e-Devlet doğrudan",
            lang.formatText("Trusted Wi-Fi (@0) · e-Gov direct", "$currentWifiSsid"),
            "واي فاي موثوق ($currentWifiSsid) · الحكومية مباشرة",
            "Доверенный Wi-Fi ($currentWifiSsid) · Госсервисы напрямую"
        )
        autoEduroamActive -> lang.pick(
            "Eduroam modu · Yerel reklam engel açık",
            "Eduroam mode · Local AdBlock on",
            "وضع Eduroam · مانع الإعلانات المحلي نشط",
            "Режим Eduroam · Локальный блок рекламы вкл."
        )
        status.upstreamTunnelActive -> lang.pick(
            "e-Devlet doğrudan · Özel tünel açık",
            "e-Gov direct · Custom tunnel on",
            "الحكومية مباشرة · النفق المخصص نشط",
            "Госсервисы напрямую · Свой туннель вкл."
        )
        else -> lang.pick(
            "e-Devlet doğrudan · Bankalara şifreli DNS",
            "e-Gov direct · Encrypted DNS for banks",
            "الحكومية مباشرة · DNS مشفّر للبنوك",
            "Госсервисы напрямую · Шифрованный DNS для банков"
        )
    }
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(
            1.dp,
            if (wifiAudit?.riskLevel == "danger") SieveRed.copy(alpha = 0.6f)
            else if (autoBankingActive) SieveAmber.copy(alpha = 0.45f)
            else MaterialTheme.colorScheme.outline
        )
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Security,
                        contentDescription = null,
                        tint = if (config.publicWifiShieldEnabled || autoBankingActive) riskColor else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(22.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Column {
                        Text(
                            text = strings.wifiShieldTitle,
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp
                        )
                        Text(
                            text = buildString {
                                append(subtitleText)
                                if (status.threatsBlocked > 0) {
                                    append(lang.pick(" • ${status.threatsBlocked} engel", lang.formatText(" • @0 blocked", "${status.threatsBlocked}"), " • ${status.threatsBlocked} محظور", " • ${status.threatsBlocked} блок."))
                                }
                            },
                            fontSize = 11.sp,
                            color = if (autoBankingActive || !status.running) SieveAmber else MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
                Switch(
                    checked = config.publicWifiShieldEnabled || autoBankingActive,
                    onCheckedChange = onToggleShield
                )
            }

            if (wifiAudit != null) {
                Spacer(Modifier.height(10.dp))
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = riskBg,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(modifier = Modifier.padding(10.dp)) {
                        Text(
                            text = when (wifiAudit.riskLevel) {
                                "danger" -> lang.pick(
                                    "TEHLİKE ALGILANDI (${wifiAudit.elapsedMs} ms)",
                                    lang.formatText("THREAT DETECTED (@0 ms)", "${wifiAudit.elapsedMs}"),
                                    "تم اكتشاف تهديد (${wifiAudit.elapsedMs} ms)",
                                    "ОБНАРУЖЕНА УГРОЗА (${wifiAudit.elapsedMs} мс)"
                                )
                                "caution" -> lang.pick(
                                    "DİKKAT · SIEVE KORUYOR (${wifiAudit.elapsedMs} ms)",
                                    lang.formatText("CAUTION · PROTECTED BY SIEVE (@0 ms)", "${wifiAudit.elapsedMs}"),
                                    "تنبيه · محمي بواسطة Sieve (${wifiAudit.elapsedMs} ms)",
                                    "ВНИМАНИЕ · ЗАЩИТА SIEVE (${wifiAudit.elapsedMs} мс)"
                                )
                                else -> lang.pick(
                                    "WI-FI AĞI TEMİZ (${wifiAudit.elapsedMs} ms)",
                                    lang.formatText("WI-FI NETWORK CLEAN (@0 ms)", "${wifiAudit.elapsedMs}"),
                                    "شبكة الواي فاي آمنة (${wifiAudit.elapsedMs} ms)",
                                    "СЕТЬ WI-FI БЕЗОПАСНА (${wifiAudit.elapsedMs} мс)"
                                )
                            },
                            fontSize = 11.sp,
                            fontWeight = FontWeight.ExtraBold,
                            color = riskColor
                        )
                        Spacer(Modifier.height(3.dp))
                        Text(
                            text = wifiAudit.summary,
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurface
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = "• ${wifiAudit.tlsDetail}",
                            fontSize = 10.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))
            OutlinedButton(
                onClick = onAuditClick,
                enabled = !isAuditing,
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(12.dp)
            ) {
                if (isAuditing) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 2.dp
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(strings.wifiShieldAuditing, fontSize = 12.sp)
                } else {
                    Icon(Icons.Rounded.Wifi, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.wifiShieldAuditBtn, fontSize = 12.sp)
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun OnboardingTourScreen(
    lang: AppLang = AppLang.TR,
    currentLanguagePref: String = "system",
    onSelectLanguage: (String) -> Unit = {},
    onFinish: () -> Unit,
) {
    data class TourSlide(
        val icon: ImageVector,
        val accent: Color,
        val title: String,
        val body: String,
        val extra: String? = null,
    )

    val slides = remember(lang) {
        when (lang) {
            AppLang.EN, AppLang.DE, AppLang.SL, AppLang.ES, AppLang.ZH, AppLang.PT, AppLang.PT_BR, AppLang.FR, AppLang.HI -> listOf(
                TourSlide(
                    icon = Icons.Rounded.Shield,
                    accent = BykyoGold,
                    title = lang.formatText("Fast & Serverless"),
                    body = lang.formatText("No remote VPN server. Your traffic stays on your phone; encrypted DNS and DPI bypass only run for restricted sites."),
                    extra = lang.formatText("Games and normal sites stay at full speed.")
                ),
                TourSlide(
                    icon = Icons.Rounded.School,
                    accent = SievePurple,
                    title = lang.formatText("Eduroam & GSBWiFi Ready"),
                    body = lang.formatText("Blocks ads locally on-device. Works smoothly on campus Eduroam and dorm GSBWiFi without breaking internet."),
                    extra = lang.formatText("Captive portal login pages always remain accessible.")
                ),
                TourSlide(
                    icon = Icons.Rounded.Security,
                    accent = SieveGreen,
                    title = lang.formatText("Trusted Wi-Fi & Bank Shield"),
                    body = lang.formatText("Add your home or work Wi-Fi as trusted in Settings. Bank Security Mode turns on automatically on unknown Wi-Fi."),
                    extra = lang.formatText("e-Gov apps always connect directly without interference.")
                ),
                TourSlide(
                    icon = Icons.Rounded.Tune,
                    accent = SieveBlue,
                    title = lang.formatText("You're in Control"),
                    body = lang.formatText("Add sites in Packs, exclude apps in Apps, test your line in Live. Don't forget to disable battery restriction."),
                    extra = null
                ),
            )
            AppLang.AR -> listOf(
                TourSlide(
                    icon = Icons.Rounded.Shield,
                    accent = BykyoGold,
                    title = "سريع وبلا خادم",
                    body = "لا يوجد خادم VPN بعيد. تبقى بياناتك على هاتفك؛ يعمل DNS المشفّر وتجاوز DPI فقط للمواقع المحجوبة.",
                    extra = "الألعاب والمواقع العادية تعمل بكامل سرعتها."
                ),
                TourSlide(
                    icon = Icons.Rounded.School,
                    accent = SievePurple,
                    title = "جاهز لشبكات Eduroam و GSBWiFi",
                    body = "يحظر الإعلانات محلياً على جهازك. يعمل بسلاسة على شبكات الجامعات والسكن دون قطع الإنترنت.",
                    extra = "تظل صفحات تسجيل الدخول للشبكة متاحة دائماً."
                ),
                TourSlide(
                    icon = Icons.Rounded.Security,
                    accent = SieveGreen,
                    title = "الواي فاي الموثوق ودرع البنوك",
                    body = "أضف شبكة منزلك أو عملك كموثوقة في الإعدادات. يشتغل وضع أمان البنوك تلقائياً على الشبكات غير المعروفة.",
                    extra = "تتصل التطبيقات الحكومية مباشرة دون أي تدخل."
                ),
                TourSlide(
                    icon = Icons.Rounded.Tune,
                    accent = SieveBlue,
                    title = "التحكم بيدك",
                    body = "أضف المواقع من الحزم، واستثنِ التطبيقات، واختبر اتصالك من مباشر. لا تنسَ إيقاف قيود البطارية.",
                    extra = null
                ),
            )
            AppLang.RU -> listOf(
                TourSlide(
                    icon = Icons.Rounded.Shield,
                    accent = BykyoGold,
                    title = "Быстро и без серверов",
                    body = "Никаких удалённых VPN-серверов. Трафик остаётся на вашем телефоне; шифрованный DNS и обход DPI работают только для заблокированных сайтов.",
                    extra = "Игры и обычные сайты работают на полной скорости."
                ),
                TourSlide(
                    icon = Icons.Rounded.School,
                    accent = SievePurple,
                    title = "Готов к Eduroam и GSBWiFi",
                    body = "Блокирует рекламу локально на устройстве. Стабильно работает в университетских сетях и общежитиях.",
                    extra = "Страницы авторизации (captive portal) всегда остаются доступными."
                ),
                TourSlide(
                    icon = Icons.Rounded.Security,
                    accent = SieveGreen,
                    title = "Доверенный Wi-Fi и щит банков",
                    body = "Добавьте домашний или рабочий Wi-Fi в доверенные в Настройках. В незнакомых сетях защита банков включается автоматически.",
                    extra = "Государственные приложения всегда подключаются напрямую."
                ),
                TourSlide(
                    icon = Icons.Rounded.Tune,
                    accent = SieveBlue,
                    title = "Всё под вашим контролем",
                    body = "Добавляйте сайты в Пакетах, исключайте приложения, проверяйте линию в Мониторе. Не забудьте отключить ограничения батареи.",
                    extra = null
                ),
            )
            AppLang.TR -> listOf(
                TourSlide(
                    icon = Icons.Rounded.Shield,
                    accent = BykyoGold,
                    title = "Hızlı ve Sunucusuz",
                    body = "Uzak VPN sunucusu yok. Trafiğin telefonundan çıkmaz; sadece engelli sitelerde şifreli DNS ve DPI aşımı çalışır.",
                    extra = "Oyunlar ve normal siteler hız kaybetmez."
                ),
                TourSlide(
                    icon = Icons.Rounded.School,
                    accent = SievePurple,
                    title = "Eduroam & GSBWiFi Uyumlu",
                    body = "Reklamları cihaz içinde keser. Üniversite Eduroam ve yurt GSBWiFi ağlarında interneti bozmadan reklam engeller.",
                    extra = "Giriş ekranları (captive portal) her zaman açık kalır."
                ),
                TourSlide(
                    icon = Icons.Rounded.Security,
                    accent = SieveGreen,
                    title = "Güvenli Wi-Fi & Banka Kalkanı",
                    body = "Ayarlar'dan ev veya iş Wi-Fi'nı güvenliye ekle. Listede olmayan bir Wi-Fi'ya bağlandığında banka güvenlik modu otomatik açılır.",
                    extra = "e-Devlet, e-Nabız ve MHRS her zaman doğrudan bağlanır."
                ),
                TourSlide(
                    icon = Icons.Rounded.Tune,
                    accent = SieveBlue,
                    title = "Kontrol Sende",
                    body = "Paketler'den site ekle, Uygulamalar'dan hariç tut, Canlı'dan hattını test et. Pil kısıtlamasını kapatmayı unutma.",
                    extra = null
                ),
            )
        }
    }

    var page by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val slide = slides[page]
    val isLast = page == slides.lastIndex

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MaterialTheme.colorScheme.background
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .systemBarsPadding()
                .padding(horizontal = 24.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.SpaceBetween,
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        SieveKalkanLogo(modifier = Modifier.size(26.dp), active = false)
                        Spacer(Modifier.width(8.dp))
                        Column {
                            Text("Sieve", fontWeight = FontWeight.Bold, fontSize = 18.sp)
                            Text(
                                text = lang.pick(
                                    "Gürültüyü süz, İnterneti özgürleştir.",
                                    "Filter the noise, free the internet.",
                                    "صفِّ الضوضاء، حرِّر الإنترنت.",
                                    "Фильтруй шум, освободи интернет."
                                ),
                                fontSize = 11.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                    TextButton(onClick = onFinish) {
                        Text(lang.pick("Atla", "Skip", "تخطي", "Пропустить"), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                Spacer(Modifier.height(8.dp))
                Box {
                    var choosing by remember { mutableStateOf(false) }
                    val options = lang.options()
                    TextButton(onClick = { choosing = true }) {
                        Text((options.firstOrNull { it.first == currentLanguagePref }?.second ?: lang.nativeName) + " ▾")
                    }
                    androidx.compose.material3.DropdownMenu(choosing, { choosing = false }) {
                        options.forEach { (code, label) ->
                            androidx.compose.material3.DropdownMenuItem(
                                text = { Text(label) },
                                onClick = { choosing = false; onSelectLanguage(code) }
                            )
                        }
                    }
                }
            }

            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(116.dp)
                        .clip(CircleShape)
                        .background(slide.accent.copy(alpha = 0.14f))
                        .border(2.dp, slide.accent.copy(alpha = 0.45f), CircleShape)
                ) {
                    Icon(
                        imageVector = slide.icon,
                        contentDescription = slide.title,
                        tint = slide.accent,
                        modifier = Modifier.size(54.dp)
                    )
                }
                Spacer(Modifier.height(28.dp))
                Text(
                    text = slide.title,
                    style = MaterialTheme.typography.headlineSmall,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onSurface
                )
                Spacer(Modifier.height(12.dp))
                Text(
                    text = slide.body,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    lineHeight = 22.sp,
                    modifier = Modifier.padding(horizontal = 8.dp)
                )
                if (slide.extra != null) {
                    Spacer(Modifier.height(16.dp))
                    Surface(
                        color = slide.accent.copy(alpha = 0.12f),
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(
                            1.dp,
                            slide.accent.copy(alpha = 0.35f)
                        ),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = slide.extra,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.padding(14.dp)
                        )
                    }
                }
            }

            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    slides.indices.forEach { idx ->
                        val activeDot = idx == page
                        Box(
                            modifier = Modifier
                                .height(8.dp)
                                .width(if (activeDot) 28.dp else 8.dp)
                                .clip(RoundedCornerShape(4.dp))
                                .background(
                                    if (activeDot) slide.accent
                                    else MaterialTheme.colorScheme.outline
                                )
                        )
                    }
                }
                Spacer(Modifier.height(20.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    if (page > 0) {
                        OutlinedButton(
                            onClick = { page-- },
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(14.dp),
                            contentPadding = PaddingValues(vertical = 14.dp)
                        ) {
                            Text(lang.pick("Geri", "Back", "رجوع", "Назад"))
                        }
                    }
                    Button(
                        onClick = { if (isLast) onFinish() else page++ },
                        modifier = Modifier.weight(if (page > 0) 1.5f else 1f),
                        shape = RoundedCornerShape(14.dp),
                        contentPadding = PaddingValues(vertical = 14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = if (isLast) SieveGreen else slide.accent
                        )
                    ) {
                        Text(
                            text = if (isLast) lang.pick("Başla", "Start", "ابدأ", "Начать")
                            else lang.pick("Devam", "Next", "التالي", "Далее"),
                            color = if (!isLast && slide.accent == BykyoGold) BykyoOnGold else Color.White,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }
            }
        }
    }
}

private fun cleanDomainInput(raw: String): String? {
    val cleaned = raw.trim().lowercase()
        .removePrefix("https://")
        .removePrefix("http://")
        .substringBefore("/")
        .substringBefore(":")
    return if (cleaned.contains(".") && cleaned.length >= 3) cleaned else null
}
