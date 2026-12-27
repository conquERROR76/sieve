package com.sieve.android.core

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.edit
import androidx.core.net.toUri
import com.sieve.android.R
import org.json.JSONObject
import java.net.URL
import javax.net.ssl.HttpsURLConnection

enum class InstallSource(
    val labelTr: String,
    val labelEn: String,
    val labelAr: String,
    val labelRu: String,
) {
    GOOGLE_PLAY("Google Play", "Google Play", "Google Play", "Google Play"),
    FDROID("F-Droid / IzzyOnDroid", "F-Droid / IzzyOnDroid", "F-Droid / IzzyOnDroid", "F-Droid / IzzyOnDroid"),
    HUAWEI_APPGALLERY("Huawei AppGallery", "Huawei AppGallery", "Huawei AppGallery", "Huawei AppGallery"),
    SAMSUNG_GALAXY_STORE("Samsung Galaxy Store", "Samsung Galaxy Store", "Samsung Galaxy Store", "Samsung Galaxy Store"),
    GITHUB_OR_DIRECT("GitHub / Doğrudan APK", "GitHub / Direct APK", "GitHub / APK مباشر", "GitHub / Прямой APK");

    val label: String get() = labelTr
    fun label(lang: AppLang): String = lang.pick(labelTr, labelEn, labelAr, labelRu)
    fun label(isEn: Boolean): String = if (isEn) labelEn else labelTr
}

data class UpdateCheckResult(
    val source: InstallSource,
    val currentVersion: String,
    val latestVersion: String? = null,
    val hasUpdate: Boolean = false,
    val downloadUrl: String? = null,
    val message: String,
)

object UpdateChecker {
    private const val GITHUB_REPO = "conquERROR76/sieve"
    private const val GITHUB_API = "https://api.github.com/repos/$GITHUB_REPO/releases/latest"
    private const val GITHUB_REPO_PREFIX = "https://github.com/$GITHUB_REPO/"
    private const val GITHUB_RELEASES_URL = "https://github.com/$GITHUB_REPO/releases"
    private const val FDROID_API = "https://f-droid.org/api/v1/packages/com.sieve.android"
    private const val FDROID_URL = "https://f-droid.org/packages/com.sieve.android/"
    private const val PLAY_STORE_URL = "https://play.google.com/store/apps/details?id=com.sieve.android"

    private const val PREF_UPDATE = "sieve_update_prefs"
    private const val KEY_LAST_CHECK_MS = "last_check_ms"
    private const val KEY_LAST_NOTIFIED_VER = "last_notified_ver"
    private const val CHECK_INTERVAL_MS = 6L * 60L * 60L * 1000L // 6 hours
    private const val MAX_RESPONSE_BYTES = 512 * 1024 // 512 KB safety cap

    const val UPDATE_CHANNEL_ID = "sieve_update_channel"
    private const val UPDATE_NOTIFICATION_ID = 1003

    private val FDROID_INSTALLERS = setOf(
        "org.fdroid.fdroid",
        "org.fdroid.fdroid.privileged",
        "org.fdroid.basic",
        "com.looker.droidify",
        "com.machiav3lli.fdroid",
        "in.sunilpaulmathew.izzyondroid",
    )

