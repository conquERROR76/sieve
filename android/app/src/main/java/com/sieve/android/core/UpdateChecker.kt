package com.sieve.android.core

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.FileProvider
import androidx.core.content.edit
import com.sieve.android.BuildConfig
import com.sieve.android.MainActivity
import com.sieve.android.R
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.URL
import java.security.MessageDigest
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
    val apkDownloadUrl: String? = null,
    val apkFileName: String? = null,
    val apkSizeBytes: Long = 0L,
    val apkSha256Url: String? = null,
    val message: String,
)

sealed class ApkDownloadResult {
    data class Success(val file: File) : ApkDownloadResult()
    data object Cancelled : ApkDownloadResult()
    data class Error(val message: String) : ApkDownloadResult()
}

object UpdateChecker {
    const val ACTION_OPEN_UPDATE = "com.sieve.android.ACTION_OPEN_UPDATE"
    private const val GITHUB_REPO = "conquERROR76/sieve"
    private const val GITHUB_API = "https://api.github.com/repos/$GITHUB_REPO/releases/latest"
    private const val GITHUB_REPO_PREFIX = "https://github.com/$GITHUB_REPO/"
    private const val GITHUB_RELEASES_URL = "https://github.com/$GITHUB_REPO/releases"
    private const val FDROID_API = "https://f-droid.org/api/v1/packages/com.sieve.android"
    private const val FDROID_URL = "https://f-droid.org/packages/com.sieve.android/"
    private val PLAY_STORE_URL: String
        get() = "https://play.google.com/store/apps/details?id=${BuildConfig.APPLICATION_ID}"

    private const val PREF_UPDATE = "sieve_update_prefs"
    private const val KEY_LAST_CHECK_MS = "last_check_ms"
    private const val KEY_LAST_NOTIFIED_VER = "last_notified_ver"
    private const val CHECK_INTERVAL_MS = 2L * 60L * 60L * 1000L
    private const val KEY_LAST_ERROR_MS = "last_error_ms"
    private const val RETRY_MS = 15L * 60L * 1000L
    private const val MAX_RESPONSE_BYTES = 512 * 1024 // 512 KB safety cap
    private const val MAX_APK_BYTES = 100L * 1024L * 1024L // 100 MB safety cap
    private const val MAX_REDIRECTS = 5

    private val ALLOWED_APK_HOSTS = setOf(
        "github.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com",
        "github-releases.githubusercontent.com",
    )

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
        if (BuildConfig.IS_PLAY_STORE) return InstallSource.GOOGLE_PLAY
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

    internal fun cooldownActive(now: Long, success: Long, error: Long): Boolean =
        if (error > 0 && error >= success) now - error in 0 until RETRY_MS
        else success > 0 && now - success in 0 until CHECK_INTERVAL_MS

