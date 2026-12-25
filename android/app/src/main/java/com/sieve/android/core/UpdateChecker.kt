package com.sieve.android.core

import android.content.Context
import android.os.Build
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

enum class InstallSource(val label: String) {
    GOOGLE_PLAY("Google Play"),
    FDROID("F-Droid / IzzyOnDroid"),
    HUAWEI_APPGALLERY("Huawei AppGallery"),
    SAMSUNG_GALAXY_STORE("Samsung Galaxy Store"),
    GITHUB_OR_DIRECT("GitHub / Doğrudan APK"),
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

    fun currentVersionName(context: Context): String {
        return try {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            info.versionName ?: "1.1.0"
        } catch (_: Throwable) {
            "1.1.0"
        }
    }

    fun checkForUpdate(context: Context): UpdateCheckResult {
        val source = detectInstallSource(context)
        val current = currentVersionName(context)

        return when (source) {
            InstallSource.GOOGLE_PLAY -> UpdateCheckResult(
                source = source,
                currentVersion = current,
                latestVersion = current,
                hasUpdate = false,
                downloadUrl = PLAY_STORE_URL,
                message = "Uygulama Google Play üzerinden kurulmuş. Güncellemeler Google Play Store tarafından otomatik yönetilir."
            )
            InstallSource.HUAWEI_APPGALLERY -> UpdateCheckResult(
                source = source,
                currentVersion = current,
                latestVersion = current,
                hasUpdate = false,
                downloadUrl = "https://appgallery.huawei.com/",
                message = "Uygulama Huawei AppGallery üzerinden kurulmuş. Güncellemeler AppGallery tarafından yönetilir."
            )
            InstallSource.SAMSUNG_GALAXY_STORE -> UpdateCheckResult(
                source = source,
                currentVersion = current,
                latestVersion = current,
                hasUpdate = false,
                downloadUrl = "https://galaxystore.samsung.com/",
                message = "Uygulama Samsung Galaxy Store üzerinden kurulmuş. Güncellemeler Galaxy Store tarafından yönetilir."
            )
            InstallSource.FDROID -> checkFdroid(current)
            InstallSource.GITHUB_OR_DIRECT -> checkGithub(current)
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

    private fun checkGithub(current: String): UpdateCheckResult {
        val body = httpGet(GITHUB_API)
            ?: return UpdateCheckResult(
                source = InstallSource.GITHUB_OR_DIRECT,
                currentVersion = current,
                downloadUrl = GITHUB_RELEASES_URL,
                message = "GitHub sürüm bilgisine ulaşılamadı. İnternet bağlantını kontrol et veya Releases sayfasını aç."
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
                    message = "Henüz yayınlanmış bir GitHub sürümü bulunamadı."
                )
            } else {
                val newer = compareSemver(tag, current) > 0
                UpdateCheckResult(
                    source = InstallSource.GITHUB_OR_DIRECT,
                    currentVersion = current,
                    latestVersion = tag,
                    hasUpdate = newer,
                    downloadUrl = htmlUrl,
                    message = if (newer)
                        "Yeni sürüm hazır: v$tag (mevcut: v$current). GitHub Releases sayfasından indirebilirsin."
                    else
                        "Güncelsin! GitHub üzerindeki son sürüm: v$tag."
                )
            }
        } catch (_: Throwable) {
            UpdateCheckResult(
                source = InstallSource.GITHUB_OR_DIRECT,
                currentVersion = current,
                downloadUrl = GITHUB_RELEASES_URL,
                message = "GitHub sürüm yanıtı ayrıştırılamadı."
            )
        }
    }

    private fun checkFdroid(current: String): UpdateCheckResult {
        val body = httpGet(FDROID_API)
            ?: return UpdateCheckResult(
                source = InstallSource.FDROID,
                currentVersion = current,
                downloadUrl = FDROID_URL,
                message = "F-Droid sürüm bilgisine ulaşılamadı. F-Droid uygulamasından kontrol edebilirsin."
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
                    message = "F-Droid kaydı henüz bulunamadı."
                )
            } else {
                val newer = compareSemver(latestName, current) > 0
                UpdateCheckResult(
                    source = InstallSource.FDROID,
                    currentVersion = current,
                    latestVersion = latestName,
                    hasUpdate = newer,
                    downloadUrl = FDROID_URL,
                    message = if (newer)
                        "F-Droid'de yeni sürüm var: v$latestName (mevcut: v$current)."
                    else
                        "Güncelsin! F-Droid üzerindeki son sürüm: v$latestName."
                )
            }
        } catch (_: Throwable) {
            UpdateCheckResult(
                source = InstallSource.FDROID,
                currentVersion = current,
                downloadUrl = FDROID_URL,
                message = "F-Droid sürüm yanıtı okunamadı."
            )
        }
    }

    private fun httpGet(urlStr: String): String? {
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
                connectTimeout = 5000
                readTimeout = 5000
                requestMethod = "GET"
                setRequestProperty("Accept", "application/json")
                setRequestProperty("User-Agent", "Sieve-Android")
            }
            if (conn.responseCode in 200..299) {
                conn.inputStream.bufferedReader().use { it.readText() }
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
