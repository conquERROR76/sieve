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
import com.sieve.android.core.FieldTestLogger
import androidx.compose.foundation.lazy.LazyColumn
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
import androidx.compose.material.icons.rounded.HealthAndSafety
import androidx.compose.material.icons.rounded.Public
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material.icons.rounded.Router
import androidx.compose.material.icons.rounded.School
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Speed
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
import kotlinx.coroutines.Dispatchers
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
import com.sieve.android.core.DailyLogFileInfo
import com.sieve.android.core.DailyStatPoint
import com.sieve.android.core.DiagnoseResultModel
import com.sieve.android.core.EngineStatusModel
import com.sieve.android.core.HealthScanModel
import com.sieve.android.core.InstalledAppInfo
import com.sieve.android.core.LiveTrafficItem
import com.sieve.android.core.ServicePackModel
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
    onRequestBatteryWhitelist: () -> Unit,
    onAuditWifiSecurity: () -> Unit,
    autoKykActiveOverride: Boolean = false,
    autoEduroamActive: Boolean = false,
    autoBankingShieldActive: Boolean = false,
    currentWifiSsid: String? = null,
    isCurrentWifiTrusted: Boolean = false,
    liveDownloadBps: Long = 0L,
    liveUploadBps: Long = 0L,
    showFieldTest: Boolean = false,
    fieldLogSizeKb: Long = 0L,
    onOpenMarkerDialog: () -> Unit = {},
    onShareFieldLogsWhatsApp: () -> Unit = {},
    onOpenFieldLogsDialog: () -> Unit = {},
) {
    val en = strings.isEn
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
        "auto" -> if (en) "Auto DoH" else "Otomatik DoH"
        "cloudflare" -> "Cloudflare"
        "google" -> "Google"
        "ad_guard" -> "AdGuard"
        "ad_guard_ad_block" -> if (en) "AdGuard AdBlock" else "AdGuard Reklam Engel"
        "open_dns" -> "OpenDNS"
        "custom" -> if (en) "Custom DoH" else "Özel DoH"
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
                                    autoEduroamActive -> if (strings.isEn) "Eduroam mode · Local AdBlock on" else "Eduroam modu · Yerel reklam engel açık"
                                    autoBankingShieldActive -> if (strings.isEn) "Untrusted Wi-Fi · Bank Shield on" else "Bilinmeyen Wi-Fi · Banka modu açık"
                                    isCurrentWifiTrusted && !currentWifiSsid.isNullOrBlank() ->
                                        if (strings.isEn) "Trusted Wi-Fi: $currentWifiSsid" else "Güvenli Wi-Fi: $currentWifiSsid"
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

        // Session Download & Upload Indicator
        item {
            SessionTrafficCard(
                active = active,
                downloadBytes = status.rxBytes,
                uploadBytes = status.txBytes,
                downloadBps = liveDownloadBps,
                uploadBps = liveUploadBps,
                isEn = en,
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
                text = if (en)
                    "Note: The 4 quick controls below and Wi-Fi / Bank Shield only take effect when Sieve is connected above."
                else
                    "Not: Aşağıdaki 4 hızlı kontrol ve Wi-Fi / Banka Kalkanı, yalnızca yukarıdaki BAĞLAN tuşuyla Sieve açıldığında aktif olur.",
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

        item { NetworkTools(strings.isEn) }
        // Field-Test (Beta) Diagnostic & 1-Tap WhatsApp Log Card (hidden in release/debug)
        if (showFieldTest) {
            item {
                FieldTestBetaCard(
                    isEn = en,
                    logSizeKb = fieldLogSizeKb,
                    onMarkIssue = onOpenMarkerDialog,
                    onShareWhatsApp = onShareFieldLogsWhatsApp,
                    onViewLogs = onOpenFieldLogsDialog,
                )
            }
        }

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
                isEn = en,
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
        item { DeveloperLinks(strings.isEn) }
    }
}

@Composable
private fun SessionTrafficCard(
    active: Boolean,
    downloadBytes: Long,
    uploadBytes: Long,
    downloadBps: Long,
    uploadBps: Long,
    isEn: Boolean,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(
            1.dp,
            if (active) SieveGreen.copy(alpha = 0.35f) else MaterialTheme.colorScheme.outline
        )
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (isEn) "↓ Download" else "↓ İndirme",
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
                    text = if (active) formatRateUi(downloadBps) else if (isEn) "Idle" else "Beklemede",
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
                    text = if (isEn) "↑ Upload" else "↑ Yükleme",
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
                    text = if (active) formatRateUi(uploadBps) else if (isEn) "Idle" else "Beklemede",
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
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
    val en = strings.isEn
    var newDomain by remember { mutableStateOf("") }
    var newAdRule by remember { mutableStateOf("") }
    var adRuleIsWhitelist by remember { mutableStateOf(true) }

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
                        Text(if (en) "Add custom DPI domain (e.g. discord.com)" else "Özel DPI sitesi ekle (ör. discord.com)")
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
                    Icon(Icons.Rounded.Add, contentDescription = if (en) "Add" else "Ekle")
                }
            }
        }

        if (config.customDomains.isNotEmpty()) {
            item {
                DomainListCard(
                    title = if (en) "Custom DPI Sites (${config.customDomains.size})" else "Özel DPI Siteleri (${config.customDomains.size})",
                    domains = config.customDomains,
                    accent = SieveBlue,
                    isEn = en,
                    onRemove = { d ->
                        onUpdateConfig(config.copy(customDomains = config.customDomains - d))
                    }
                )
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
                        text = if (en) "Ad Blocker Allowlist & Custom Blocklist" else "Reklam Engelleyici İzin & Özel Engel Listesi",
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
                                    if (en) "Allow (${config.adblockWhitelist.size})" else "İzin Ver (${config.adblockWhitelist.size})",
                                    fontSize = 12.sp
                                )
                            }
                        )
                        FilterChip(
                            selected = !adRuleIsWhitelist,
                            onClick = { adRuleIsWhitelist = false },
                            label = {
                                Text(
                                    if (en) "Block (${config.adblockCustomBlock.size})" else "Engelle (${config.adblockCustomBlock.size})",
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
                                    when {
                                        adRuleIsWhitelist && en -> "Exempt from AdBlock (e.g. ads.example.com)"
                                        adRuleIsWhitelist -> "Reklam engelinden muaf tut (ör. ads.example.com)"
                                        en -> "Block custom ad/tracker (e.g. tracker.site.com)"
                                        else -> "Özel reklam/takipçi engelle (ör. tracker.site.com)"
                                    }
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
                            Icon(Icons.Rounded.Add, contentDescription = if (en) "Add" else "Ekle")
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
                                    Icon(Icons.Rounded.Close, contentDescription = if (en) "Remove" else "Sil", tint = SieveRed, modifier = Modifier.size(16.dp))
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
                            text = "${pack.category} · ${pack.domains.size} ${if (en) "domains" else "alan adı"}",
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
private fun DomainListCard(
    title: String,
    domains: List<String>,
    accent: Color,
    isEn: Boolean = false,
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
                        Icon(Icons.Rounded.Close, contentDescription = if (isEn) "Remove" else "Sil", tint = SieveRed, modifier = Modifier.size(16.dp))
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
            val en = strings.isEn
            Text(
                text = when {
                    isIncludeOnly && en -> "Include-Only Mode: Only selected apps (e.g. Discord, Roblox, Chrome) go through Sieve; all other apps remain untouched."
                    isIncludeOnly -> "Ters Mod: Yalnızca işaretlediğin uygulamalar (ör. Discord, Roblox, Chrome) Sieve üzerinden geçer; diğer tüm uygulamalar dokunulmadan çalışır."
                    en -> "Exclude Mode: Selected apps (banks, e-Gov, games) bypass the Sieve tunnel with zero latency."
                    else -> "Hariç Tutma Modu: İşaretli uygulamalar (Türk bankaları, e-Devlet, oyunlar) sıfır gecikmeyle Sieve tüneli dışında kalır."
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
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
                    text = when {
                        isIncludeOnly && en -> "Included in Sieve: ${activeSelection.size} apps"
                        isIncludeOnly -> "Sieve'e dahil: ${activeSelection.size} uygulama"
                        en -> "Excluded: ${activeSelection.size} apps"
                        else -> "Hariç tutulan: ${activeSelection.size} paket"
                    },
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
                                        text = if (strings.isEn) "Shield" else "Kalkan",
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
    onRunHealthScan: () -> Unit,
    onTestDomain: (String) -> Unit,
    onAddCustomDomain: (String) -> Unit,
    onAllowAdDomain: (String) -> Unit,
    onBlockAdDomain: (String) -> Unit,
    onClearLogs: () -> Unit,
) {
    val en = strings.isEn
    var testInput by remember { mutableStateOf("discord.com") }
    var selectedItem by remember { mutableStateOf<LiveTrafficItem?>(null) }
    var showLogsMode by remember { mutableStateOf(false) }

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
                        text = if (en) "Last action: ${item.strategy} (${item.time})" else "Son işlem: ${item.strategy} (${item.time})",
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
                        Text(if (en) "Test DPI Strategy" else "DPI Stratejisini Test Et")
                    }
                    OutlinedButton(
                        onClick = {
                            onAddCustomDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(if (en) "Add to Custom DPI List" else "Özel DPI Listesine Ekle")
                    }
                    OutlinedButton(
                        onClick = {
                            onAllowAdDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(if (en) "Exempt from AdBlock (Allow)" else "Reklam Engelinden Muaf Tut (İzin Ver)")
                    }
                    OutlinedButton(
                        onClick = {
                            onBlockAdDomain(item.domain)
                            selectedItem = null
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(if (en) "Add to Custom AdBlock List" else "Özel Reklam Engeline Ekle", color = SieveAmber)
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
                            text = if (en) "Fastest DoH: ${healthScan.fastestDoh ?: "Unreachable"}" else "En Hızlı DoH: ${healthScan.fastestDoh ?: "Ölçülemedi"}",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = SieveGreen
                        )
                        Text(
                            text = if (en)
                                "Recommended Strategy: ${healthScan.recommendedStrategy ?: "Auto"} (${healthScan.elapsedMs} ms)"
                            else
                                "Önerilen Strateji: ${healthScan.recommendedStrategy ?: "Otomatik"} (${healthScan.elapsedMs} ms)",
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
                                        text = if (ping.ok) "${ping.latencyMs} ms" else if (en) "Timeout" else "Zaman aşımı",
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
                                            text = if (en) "Strategy: ${testResult.strategy} · IP: ${testResult.resolvedIp ?: "-"}"
                                            else "Strateji: ${testResult.strategy} · IP: ${testResult.resolvedIp ?: "-"}",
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

        // Live Traffic Stream / System Logs Toggle Header
        item {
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
                    Icon(Icons.Rounded.DeleteOutline, contentDescription = if (en) "Clear" else "Temizle")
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
                    "bank_safe" -> if (en) "BANK" else "BANKA"
                    "tunnel" -> if (en) "TUNNEL" else "TÜNEL"
                    "shield_http" -> if (en) "SHIELD" else "KALKAN"
                    "fail" -> if (en) "ERR" else "HATA"
                    else -> if (en) "DIRECT" else "DİREKT"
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
    onExportConfigShare: () -> Unit,
    onCopyConfigJson: () -> Unit,
    onCopyText: (String, String) -> Unit = { _, _ -> },
    onImportConfigJson: (String) -> Boolean,
    backupJsonProvider: () -> String,
    installSourceLabel: String,
    currentVersion: String,
    updateResult: UpdateCheckResult?,
    isCheckingUpdate: Boolean,
    onCheckUpdate: () -> Unit,
    onOpenUrl: (String) -> Unit,
    onAddCurrentTrustedWifi: () -> Unit = {},
    onReplayOnboarding: () -> Unit = {},
    currentWifiSsid: String? = null,
) {
    val en = strings.isEn
    var showImportDialog by remember { mutableStateOf(false) }
    var importText by remember { mutableStateOf("") }
    var importError by remember { mutableStateOf<String?>(null) }
    var showBackupQr by remember { mutableStateOf(false) }

    if (showImportDialog) {
        AlertDialog(
            onDismissRequest = { showImportDialog = false },
            title = { Text(if (en) "Import Settings Backup" else "Ayar Yedeğini İçe Aktar") },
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
                            Text(if (en) "Paste Sieve JSON backup here..." else "Sieve JSON yedeğini buraya yapıştır...")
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
                        importError = if (en) "Invalid Sieve JSON format." else "Geçersiz Sieve JSON formatı."
                    }
                }) {
                    Text(if (en) "Restore" else "Geri Yükle")
                }
            },
            dismissButton = {
                TextButton(onClick = { showImportDialog = false }) {
                    Text(if (en) "Cancel" else "İptal")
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
            title = { Text(if (en) "Settings Sync QR Code" else "Ayar Senkronizasyon QR Kodu") },
            text = {
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                    when {
                        !qrReady -> CircularProgressIndicator(modifier = Modifier.size(32.dp))
                        qrBmp != null -> Image(
                            bitmap = qrBmp!!,
                            contentDescription = if (en) "Settings QR" else "Ayar QR",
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
                        text = if (en)
                            "Secrets-redacted backup QR code. Scan this QR or share JSON to transfer your settings to another phone or Windows Sieve."
                        else
                            "Sırlar gizlenmiş yedek QR kodu. Bu QR kodu veya JSON paylaşımını kullanarak ayarlarını başka bir telefona ya da Windows Sieve'e aktarabilirsin.",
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
                    "bykyo" to if (en) "Black & Gold" else "Siyah Altın",
                    "dark" to if (en) "Dark Blue" else "Koyu Mavi",
                    "amoled" to "AMOLED",
                    "light" to if (en) "Light" else "Açık",
                    "emerald" to if (en) "Emerald" else "Zümrüt",
                    "crimson" to if (en) "Crimson" else "Kızıl",
                    "violet" to if (en) "Violet" else "Mor Gece",
                    "ocean" to if (en) "Ocean" else "Okyanus",
                    "sunset" to if (en) "Sunset" else "Gün Batımı",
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
                val langs = listOf(
                    "system" to if (en) "System" else "Sistem",
                    "tr" to "Türkçe",
                    "en" to "English"
                )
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
                    text = if (en)
                        "Bank Security Mode automatically activates on any Wi-Fi network not in your trusted list. e-Gov apps connect directly."
                    else
                        "Güvenli listende olmayan her Wi-Fi ağında banka güvenlik modu otomatik açılır. e-Devlet doğrudan bağlanır.",
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                Text(
                    text = if (en) "Trusted Wi-Fi Networks (${config.trustedWifiSsids.size})" else "Güvenli Wi-Fi Ağları (${config.trustedWifiSsids.size})",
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
                            Text(if (en) "Wi-Fi name (e.g. Home_WiFi)" else "Wi-Fi adı (ör. Ev_WiFi)", fontSize = 12.sp)
                        },
                        shape = RoundedCornerShape(12.dp)
                    )
                    Button(
                        onClick = {
                            val clean = com.sieve.android.core.SievePrefs.sanitizeSsid(newSsid)
                            if (clean != null) {
                                val next = com.sieve.android.core.SievePrefs.sanitizeSsidList(config.trustedWifiSsids + clean)
                                onUpdateConfig(config.copy(trustedWifiSsids = next))
                                newSsid = ""
                            }
                        },
                        shape = RoundedCornerShape(12.dp),
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 14.dp)
                    ) {
                        Icon(Icons.Rounded.Add, contentDescription = if (en) "Add" else "Ekle")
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
                        text = when {
                            !currentWifiSsid.isNullOrBlank() && en -> "Add current network: $currentWifiSsid"
                            !currentWifiSsid.isNullOrBlank() -> "Şu anki ağı ekle: $currentWifiSsid"
                            en -> "Add current Wi-Fi as trusted"
                            else -> "Şu anki Wi-Fi'yı güvenli ekle"
                        },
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
                                    Icon(Icons.Rounded.Close, contentDescription = if (en) "Remove" else "Sil", modifier = Modifier.size(14.dp))
                                }
                            )
                        }
                    }
                } else {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = if (en)
                            "No trusted Wi-Fi added yet. Bank Security Mode stays active on all Wi-Fi networks."
                        else
                            "Henüz güvenli Wi-Fi eklenmedi. Tüm Wi-Fi ağlarında banka güvenlik modu açık çalışır.",
                        fontSize = 11.sp,
                        color = SieveAmber
                    )
                }
                Spacer(Modifier.height(8.dp))
                HorizontalDivider(color = MaterialTheme.colorScheme.outline)
                Spacer(Modifier.height(6.dp))
                SettingsSwitchRow(
                    title = if (en) "Public Wi-Fi Shield" else "Yabancı Wi-Fi Kalkanı",
                    subtitle = if (en) "Checks DNS integrity and TLS certificates" else "DNS ve sertifika kontrolü yapar",
                    checked = config.publicWifiShieldEnabled,
                    onCheckedChange = { onUpdateConfig(config.copy(publicWifiShieldEnabled = it)) }
                )
                SettingsSwitchRow(
                    title = if (en) "Encrypted DNS for Banks" else "Bankalara Şifreli DNS",
                    subtitle = if (en) "No DPI mutation on banking traffic, encrypted DNS only" else "Banka trafiğine DPI uygulamaz, sadece şifreli DNS kullanır",
                    checked = config.bankSafeDnsEnabled,
                    onCheckedChange = { onUpdateConfigAndRebuildTun(config.copy(bankSafeDnsEnabled = it)) }
                )
                SettingsSwitchRow(
                    title = if (en) "Block Unencrypted HTTP:80" else "Şifresiz HTTP:80 Engeli",
                    subtitle = if (en) "Blocks plaintext HTTP on untrusted public Wi-Fi" else "Yabancı Wi-Fi'da şifresiz HTTP bağlantılarını keser",
                    checked = config.strictHttpsPublicWifi,
                    onCheckedChange = { onUpdateConfig(config.copy(strictHttpsPublicWifi = it)) }
                )
            }
        }

        // Optional BYO Tunnel (VLESS / HTTPS / HTTP / SOCKS5)
        item {
            var tunnelInput by remember(config.upstreamTunnelUrl) { mutableStateOf(config.upstreamTunnelUrl) }
            SettingsSectionCard(
                title = if (en) "Custom Tunnel (Optional)" else "Özel Tünel (İsteğe Bağlı)",
                icon = Icons.Rounded.VpnLock
            ) {
                Text(
                    text = if (en)
                        "Connect your own vless://, https://, http:// or socks5:// server. e-Gov apps bypass directly."
                    else
                        "Kendi vless://, https://, http:// veya socks5:// sunucunu bağlayabilirsin. e-Devlet doğrudan çıkar.",
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(8.dp))
                SettingsSwitchRow(
                    title = if (en) "Enable BYO Privacy Tunnel" else "BYO Gizlilik Tünelini Etkinleştir",
                    subtitle = when {
                        config.upstreamTunnelEnabled && config.upstreamTunnelUrl.isNotBlank() && en -> "Active · Encrypted tunnel (e-Gov excluded)"
                        config.upstreamTunnelEnabled && config.upstreamTunnelUrl.isNotBlank() -> "Aktif · e-Devlet hariç şifreli tünel"
                        en -> "Off (local DPI + DoH mode)"
                        else -> "Kapalı (yerel DPI + DoH modu)"
                    },
                    checked = config.upstreamTunnelEnabled,
                    onCheckedChange = { enabled ->
                        onUpdateConfigAndRebuildTun(config.copy(upstreamTunnelEnabled = enabled))
                    }
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    if (en) "Tunnel Routing Mode" else "Tünel Yönlendirme Modu",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.primary
                )
                Spacer(Modifier.height(4.dp))
                val modes = listOf(
                    "all_except_gov" to if (en) "All Except e-Gov" else "e-Devlet Hariç Tümü",
                    "banks_only" to if (en) "Banks Only" else "Sadece Bankalar",
                    "fallback_only" to if (en) "DPI Fallback Only" else "Sadece DPI Yetmezse"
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
                            Text(if (en) "Test Tunnel" else "Tüneli Test Et", fontSize = 12.sp)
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
                title = if (en) "Automation, Notifications & Tunnel" else "Otomasyon, Bildirim & Tünel",
                icon = Icons.Rounded.VpnLock
            ) {
                SettingsSwitchRow(
                    title = if (en) "Auto-Start on Boot" else "Açılışta Otomatik Başlat",
                    subtitle = if (en) "Starts Sieve automatically after device restart" else "Telefon yeniden başladığında Sieve otomatik devreye girer",
                    checked = config.bootAutoStart,
                    onCheckedChange = { onUpdateConfig(config.copy(bootAutoStart = it)) }
                )
                SettingsSwitchRow(
                    title = if (en) "Auto KYK / Captive Portal Detection" else "Otomatik KYK / Captive Portal Algılama",
                    subtitle = if (en) "Automatically enables dorm mode on campus/dorm Wi-Fi" else "Yurt/okul ağına bağlanınca otomatik KYK moduna geçer",
                    checked = config.autoKykDetect,
                    onCheckedChange = { onUpdateConfig(config.copy(autoKykDetect = it)) }
                )
                SettingsSwitchRow(
                    title = if (en) "Dual-Stack IPv6 Support" else "Dual-Stack IPv6 Desteği",
                    subtitle = if (en) "Full IPv4 + IPv6 tunnel (prevents carrier IPv6 leaks)" else "IPv4 + IPv6 tam tünel (operatör IPv6 sızıntısını önler)",
                    checked = config.ipv6Enabled,
                    onCheckedChange = onToggleIpv6
                )
                SettingsSwitchRow(
                    title = if (en) "Show Status Notification" else "Üst Durum Bildirimini Göster",
                    subtitle = if (en)
                        "Show Sieve card in notification bar while active (internet stays on even if off or swiped away)"
                    else
                        "Sieve açıkken üst bildirim çubuğunda durum kartı göster (kapatılsa da internet kesilmez)",
                    checked = config.showStatusNotification,
                    onCheckedChange = { onUpdateConfig(config.copy(showStatusNotification = it)) }
                )
                if (config.showStatusNotification) {
                    SettingsSwitchRow(
                        title = if (en) "Live Speed & Counters in Notification" else "Bildirimde Canlı Hız & Sayaç",
                        subtitle = if (en) "Show ↓↑ KB/s speed, bypassed TLS and ad count in notification" else "↓↑ KB/s hızı, aşılan TLS ve reklam sayacını bildirimde göster",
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
                        if (en) "Open Always-On VPN Settings" else "Her Zaman Açık VPN (Always-On) Ayarını Aç",
                        fontSize = 12.sp
                    )
                }
            }
        }

        // Per-Network ISP Profiles (Wi-Fi vs Mobile 4.5G/5G)
        item {
            val isps = listOf(
                "auto" to if (en) "Auto" else "Otomatik",
                "superonline" to "Superonline",
                "turk_telecom" to "Türk Telekom",
                "vodafone" to "Vodafone",
                "turk_net" to "TurkNet",
                "kablonet" to "Kablonet",
                "gsb_wifi" to "GSBWIFI"
            )
            SettingsSectionCard(
                title = if (en) "Per-Network ISP Profile" else "Ağ Profiline Göre Otomatik ISS",
                icon = Icons.Rounded.Wifi
            ) {
                Text(
                    if (en) "Wi-Fi Network ISP Profile" else "Wi-Fi Ağı ISS Profili",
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
                    if (en) "4.5G / 5G Mobile Data ISP Profile" else "4.5G / 5G Mobil Veri ISS Profili",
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
                title = if (en) "Hotspot Sharing (Cellular & Wi-Fi → Hotspot)" else "Hotspot Paylaşımı (Mobil & Wi-Fi → Hotspot)",
                icon = Icons.Rounded.Router
            ) {
                SettingsSwitchRow(
                    title = if (en) "Share Uncensored Sieve Over Hotspot" else "Hotspot Üzerinden Sansürsüz Sieve Paylaş",
                    subtitle = if (en)
                        "Works for both Cellular → Hotspot and Wi-Fi → Hotspot. Automatically binds to your active Hotspot interface only (never public Wi-Fi)."
                    else
                        "Hem Mobil Veri → Hotspot hem Wi-Fi → Hotspot için çalışır. Yalnızca aktif Hotspot arayüzünde açılır; halka açık Wi-Fi'da açılmaz.",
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
                        val modeTag = when {
                            isWifiClientConnected -> "Wi-Fi → Hotspot"
                            en -> "Cellular → Hotspot"
                            else -> "Mobil Veri → Hotspot"
                        }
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
                                    text = when {
                                        status.hotspotProxyRunning && en -> "Hotspot Proxy Active · $modeTag"
                                        status.hotspotProxyRunning -> "Hotspot Proxy Aktif · $modeTag"
                                        en -> "Activates when Sieve connects · $modeTag"
                                        else -> "Sieve açılınca aktifleşir · $modeTag"
                                    },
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
                                    text = if (en)
                                        "On the connected device, set Wi-Fi Proxy to $localLanIp:${config.hotspotProxyPort} (or Auto-Proxy PAC URL above) to route through Sieve."
                                    else
                                        "Bağlanan cihazda Wi-Fi Proxy ayarını $localLanIp:${config.hotspotProxyPort} (veya yukarıdaki Otomatik PAC adresini) girince sansürsüz Sieve çalışır.",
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
                                        Text(if (en) "Copy IP:Port" else "IP:Port Kopyala", fontSize = 11.sp)
                                    }
                                    OutlinedButton(onClick = { onCopyText("PAC URL", pacUrl) }) {
                                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(14.dp))
                                        Spacer(Modifier.width(4.dp))
                                        Text(if (en) "Copy PAC" else "PAC Kopyala", fontSize = 11.sp)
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
                title = if (en) "DPI Bypass Mode" else "DPI Bypass Modu",
                icon = Icons.Rounded.Speed
            ) {
                val modes = listOf(
                    "turbo" to if (en) "Turbo (Fast)" else "Turbo (Hızlı)",
                    "balanced" to if (en) "Balanced (Recommended)" else "Dengeli (Önerilen)",
                    "strong" to if (en) "Strong (OOB)" else "Güçlü (OOB)"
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
                title = if (en) "Encrypted DNS (DoH)" else "Şifreli DNS (DoH)",
                icon = Icons.Rounded.Dns
            ) {
                val providers = listOf(
                    "auto" to if (en) "Auto" else "Otomatik",
                    "cloudflare" to "Cloudflare 1.1.1.1",
                    "google" to "Google 8.8.8.8",
                    "ad_guard" to "AdGuard",
                    "ad_guard_ad_block" to if (en) "AdGuard AdBlock" else "AdGuard Reklam Engel",
                    "open_dns" to "OpenDNS",
                    "custom" to if (en) "Custom DoH / DoT" else "Özel DoH / DoT"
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
                                    if (com.sieve.android.core.SievePrefs.isValidCustomDohUrl(customDohInput)) {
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
                                if (com.sieve.android.core.SievePrefs.isValidCustomDohUrl(trimmed)) {
                                    customDohError = null
                                    onUpdateConfig(config.copy(dohProvider = "custom", customDohUrl = trimmed))
                                } else {
                                    customDohError = if (en)
                                        "Enter a valid public https://, tls:// or dot:// URL."
                                    else
                                        "Geçerli bir herkese açık https://, tls:// veya dot:// URL girin."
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

        // Backup & Sync (Windows <-> Android)
        item {
            SettingsSectionCard(
                title = if (en) "Backup & Sync" else "Ayar Yedekleme & Senkronizasyon",
                icon = Icons.Rounded.Backup
            ) {
                Text(
                    text = if (en)
                        "Transfer your custom sites, packs, ad rules and DoH settings to another phone or Windows Sieve via JSON or QR code."
                    else
                        "Özel site listeni, paketlerini, reklam kurallarını ve DoH ayarlarını JSON veya QR kod ile başka cihaza / Windows Sieve'e taşı.",
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    OutlinedButton(onClick = onExportConfigShare) {
                        Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(if (en) "Share" else "Paylaş", fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = onCopyConfigJson) {
                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(if (en) "Copy" else "Kopyala", fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = { showBackupQr = true }) {
                        Icon(Icons.Rounded.QrCode2, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(if (en) "QR Code" else "QR Kod", fontSize = 12.sp)
                    }
                    Button(onClick = { showImportDialog = true }) {
                        Text(if (en) "Import" else "İçe Aktar", fontSize = 12.sp)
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
                Spacer(Modifier.height(6.dp))
                Text(
                    text = strings.updateSub,
                    fontSize = 11.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Button(
                        onClick = onCheckUpdate,
                        enabled = !isCheckingUpdate,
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
                    val url = updateResult?.downloadUrl
                    if (url != null) {
                        OutlinedButton(
                            onClick = { onOpenUrl(url) },
                            shape = RoundedCornerShape(12.dp)
                        ) {
                            Text(
                                text = when {
                                    updateResult.hasUpdate && en -> "Update"
                                    updateResult.hasUpdate -> "Güncelle"
                                    en -> "Open Page"
                                    else -> "Sayfayı Aç"
                                },
                                fontSize = 12.sp
                            )
                        }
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
                title = if (en) "System" else "Sistem",
                icon = Icons.Rounded.Security
            ) {
                Text(
                    text = if (en)
                        "• Quick Settings tile & Home Screen widget supported.\n• Ad blocker works locally on Eduroam and GSBWiFi."
                    else
                        "• Hızlı Ayarlar ve Ana Ekran widget'ı desteklenir.\n• Eduroam ve GSBWiFi'da reklam engelleyici yerel çalışır.",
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
                            text = when {
                                isBatteryOptimized && en -> "Disable Battery Restriction"
                                isBatteryOptimized -> "Pil Kısıtlamasını Kapat"
                                en -> "Battery Exempt Active"
                                else -> "Pil Muafiyeti Açık"
                            },
                            color = Color.Black,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 12.sp
                        )
                    }
                    OutlinedButton(
                        onClick = onReplayOnboarding,
                        shape = RoundedCornerShape(12.dp)
                    ) {
                        Text(if (en) "App Tour" else "Uygulama Turu", fontSize = 12.sp)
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
    isEn: Boolean = false,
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
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("● TLS", fontSize = 10.sp, color = SieveGreen, fontWeight = FontWeight.Bold)
                    Text(if (isEn) "● Ads" else "● Reklam", fontSize = 10.sp, color = SieveAmber, fontWeight = FontWeight.Bold)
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
    val en = strings.isEn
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
        !status.running && en -> "Connect Sieve above to activate shield"
        !status.running -> "Etkinleşmesi için yukarıdan Sieve'i bağla"
        autoBankingActive && currentWifiSsid == null && en -> "Unknown Wi-Fi · Bank mode auto-enabled"
        autoBankingActive && currentWifiSsid == null -> "Bilinmeyen Wi-Fi · Banka modu otomatik açık"
        autoBankingActive && en -> "Untrusted Wi-Fi · Bank mode auto-enabled"
        autoBankingActive -> "Güvenli liste dışı Wi-Fi · Banka modu otomatik açık"
        isCurrentWifiTrusted && !currentWifiSsid.isNullOrBlank() && en -> "Trusted Wi-Fi ($currentWifiSsid) · e-Gov direct"
        isCurrentWifiTrusted && !currentWifiSsid.isNullOrBlank() -> "Güvenli Wi-Fi ($currentWifiSsid) · e-Devlet doğrudan"
        autoEduroamActive && en -> "Eduroam mode · Local AdBlock on"
        autoEduroamActive -> "Eduroam modu · Yerel reklam engel açık"
        status.upstreamTunnelActive && en -> "e-Gov direct · Custom tunnel on"
        status.upstreamTunnelActive -> "e-Devlet doğrudan · Özel tünel açık"
        en -> "e-Gov direct · Encrypted DNS for banks"
        else -> "e-Devlet doğrudan · Bankalara şifreli DNS"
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
                                    append(if (en) " • ${status.threatsBlocked} blocked" else " • ${status.threatsBlocked} engel")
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
                                "danger" -> if (en) "THREAT DETECTED (${wifiAudit.elapsedMs} ms)" else "TEHLİKE ALGILANDI (${wifiAudit.elapsedMs} ms)"
                                "caution" -> if (en) "CAUTION · PROTECTED BY SIEVE (${wifiAudit.elapsedMs} ms)" else "DİKKAT · SIEVE KORUYOR (${wifiAudit.elapsedMs} ms)"
                                else -> if (en) "WI-FI NETWORK CLEAN (${wifiAudit.elapsedMs} ms)" else "WI-FI AĞI TEMİZ (${wifiAudit.elapsedMs} ms)"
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
private fun FieldTestBetaCard(
    isEn: Boolean = false,
    logSizeKb: Long,
    onMarkIssue: () -> Unit,
    onShareWhatsApp: () -> Unit,
    onViewLogs: () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, SieveAmber.copy(alpha = 0.55f))
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    Icon(
                        imageVector = Icons.Rounded.BugReport,
                        contentDescription = null,
                        tint = SieveAmber,
                        modifier = Modifier.size(22.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Column {
                        Text(
                            text = if (isEn) "Field Test Logs (Beta)" else "Saha Testi Kayıtları (Beta)",
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp
                        )
                        Text(
                            text = if (isEn) "Daily .txt: ${logSizeKb} KB · Domains redacted" else "Günlük .txt: ${logSizeKb} KB · Alan adları gizli",
                            fontSize = 11.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Button(
                    onClick = onMarkIssue,
                    shape = RoundedCornerShape(12.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = SieveAmber),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                ) {
                    Text(if (isEn) "Mark Issue" else "Sorun İşaretle", color = Color.Black, fontWeight = FontWeight.Bold, fontSize = 12.sp)
                }
                Button(
                    onClick = onShareWhatsApp,
                    shape = RoundedCornerShape(12.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = SieveGreen),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                ) {
                    Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(15.dp), tint = Color.White)
                    Spacer(Modifier.width(5.dp))
                    Text(if (isEn) "Send to WhatsApp" else "WhatsApp'a Gönder", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 12.sp)
                }
                OutlinedButton(
                    onClick = onViewLogs,
                    shape = RoundedCornerShape(12.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                ) {
                    Icon(Icons.Rounded.Description, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.width(5.dp))
                    Text(if (isEn) "Daily Logs" else "Günlük Loglar", fontSize = 12.sp)
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FieldTestMarkerDialog(
    isEn: Boolean = false,
    onDismiss: () -> Unit,
    onSubmit: (category: String) -> Unit,
) {
    val presets = if (isEn) listOf(
        "Site failed to open",
        "Internet froze",
        "Bank / e-Gov",
        "Voice call / Game",
        "Closed in background",
    ) else listOf(
        "Site açılmadı",
        "İnternet dondu",
        "Banka / e-Devlet",
        "Sesli arama / Oyun",
        "Arka planda kapandı",
    )
    var selectedCategory by remember(isEn) { mutableStateOf(presets.first()) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (isEn) "Add Issue Marker" else "Sorun İşareti Ekle", fontWeight = FontWeight.Bold, fontSize = 17.sp) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = if (isEn)
                        "Current network, TUN, memory and status snapshot will be saved with a timestamp."
                    else
                        "O anın ağ, TUN, bellek ve durum görüntüsü zaman damgasıyla .txt dosyasına kaydedilir.",
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    presets.forEach { p ->
                        FilterChip(
                            selected = selectedCategory == p,
                            onClick = { selectedCategory = p },
                            label = { Text(p, fontSize = 11.sp) }
                        )
                    }
                }
            }
        },
        confirmButton = {
            Button(onClick = { onSubmit(selectedCategory) }) {
                Text(if (isEn) "Save" else "Kaydet")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(if (isEn) "Cancel" else "İptal")
            }
        }
    )
}

@Composable
fun FieldTestLogsDialog(
    isEn: Boolean = false,
    files: List<DailyLogFileInfo>,
    selectedFile: DailyLogFileInfo?,
    onSelectFile: (DailyLogFileInfo) -> Unit,
    onShareFile: (DailyLogFileInfo) -> Unit,
    onShareAllWhatsApp: () -> Unit,
    onClearAll: () -> Unit,
    onDismiss: () -> Unit,
) {
    var confirm by remember { mutableStateOf(false) }
    var search by remember { mutableStateOf("") }
    Panel(if (isEn) "Beta logs" else "Beta günlükleri", onDismiss) {
        if (confirm) AlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text(if (isEn) "Delete all logs?" else "Tüm günlükler silinsin mi?") },
            text = { Text(if (isEn) "Older logs and reports will be permanently deleted." else "Eski kayıtlar ve raporlar da kalıcı olarak silinir.") },
            confirmButton = { TextButton({ confirm = false; onClearAll() }) { Text(if (isEn) "Delete all" else "Tümünü sil") } },
            dismissButton = { TextButton({ confirm = false }) { Text(if (isEn) "Cancel" else "Vazgeç") } }
        )
        Column(Modifier.fillMaxSize()) {
            Text(
                when {
                    FieldTestLogger.writeFailed && isEn -> "Write failed. Check storage space."
                    FieldTestLogger.writeFailed -> "Yazılamadı. Depolama alanını kontrol et."
                    isEn -> "Not auto-deleted. Older version logs are viewable locally."
                    else -> "Otomatik silinmez. Eski sürüm kayıtları sadece cihazda görüntülenir."
                },
                style = MaterialTheme.typography.bodySmall
            )
            OutlinedTextField(search, { search = it }, Modifier.fillMaxWidth(),
                singleLine = true, label = { Text(if (isEn) "Search date, day or model" else "Tarih, gün veya model ara") })
            LazyColumn(Modifier.weight(0.4f)) {
                items(files.filter { it.fileName.contains(search.trim(), true) }, key = { it.fileName }) { info ->
                    Row(Modifier.fillMaxWidth().clickable { onSelectFile(info) }.padding(vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        Text(info.dateLabel + " · " + info.sizeKb + " KB", Modifier.weight(1f), fontSize = 13.sp,
                            color = if (info == selectedFile) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                        if (!info.fileName.startsWith("sieve-")) TextButton({ onShareFile(info) }) { Text(if (isEn) "Share" else "Paylaş") }
                    }
                    HorizontalDivider()
                }
            }
            selectedFile?.let { info ->
                var page by remember(info) { androidx.compose.runtime.mutableIntStateOf(((info.byteCount - 1) / FieldTestLogger.PAGE_BYTES).toInt()) }
                val last = ((info.byteCount - 1) / FieldTestLogger.PAGE_BYTES).toInt()
                var preview by remember(info, page) { mutableStateOf("") }
                LaunchedEffect(info, page) {
                    preview = withContext(Dispatchers.IO) { FieldTestLogger.readPage(info.file, page) }
                }
                Text(info.dateLabel, style = MaterialTheme.typography.labelMedium)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically) {
                    TextButton({ page-- }, enabled = page > 0) { Text(if (isEn) "‹ Prev" else "‹ Önceki") }
                    Text("${page + 1} / ${last + 1}")
                    TextButton({ page++ }, enabled = page < last) { Text(if (isEn) "Next ›" else "Sonraki ›") }
                }
                val scroll = rememberScrollState()
                LaunchedEffect(info, page, preview) { scroll.scrollTo(if (page == last) Int.MAX_VALUE else 0) }
                Text(preview, Modifier.weight(0.6f).fillMaxWidth().verticalScroll(scroll),
                    fontSize = 12.sp, lineHeight = 16.sp, fontFamily = FontFamily.Monospace)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton({ confirm = true }, enabled = files.isNotEmpty()) { Text(if (isEn) "Clear" else "Temizle", color = SieveRed) }
                Button(onShareAllWhatsApp, enabled = files.any { !it.fileName.startsWith("sieve-") }) { Text(if (isEn) "Share report" else "Raporu paylaş") }
            }
        }
    }
}

@Composable
fun OnboardingTourScreen(
    isBetaBuild: Boolean,
    isEn: Boolean = false,
    onFinish: () -> Unit,
) {
    data class TourSlide(
        val icon: ImageVector,
        val accent: Color,
        val title: String,
        val body: String,
        val extra: String? = null,
    )

    val slides = remember(isBetaBuild, isEn) {
        if (isEn) listOf(
            TourSlide(
                icon = Icons.Rounded.Shield,
                accent = BykyoGold,
                title = "Fast & Serverless",
                body = "No remote VPN server. Your traffic stays on your phone; encrypted DNS and DPI bypass only run for restricted sites.",
                extra = "Games and normal sites stay at full speed."
            ),
            TourSlide(
                icon = Icons.Rounded.School,
                accent = SievePurple,
                title = "Eduroam & GSBWiFi Ready",
                body = "Blocks ads locally on-device. Works smoothly on campus Eduroam and dorm GSBWiFi without breaking internet.",
                extra = "Captive portal login pages always remain accessible."
            ),
            TourSlide(
                icon = Icons.Rounded.Security,
                accent = SieveGreen,
                title = "Trusted Wi-Fi & Bank Shield",
                body = "Add your home or work Wi-Fi as trusted in Settings. Bank Security Mode turns on automatically on unknown Wi-Fi.",
                extra = "e-Gov apps always connect directly without interference."
            ),
            TourSlide(
                icon = Icons.Rounded.Tune,
                accent = SieveBlue,
                title = "You're in Control",
                body = "Add sites in Packs, exclude apps in Apps, test your line in Live. Don't forget to disable battery restriction.",
                extra = if (isBetaBuild)
                    "Beta test: Tap 'Mark Issue' if anything breaks, then 'Send to WhatsApp' at the end of the day."
                else null
            ),
        ) else listOf(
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
                extra = if (isBetaBuild)
                    "Beta test: Sorun olursa 'Sorun İşaretle'ye bas, gün bitince 'WhatsApp'a Gönder' ile at."
                else null
            ),
        )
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
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    SieveKalkanLogo(modifier = Modifier.size(26.dp), active = false)
                    Spacer(Modifier.width(8.dp))
                    Text("Sieve", fontWeight = FontWeight.Bold, fontSize = 18.sp)
                    if (isBetaBuild) {
                        Spacer(Modifier.width(6.dp))
                        Surface(
                            color = SieveAmberDim,
                            shape = RoundedCornerShape(6.dp)
                        ) {
                            Text(
                                text = "BETA",
                                fontSize = 10.sp,
                                color = SieveAmber,
                                fontWeight = FontWeight.ExtraBold,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                            )
                        }
                    }
                }
                TextButton(onClick = onFinish) {
                    Text(if (isEn) "Skip" else "Atla", color = MaterialTheme.colorScheme.onSurfaceVariant)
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
                        color = if (isLast && isBetaBuild) SieveAmberDim else slide.accent.copy(alpha = 0.12f),
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(
                            1.dp,
                            (if (isLast && isBetaBuild) SieveAmber else slide.accent).copy(alpha = 0.35f)
                        ),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = slide.extra,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = if (isLast && isBetaBuild) SieveAmber else MaterialTheme.colorScheme.onSurface,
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
                            Text(if (isEn) "Back" else "Geri")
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
                            text = when {
                                isLast && isEn -> "Start"
                                isLast -> "Başla"
                                isEn -> "Next"
                                else -> "Devam"
                            },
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