    /**
     * Checks GitHub/F-Droid in the background (throttled to once every 2 hours unless [force] is true)
     * and shows a clickable update notification ONLY when latestVersion is strictly newer than the
     * installed version.
     */
    @Synchronized
    fun checkForUpdateAndNotifyIfNeeded(
        context: Context,
        lang: AppLang,
        force: Boolean = false,
    ): UpdateCheckResult? {
        val prefs = context.getSharedPreferences(PREF_UPDATE, Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        val lastCheck = prefs.getLong(KEY_LAST_CHECK_MS, 0L)
        val lastError = prefs.getLong(KEY_LAST_ERROR_MS, 0L)
        if (!force && cooldownActive(now, lastCheck, lastError)) return null

        val result = try {
            checkForUpdate(context, lang)
        } catch (e: Exception) {
            prefs.edit { putLong(KEY_LAST_ERROR_MS, now) }
            throw e
        }
        val latest = result.latestVersion
        prefs.edit {
            if (latest.isNullOrBlank()) putLong(KEY_LAST_ERROR_MS, now)
            else {
                putLong(KEY_LAST_CHECK_MS, now)
                remove(KEY_LAST_ERROR_MS)
            }
        }
        if (result.hasUpdate && !latest.isNullOrBlank() && compareSemver(latest, result.currentVersion) > 0) {
            val lastNotified = prefs.getString(KEY_LAST_NOTIFIED_VER, null)
            if (force || lastNotified != latest) {
                if (showUpdateNotification(context, result, lang)) {
                    prefs.edit { putString(KEY_LAST_NOTIFIED_VER, latest) }
                }
            }
        }
        return result
    }

    fun showUpdateNotification(context: Context, result: UpdateCheckResult, lang: AppLang): Boolean {
        val mgr = context.getSystemService(NotificationManager::class.java) ?: return false
        if (!mgr.areNotificationsEnabled()) return false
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

        val openIntent = Intent(context, MainActivity::class.java).apply {
            action = ACTION_OPEN_UPDATE
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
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
            lang.formatText("Sieve Update Available (v@0)", "$ver"),
            "يتوفر تحديث Sieve (v$ver)",
            "Доступно обновление Sieve (v$ver)"
        )
        val body = lang.pick(
            "Yeni sürüm (v$ver) yayınlandı. Uygulama içinden doğrudan indirip kurmak için dokun.",
            lang.formatText("A new version (v@0) is available. Tap to download and install directly in-app.", "$ver"),
            "تم نشر إصدار جديد (v$ver). اضغط للتنزيل والتثبيت مباشرة داخل التطبيق.",
            "Вышла новая версия (v$ver). Нажмите, чтобы скачать и установить прямо в приложении."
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

        return try {
            mgr.notify(UPDATE_NOTIFICATION_ID, notif)
            true
        } catch (_: SecurityException) {
            false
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

    internal fun isAllowedApkDownloadUrl(raw: String, isInitialRequest: Boolean = false): Boolean {
        val trimmed = raw.trim()
        if (trimmed.isEmpty() || trimmed.any { it.isWhitespace() || it.code < 0x20 }) return false
        return try {
            val url = URL(trimmed)
            if (!url.protocol.equals("https", ignoreCase = true)) return false
            if (url.userInfo != null || (url.port != -1 && url.port != 443)) return false
            if (url.path.split('/').any { it == ".." || it.equals("%2e%2e", ignoreCase = true) }) return false
            val host = url.host?.lowercase().orEmpty()
            if (isInitialRequest) {
                trimmed.startsWith("${GITHUB_REPO_PREFIX}releases/download/", ignoreCase = false)
            } else {
                ALLOWED_APK_HOSTS.contains(host)
            }
        } catch (_: Throwable) {
            false
        }
    }

    fun buildInstallApkIntent(context: Context, apkFile: File): Intent {
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apkFile
        )
        return Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }

    fun updatesDir(context: Context): File = File(context.cacheDir, "updates").apply { mkdirs() }

    fun downloadApkUpdate(
        context: Context,
        result: UpdateCheckResult,
        lang: AppLang,
        isCancelled: () -> Boolean,
        onProgress: (downloadedBytes: Long, totalBytes: Long) -> Unit,
    ): ApkDownloadResult {
        val apkUrl = result.apkDownloadUrl?.trim().orEmpty()
        if (!isAllowedApkDownloadUrl(apkUrl, isInitialRequest = true)) {
            return ApkDownloadResult.Error(
                lang.pick(
                    "Geçerli bir APK indirme bağlantısı bulunamadı.",
                    "No valid APK download link found.",
                    "لم يتم العثور على رابط تنزيل APK صالح.",
                    "Не найдена корректная ссылка на APK."
                )
            )
        }

        val updatesDir = updatesDir(context)
        val safeName = sanitizeApkFileName(
            result.apkFileName ?: "Sieve-NetTools-v${result.latestVersion ?: "update"}.apk"
        )
        // Own file per attempt: a cancelled download may still be blocked in read().
        updatesDir.listFiles()?.forEach { if (it.name.endsWith(".tmp")) it.delete() }
        val tmpFile = File(updatesDir, "$safeName.${System.nanoTime()}.tmp")
        val finalFile = File(updatesDir, safeName)

        var conn: HttpsURLConnection? = null
        try {
            conn = openHttpsWithRedirects(apkUrl, accept = "application/octet-stream")
                ?: return ApkDownloadResult.Error(
                    lang.pick(
                        "Sunucuya bağlanılamadı. İnternet bağlantını kontrol edip tekrar dene.",
                        "Could not connect to server. Check your connection and try again.",
                        "تعذر الاتصال بالخادم. تحقق من اتصالك وحاول مجدداً.",
                        "Не удалось подключиться к серверу. Проверьте сеть и повторите."
                    )
                )

            val contentLength = conn.contentLengthLong.takeIf { it > 0L } ?: result.apkSizeBytes
            if (contentLength > MAX_APK_BYTES) {
                return ApkDownloadResult.Error(
                    lang.pick(
                        "APK dosyası beklenen boyut sınırını aşıyor.",
                        "APK file exceeds expected size limit.",
                        "يتجاوز ملف APK حد الحجم المتوقع.",
                        "Файл APK превышает допустимый размер."
                    )
                )
            }

            val digest = MessageDigest.getInstance("SHA-256")
            var totalRead = 0L
            var lastReportedMs = 0L
            val header = ByteArray(4)
            var headerLen = 0

            conn.inputStream.use { input ->
                FileOutputStream(tmpFile).use { output ->
                    val buf = ByteArray(16 * 1024)
                    while (true) {
                        if (isCancelled()) {
                            runCatching { tmpFile.delete() }
                            return ApkDownloadResult.Cancelled
                        }
                        val n = input.read(buf)
                        if (n < 0) break
                        if (n == 0) continue
                        totalRead += n
                        if (totalRead > MAX_APK_BYTES) {
                            runCatching { tmpFile.delete() }
                            return ApkDownloadResult.Error(
                                lang.pick(
                                    "İndirme boyut sınırını aştı.",
                                    "Download exceeded size limit.",
                                    "تجاوز التنزيل حد الحجم المسموح.",
                                    "Загрузка превысила лимит размера."
                                )
                            )
                        }
                        if (headerLen < 4) {
                            val toCopy = minOf(4 - headerLen, n)
                            System.arraycopy(buf, 0, header, headerLen, toCopy)
                            headerLen += toCopy
                        }
                        output.write(buf, 0, n)
                        digest.update(buf, 0, n)

                        val now = System.currentTimeMillis()
                        if (now - lastReportedMs >= 100L || (contentLength > 0L && totalRead >= contentLength)) {
                            lastReportedMs = now
                            onProgress(totalRead, contentLength)
                        }
                    }
                    output.flush()
                }
            }

            // Verify ZIP/APK magic header (PK\x03\x04)
            val isValidZip = headerLen == 4 &&
                header[0] == 0x50.toByte() &&
                header[1] == 0x4B.toByte() &&
                header[2] == 0x03.toByte() &&
                header[3] == 0x04.toByte()
            if (!isValidZip || totalRead < 100_000L) {
                runCatching { tmpFile.delete() }
                return ApkDownloadResult.Error(
                    lang.pick(
                        "İndirilen dosya geçerli bir APK değil.",
                        "Downloaded file is not a valid APK.",
                        "الملف الذي تم تنزيله ليس ملف APK صالحاً.",
                        "Скачанный файл не является корректным APK."
                    )
                )
            }

            // Mandatory when the release publishes .apk.sha256: an unreadable checksum is a failure.
            val shaUrl = result.apkSha256Url
            if (!shaUrl.isNullOrBlank()) {
                val expectedSha = fetchExpectedSha256(shaUrl)
                run {
                    val actualSha = digest.digest().joinToString("") { "%02x".format(it) }
                    if (!actualSha.equals(expectedSha, ignoreCase = true)) {
                        runCatching { tmpFile.delete() }
                        return ApkDownloadResult.Error(
                            lang.pick(
                                "APK doğrulama (SHA-256) başarısız oldu. Tekrar deneyin.",
                                "APK integrity check (SHA-256) failed. Please try again.",
                                "فشل التحقق من سلامة APK (SHA-256). حاول مجدداً.",
                                "Проверка целостности APK (SHA-256) не пройдена. Повторите попытку."
                            )
                        )
                    }
                }
            }

            if (isCancelled()) {
                runCatching { tmpFile.delete() }
                return ApkDownloadResult.Cancelled
            }

            // Clean old cached APKs before moving the new one into place
            updatesDir.listFiles()?.forEach { f ->
                if (f != tmpFile && f.name.endsWith(".apk", ignoreCase = true)) {
                    runCatching { f.delete() }
                }
            }
            if (finalFile.exists()) finalFile.delete()
            if (!tmpFile.renameTo(finalFile)) {
                tmpFile.copyTo(finalFile, overwrite = true)
                runCatching { tmpFile.delete() }
            }

            onProgress(totalRead, if (contentLength > 0L) contentLength else totalRead)
            return ApkDownloadResult.Success(finalFile)
        } catch (_: Throwable) {
            runCatching { tmpFile.delete() }
            if (isCancelled()) return ApkDownloadResult.Cancelled
            return ApkDownloadResult.Error(
                lang.pick(
                    "Güncelleme indirilirken bağlantı kesildi. Tekrar dene.",
                    "Download interrupted. Please try again.",
                    "انقطع التنزيل. يرجى المحاولة مرة أخرى.",
                    "Загрузка прервана. Повторите попытку."
                )
            )
        } finally {
            conn?.disconnect()
        }
    }

    private fun sanitizeApkFileName(raw: String): String {
        val cleaned = raw.trim().replace(Regex("[^A-Za-z0-9._-]"), "_")
        val ensured = if (cleaned.endsWith(".apk", ignoreCase = true)) cleaned else "$cleaned.apk"
        return ensured.take(80).ifBlank { "Sieve-Update.apk" }
    }

    private fun fetchExpectedSha256(shaUrl: String): String? {
        var conn: HttpsURLConnection? = null
        return try {
            conn = openHttpsWithRedirects(shaUrl, accept = "text/plain") ?: return null
            val text = conn.inputStream.use { input ->
                val buf = ByteArray(1024)
                var len = 0
                while (len < buf.size) {
                    val n = input.read(buf, len, buf.size - len)
                    if (n < 0) break
                    len += n
                }
                String(buf, 0, len, Charsets.UTF_8)
            }
            val token = text.trim().split(Regex("\\s+")).firstOrNull().orEmpty()
            if (token.length == 64 && token.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) {
                token.lowercase()
            } else {
                null
            }
        } catch (_: Throwable) {
            null
        } finally {
            conn?.disconnect()
        }
    }

    private fun openHttpsWithRedirects(startUrl: String, accept: String): HttpsURLConnection? {
        var currentUrl = startUrl
        for (hop in 0..MAX_REDIRECTS) {
            if (!isAllowedApkDownloadUrl(currentUrl, isInitialRequest = hop == 0)) return null
            val url = URL(currentUrl)
            val conn = (url.openConnection() as HttpsURLConnection).apply {
                connectTimeout = 15_000
                readTimeout = 30_000
                instanceFollowRedirects = false
                useCaches = false
                requestMethod = "GET"
                setRequestProperty("Accept", accept)
                setRequestProperty("User-Agent", "Sieve-Android")
            }
            val code = conn.responseCode
            if (code in 200..299) {
                return conn
            }
            if (code in listOf(301, 302, 303, 307, 308)) {
                val loc = conn.getHeaderField("Location")?.trim()
                conn.disconnect()
                if (loc.isNullOrBlank()) return null
                currentUrl = URL(url, loc).toString()
                continue
            }
            conn.disconnect()
            return null
        }
        return null
    }

    internal fun releaseRedirectTag(location: String): String? =
        location.removePrefix("$GITHUB_RELEASES_URL/tag/").takeIf {
            it != location && it.matches(Regex("""[vV]?\d+(?:\.\d+){1,3}(?:[-+][a-zA-Z0-9.-]+)?"""))
        }

    private fun releaseRedirect(): String? = runCatching {
        val connection = URL("$GITHUB_RELEASES_URL/latest").openConnection() as HttpsURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.connectTimeout = 5000
            connection.readTimeout = 5000
            if (connection.responseCode !in 300..399) return null
            val location = connection.getHeaderField("Location") ?: return null
            val tag = releaseRedirectTag(location) ?: return null
            JSONObject().put("tag_name", tag).put("html_url", location).toString()
        } finally {
            connection.disconnect()
        }
    }.getOrNull()

    private fun checkGithub(current: String, lang: AppLang): UpdateCheckResult {
        val body = httpGet(GITHUB_API) ?: releaseRedirect()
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
        return parseGithubReleaseJson(body, current, lang)
    }

    internal fun parseGithubReleaseJson(body: String, current: String, lang: AppLang): UpdateCheckResult {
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
                val assets = o.optJSONArray("assets")
                var apkUrl: String? = null
                var apkName: String? = null
                var apkSize = 0L
                var apkShaUrl: String? = null
                if (assets != null) {
                    for (i in 0 until assets.length()) {
                        val item = assets.optJSONObject(i) ?: continue
                        val name = item.optString("name", "").trim()
                        val dl = item.optString("browser_download_url", "").trim()
                        if (name.endsWith(".apk", ignoreCase = true) &&
                            isAllowedApkDownloadUrl(dl, isInitialRequest = true)
                        ) {
                            if (apkUrl == null || name.contains("NetTools", ignoreCase = true)) {
                                apkUrl = dl
                                apkName = name
                                apkSize = item.optLong("size", 0L)
                            }
                        } else if (name.endsWith(".apk.sha256", ignoreCase = true) &&
                            isAllowedApkDownloadUrl(dl, isInitialRequest = true)
                        ) {
                            if (apkShaUrl == null || name.contains("NetTools", ignoreCase = true)) {
                                apkShaUrl = dl
                            }
                        }
                    }
                }
                val newer = compareSemver(tag, current) > 0
                UpdateCheckResult(
                    source = InstallSource.GITHUB_OR_DIRECT,
                    currentVersion = current,
                    latestVersion = tag,
                    hasUpdate = newer,
                    downloadUrl = htmlUrl,
                    apkDownloadUrl = apkUrl,
                    apkFileName = apkName,
                    apkSizeBytes = apkSize,
                    apkSha256Url = apkShaUrl,
                    message = if (newer) {
                        if (apkUrl != null) lang.pick(
                            "Yeni sürüm hazır: v$tag (mevcut: v$current). Güncelle butonuna basarak doğrudan uygulama içinden indirip kurabilirsin.",
                            lang.formatText("New version available: v@0 (current: v@1). Tap Update to download and install directly in-app.", "$tag", "$current"),
                            "يتوفر إصدار جديد: v$tag (الحالي: v$current). اضغط تحديث للتنزيل والتثبيت مباشرة داخل التطبيق.",
                            "Доступна новая версия: v$tag (текущая: v$current). Нажмите «Обновить» для скачивания и установки прямо в приложении."
                        ) else lang.pick(
                            "Yeni sürüm hazır: v$tag (mevcut: v$current). GitHub Releases sayfasından indirebilirsin.",
                            lang.formatText("New version available: v@0 (current: v@1). Download from GitHub Releases.", "$tag", "$current"),
                            "يتوفر إصدار جديد: v$tag (الحالي: v$current). يمكنك تنزيله من GitHub Releases.",
                            "Доступна новая версия: v$tag (текущая: v$current). Скачайте на странице GitHub Releases."
                        )
                    } else lang.pick(
                        "Güncelsin! GitHub üzerindeki son sürüm: v$tag.",
                        lang.formatText("You're up to date! Latest GitHub release: v@0.", "$tag"),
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
                        lang.formatText("New version on F-Droid: v@0 (current: v@1).", "$latestName", "$current"),
                        "يتوفر إصدار جديد على F-Droid: v$latestName (الحالي: v$current).",
                        "В F-Droid доступна новая версия: v$latestName (текущая: v$current)."
                    ) else lang.pick(
                        "Güncelsin! F-Droid üzerindeki son sürüm: v$latestName.",
                        lang.formatText("You're up to date! Latest F-Droid version: v@0.", "$latestName"),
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