    fun detectInstallSource(context: Context): InstallSource {
        val installer = try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                context.packageManager.getInstallSourceInfo(context.packageName).installingPackageName
            } else {
                @Suppress("DEPRECATION")
                context.packageManager.getInstallerPackageName(context.packageName)
            }
        } catch (_: Throwable) {
            null
        }?.lowercase()

        return when {
            installer == "com.android.vending" -> InstallSource.GOOGLE_PLAY
            installer == "com.huawei.appmarket" -> InstallSource.HUAWEI_APPGALLERY
            installer == "com.sec.android.app.samsungapps" -> InstallSource.SAMSUNG_GALAXY_STORE
            installer != null && FDROID_INSTALLERS.contains(installer) -> InstallSource.FDROID
            else -> InstallSource.GITHUB_OR_DIRECT
        }
    }

    /**
     * Returns the clean installed version name (strips internal build suffixes like "-fieldtest"
     * so an installed v1.1.2 build never falsely treats GitHub's v1.1.2 as a newer release!).
     */
    fun currentVersionName(context: Context): String {
        val raw = try {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            info.versionName ?: "1.0.0"
        } catch (_: Throwable) {
            "1.0.0"
        }
        return normalizeInstalledVersion(raw)
    }

    internal fun normalizeInstalledVersion(raw: String): String {
        return raw.trim()
            .removePrefix("v")
            .removePrefix("V")
            .removeSuffix("-fieldtest")
            .removeSuffix("-debug")
            .ifBlank { "1.0.0" }
    }

    fun checkForUpdate(context: Context, lang: AppLang = AppLang.TR): UpdateCheckResult {
        val source = detectInstallSource(context)
        val current = currentVersionName(context)

        return when (source) {
            InstallSource.GOOGLE_PLAY -> UpdateCheckResult(
                source = source,
                currentVersion = current,
                latestVersion = current,
                hasUpdate = false,
                downloadUrl = PLAY_STORE_URL,
                message = lang.pick(
                    "Uygulama Google Play üzerinden kurulmuş. Güncellemeler Google Play Store tarafından otomatik yönetilir.",
                    "Installed via Google Play. Updates are managed automatically by the Play Store.",
                    "تم التثبيت عبر Google Play. تتم إدارة التحديثات تلقائياً من متجر Play.",
                    "Установлено через Google Play. Обновления управляются автоматически через Play Store."
                )
            )
            InstallSource.HUAWEI_APPGALLERY -> UpdateCheckResult(
                source = source,
                currentVersion = current,
                latestVersion = current,
                hasUpdate = false,
                downloadUrl = "https://appgallery.huawei.com/",
                message = lang.pick(
                    "Uygulama Huawei AppGallery üzerinden kurulmuş. Güncellemeler AppGallery tarafından yönetilir.",
                    "Installed via Huawei AppGallery. Updates are managed by AppGallery.",
                    "تم التثبيت عبر Huawei AppGallery. تتم إدارة التحديثات من AppGallery.",
                    "Установлено через Huawei AppGallery. Обновления управляются через AppGallery."
                )
            )
            InstallSource.SAMSUNG_GALAXY_STORE -> UpdateCheckResult(
                source = source,
                currentVersion = current,
                latestVersion = current,
                hasUpdate = false,
                downloadUrl = "https://galaxystore.samsung.com/",
                message = lang.pick(
                    "Uygulama Samsung Galaxy Store üzerinden kurulmuş. Güncellemeler Galaxy Store tarafından yönetilir.",
                    "Installed via Samsung Galaxy Store. Updates are managed by Galaxy Store.",
                    "تم التثبيت عبر Samsung Galaxy Store. تتم إدارة التحديثات من Galaxy Store.",
                    "Установлено через Samsung Galaxy Store. Обновления управляются через Galaxy Store."
                )
            )
            InstallSource.FDROID -> checkFdroid(current, lang)
            InstallSource.GITHUB_OR_DIRECT -> checkGithub(current, lang)
        }
    }

    fun checkForUpdate(context: Context, isEn: Boolean): UpdateCheckResult =
        checkForUpdate(context, if (isEn) AppLang.EN else AppLang.TR)

    /**
     * Checks GitHub/F-Droid in the background (throttled to once every 6 hours unless [force] is true)
     * and shows a clickable update notification ONLY when latestVersion is strictly newer than the
     * installed version.
     */
    fun checkForUpdateAndNotifyIfNeeded(
        context: Context,
        lang: AppLang,
        force: Boolean = false,
    ): UpdateCheckResult? {
        val prefs = context.getSharedPreferences(PREF_UPDATE, Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        val lastCheck = prefs.getLong(KEY_LAST_CHECK_MS, 0L)
        if (!force && now - lastCheck < CHECK_INTERVAL_MS) {
            return null
        }
        prefs.edit { putLong(KEY_LAST_CHECK_MS, now) }

        val result = checkForUpdate(context, lang)
        val latest = result.latestVersion
        if (result.hasUpdate && !latest.isNullOrBlank() && compareSemver(latest, result.currentVersion) > 0) {
            val lastNotified = prefs.getString(KEY_LAST_NOTIFIED_VER, null)
            if (force || lastNotified != latest) {
                prefs.edit { putString(KEY_LAST_NOTIFIED_VER, latest) }
                showUpdateNotification(context, result, lang)
            }
        }
        return result
    }

    fun showUpdateNotification(context: Context, result: UpdateCheckResult, lang: AppLang) {
        val mgr = context.getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            UPDATE_CHANNEL_ID,
            lang.pick("Uygulama Güncellemeleri", "App Updates", "تحديثات التطبيق", "Обновления приложения"),
            NotificationManager.IMPORTANCE_DEFAULT
        ).apply {
            description = lang.pick(
                "GitHub'da yeni bir Sieve NetTools sürümü yayınlandığında bildirir.",
                "Notifies when a new Sieve NetTools release is published on GitHub.",
                "يُرسل إشعاراً عند نشر إصدار جديد من Sieve NetTools على GitHub.",
                "Уведомляет о выходе новой версии Sieve NetTools на GitHub."
            )
        }
        mgr.createNotificationChannel(channel)

        val safeUrl = sanitizeReleaseUrl(result.downloadUrl ?: GITHUB_RELEASES_URL)
        val openIntent = Intent(Intent.ACTION_VIEW, safeUrl.toUri()).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val pi = PendingIntent.getActivity(
            context,
            UPDATE_NOTIFICATION_ID,
            openIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        val ver = result.latestVersion ?: ""
        val title = lang.pick(
            "Sieve Güncellemesi Hazır (v$ver)",
            "Sieve Update Available (v$ver)",
            "يتوفر تحديث Sieve (v$ver)",
            "Доступно обновление Sieve (v$ver)"
        )
        val body = lang.pick(
            "GitHub'da yeni sürüm (v$ver) yayınlandı. İndirmek için dokun.",
            "A new version (v$ver) is available on GitHub. Tap to open Releases.",
            "تم نشر إصدار جديد (v$ver) على GitHub. اضغط للتنزيل.",
            "На GitHub вышла новая версия (v$ver). Нажмите, чтобы открыть релизы."
        )

        val notif = NotificationCompat.Builder(context, UPDATE_CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_sieve_tile)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setAutoCancel(true)
            .setContentIntent(pi)
            .build()

        try {
            mgr.notify(UPDATE_NOTIFICATION_ID, notif)
        } catch (_: SecurityException) {
        }
    }

    internal fun sanitizeReleaseUrl(raw: String): String {
        val trimmed = raw.trim()
        return if (trimmed.startsWith(GITHUB_REPO_PREFIX, ignoreCase = false) &&
            !trimmed.any { it.isWhitespace() || it.code < 0x20 }
        ) {
            trimmed
        } else {
            GITHUB_RELEASES_URL
        }
    }

    private fun checkGithub(current: String, lang: AppLang): UpdateCheckResult {
        val body = httpGet(GITHUB_API)
            ?: return UpdateCheckResult(
                source = InstallSource.GITHUB_OR_DIRECT,
                currentVersion = current,
                downloadUrl = GITHUB_RELEASES_URL,
                message = lang.pick(
                    "GitHub sürüm bilgisine ulaşılamadı. İnternet bağlantını kontrol et veya Releases sayfasını aç.",
                    "Could not reach GitHub release info. Check your connection or open Releases.",
                    "تعذر الوصول إلى معلومات الإصدار على GitHub. تحقق من الاتصال أو افتح صفحة الإصدارات.",
                    "Не удалось получить данные о релизе с GitHub. Проверьте подключение или откройте страницу релизов."
                )
            )
        return try {
            val o = JSONObject(body)
            val tag = o.optString("tag_name", "").trim().removePrefix("v").removePrefix("V")
            val htmlUrl = sanitizeReleaseUrl(o.optString("html_url", GITHUB_RELEASES_URL))
            if (tag.isBlank()) {
                UpdateCheckResult(
                    source = InstallSource.GITHUB_OR_DIRECT,
                    currentVersion = current,
                    downloadUrl = GITHUB_RELEASES_URL,
                    message = lang.pick(
                        "Henüz yayınlanmış bir GitHub sürümü bulunamadı.",
                        "No published GitHub release found yet.",
                        "لم يتم العثور على إصدار منشور على GitHub بعد.",
                        "Опубликованные релизы на GitHub пока не найдены."
                    )
                )
            } else {
                val newer = compareSemver(tag, current) > 0
                UpdateCheckResult(
                    source = InstallSource.GITHUB_OR_DIRECT,
                    currentVersion = current,
                    latestVersion = tag,
                    hasUpdate = newer,
                    downloadUrl = htmlUrl,
                    message = if (newer) lang.pick(
                        "Yeni sürüm hazır: v$tag (mevcut: v$current). GitHub Releases sayfasından indirebilirsin.",
                        "New version available: v$tag (current: v$current). Download from GitHub Releases.",
                        "يتوفر إصدار جديد: v$tag (الحالي: v$current). يمكنك تنزيله من GitHub Releases.",
                        "Доступна новая версия: v$tag (текущая: v$current). Скачайте на странице GitHub Releases."
                    ) else lang.pick(
                        "Güncelsin! GitHub üzerindeki son sürüm: v$tag.",
                        "You're up to date! Latest GitHub release: v$tag.",
                        "أنت على أحدث إصدار! آخر إصدار على GitHub: v$tag.",
                        "У вас актуальная версия! Последний релиз на GitHub: v$tag."
                    )
                )
            }
        } catch (_: Throwable) {
            UpdateCheckResult(
                source = InstallSource.GITHUB_OR_DIRECT,
                currentVersion = current,
                downloadUrl = GITHUB_RELEASES_URL,
                message = lang.pick(
                    "GitHub sürüm yanıtı ayrıştırılamadı.",
                    "Could not parse GitHub release response.",
                    "تعذر تحليل استجابة إصدار GitHub.",
                    "Не удалось обработать ответ GitHub о релизе."
                )
            )
        }
    }

    private fun checkFdroid(current: String, lang: AppLang): UpdateCheckResult {
        val body = httpGet(FDROID_API)
            ?: return UpdateCheckResult(
                source = InstallSource.FDROID,
                currentVersion = current,
                downloadUrl = FDROID_URL,
                message = lang.pick(
                    "F-Droid sürüm bilgisine ulaşılamadı. F-Droid uygulamasından kontrol edebilirsin.",
                    "Could not reach F-Droid version info. You can check inside the F-Droid app.",
                    "تعذر الوصول إلى معلومات F-Droid. يمكنك التحقق من داخل تطبيق F-Droid.",
                    "Не удалось получить данные с F-Droid. Проверьте обновления в приложении F-Droid."
                )
            )
        return try {
            val o = JSONObject(body)
            val packages = o.optJSONArray("packages")
            var latestName = ""
            if (packages != null && packages.length() > 0) {
                latestName = packages.getJSONObject(0).optString("versionName", "").trim()
            }
            if (latestName.isBlank()) {
                UpdateCheckResult(
                    source = InstallSource.FDROID,
                    currentVersion = current,
                    downloadUrl = FDROID_URL,
                    message = lang.pick(
                        "F-Droid kaydı henüz bulunamadı.",
                        "F-Droid entry not found yet.",
                        "لم يتم العثور على سجل F-Droid بعد.",
                        "Запись в F-Droid пока не найдена."
                    )
                )
            } else {
                val newer = compareSemver(latestName, current) > 0
                UpdateCheckResult(
                    source = InstallSource.FDROID,
                    currentVersion = current,
                    latestVersion = latestName,
                    hasUpdate = newer,
                    downloadUrl = FDROID_URL,
                    message = if (newer) lang.pick(
                        "F-Droid'de yeni sürüm var: v$latestName (mevcut: v$current).",
                        "New version on F-Droid: v$latestName (current: v$current).",
                        "يتوفر إصدار جديد على F-Droid: v$latestName (الحالي: v$current).",
                        "В F-Droid доступна новая версия: v$latestName (текущая: v$current)."
                    ) else lang.pick(
                        "Güncelsin! F-Droid üzerindeki son sürüm: v$latestName.",
                        "You're up to date! Latest F-Droid version: v$latestName.",
                        "أنت على أحدث إصدار! آخر إصدار على F-Droid: v$latestName.",
                        "У вас актуальная версия! Последняя версия в F-Droid: v$latestName."
                    )
                )
            }
        } catch (_: Throwable) {
            UpdateCheckResult(
                source = InstallSource.FDROID,
                currentVersion = current,
                downloadUrl = FDROID_URL,
                message = lang.pick(
                    "F-Droid sürüm yanıtı okunamadı.",
                    "Could not read F-Droid version response.",
                    "تعذرت قراءة استجابة F-Droid.",
                    "Не удалось прочитать ответ F-Droid."
                )
            )
        }
    }

    private fun httpGet(urlStr: String): String? {
        var conn: HttpsURLConnection? = null
        return try {
            val url = URL(urlStr)
            if (!url.protocol.equals("https", ignoreCase = true)) return null
            conn = (url.openConnection() as HttpsURLConnection).apply {
                connectTimeout = 5000
                readTimeout = 5000
                instanceFollowRedirects = false
                useCaches = false
                requestMethod = "GET"
                setRequestProperty("Accept", "application/json")
                setRequestProperty("User-Agent", "Sieve-Android")
            }
            if (conn.responseCode in 200..299) {
                conn.inputStream.bufferedReader().use { reader ->
                    val buf = CharArray(2048)
                    buildString {
                        while (true) {
                            val n = reader.read(buf)
                            if (n < 0) break
                            if (length + n > MAX_RESPONSE_BYTES) return null
                            append(buf, 0, n)
                        }
                    }
                }
            } else {
                null
            }
        } catch (_: Throwable) {
            null
        } finally {
            conn?.disconnect()
        }
    }

    internal fun compareSemver(a: String, b: String): Int {
        val (coreA, preA) = splitSemver(a)
        val (coreB, preB) = splitSemver(b)
        val maxCore = maxOf(coreA.size, coreB.size)
        for (i in 0 until maxCore) {
            val va = coreA.getOrElse(i) { 0 }
            val vb = coreB.getOrElse(i) { 0 }
            if (va != vb) return va.compareTo(vb)
        }
        // Per SemVer 2.0: a pre-release version has lower precedence than a normal version
        if (preA.isEmpty() && preB.isEmpty()) return 0
        if (preA.isEmpty()) return 1
        if (preB.isEmpty()) return -1

        val maxPre = maxOf(preA.size, preB.size)
        for (i in 0 until maxPre) {
            val ida = preA.getOrNull(i) ?: return -1
            val idb = preB.getOrNull(i) ?: return 1
            if (ida == idb) continue
            val na = ida.toIntOrNull()
            val nb = idb.toIntOrNull()
            return when {
                na != null && nb != null -> na.compareTo(nb)
                na != null -> -1
                nb != null -> 1
                else -> ida.compareTo(idb)
            }
        }
        return 0
    }

    private fun splitSemver(raw: String): Pair<List<Int>, List<String>> {
        val noBuild = raw.trim().removePrefix("v").removePrefix("V").substringBefore('+')
        val dash = noBuild.indexOf('-')
        val coreStr = if (dash >= 0) noBuild.substring(0, dash) else noBuild
        val preStr = if (dash >= 0) noBuild.substring(dash + 1) else ""
        val core = coreStr.split('.').map { it.toIntOrNull() ?: 0 }
        val pre = if (preStr.isEmpty()) emptyList() else preStr.split('.').filter { it.isNotEmpty() }
        return core to pre
    }
}
