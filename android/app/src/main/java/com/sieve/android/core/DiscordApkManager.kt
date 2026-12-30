package com.sieve.android.core

import android.app.*
import android.content.*
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.os.Build
import android.widget.Toast
import com.sieve.android.MainActivity
import com.sieve.android.R
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.net.URL
import java.security.MessageDigest
import java.util.zip.ZipFile
import javax.net.ssl.HttpsURLConnection

object DiscordApkManager {
    const val PAGE = "https://www.apkmirror.com/apk/discord-inc/discord-chat-for-gamers/"
    private const val PACKAGE = "com.discord"
    // https://discord.com/.well-known/assetlinks.json — com.discord
    private val officialSigners = setOf(
        "3C39D23CF9367849A5C699395647FE0E5BFEA5A1F1F40D8C717DDC70F8BFA113",
        "9903CAADD39CB40B6A3ECB33C42CB885651DC4A8EAAE27CC66569DE86BDDFC62"
    )
    private const val MAX = 512L * 1024 * 1024
    private val flags get() = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES
        else @Suppress("DEPRECATION") PackageManager.GET_SIGNATURES

    data class Installed(val name: String, val code: Long)
    private fun info(context: Context) = try {
        context.packageManager.getPackageInfo(PACKAGE, flags)
    } catch (_: PackageManager.NameNotFoundException) { null }

    @Suppress("DEPRECATION")
    private fun PackageInfo.code() = if (Build.VERSION.SDK_INT >= 28) longVersionCode else versionCode.toLong()
    fun installed(context: Context) = info(context)?.let { Installed(it.versionName.orEmpty(), it.code()) }

    internal fun stableVersion(value: String): String? {
        if (Regex("alpha|beta|canary|preview|ptb", RegexOption.IGNORE_CASE).containsMatchIn(value)) return null
        return Regex("""\b\d{2,4}\.\d{1,4}(?:\.\d{1,4})?\b""").find(value)?.value
    }

    fun newer(latest: String?, installed: Installed?) = latest != null && installed != null &&
        UpdateChecker.compareSemver(latest, stableVersion(installed.name) ?: installed.name) > 0

    private fun <T> fetch(address: String, block: (HttpsURLConnection) -> T): T {
        var url = URL(address)
        repeat(6) {
            require(url.protocol == "https")
            val conn = url.openConnection() as HttpsURLConnection
            try {
                conn.connectTimeout = 6000
                conn.readTimeout = 15000
                conn.instanceFollowRedirects = false
                conn.setRequestProperty("User-Agent", "Sieve-Android/1.1")
                when (conn.responseCode) {
                    in 300..399 -> url = URL(url, requireNotNull(conn.getHeaderField("Location")))
                    200 -> return block(conn)
                    else -> error("HTTP ${conn.responseCode}")
                }
            } finally { conn.disconnect() }
        }
        error("Redirect limit")
    }

    private fun metadata(url: String) = runCatching {
        fetch(url) { conn ->
            conn.inputStream.bufferedReader().use { reader ->
                val buffer = CharArray(8192)
                buildString {
                    while (length < 2_000_000) {
                        val n = reader.read(buffer)
                        if (n < 0) break
                        append(buffer, 0, n)
                    }
                }
            }
        }
    }.getOrNull().orEmpty()

    fun latest(): String? {
        val rss = metadata("${PAGE}feed/")
        val pure = metadata("https://apkpure.net/discord-talk-chat-hang-out/com.discord")
        return parseLatest(rss, pure)
    }

    internal fun parseLatest(rss: String, pure: String): String? {
        val mirror = Regex("(?is)<title[^>]*>(.*?)</title>").findAll(rss)
            .map { it.groupValues[1] }.filter { it.contains("Discord", true) }
            .mapNotNull(::stableVersion).toList()
        val versions = Regex("""(?i)"(?:softwareVersion|versionName)"\s*:\s*"([^"]+)"""")
            .findAll(pure).mapNotNull { stableVersion(it.groupValues[1]) }
        return (mirror + versions).maxWithOrNull(UpdateChecker::compareSemver)
    }

    fun notifyUpdate(context: Context, lang: AppLang): Boolean {
        val installed = installed(context) ?: return true
        val latest = latest() ?: return false
        val prefs = context.getSharedPreferences("discord", Context.MODE_PRIVATE)
        if (!newer(latest, installed) || prefs.getString("notified", null) == latest) return true
        val manager = context.getSystemService(NotificationManager::class.java) ?: return true
        if (!manager.areNotificationsEnabled()) return true
        manager.createNotificationChannel(NotificationChannel("discord", "Discord", NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(context, 47, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        manager.notify(4731, Notification.Builder(context, "discord")
            .setSmallIcon(R.drawable.ic_sieve_tile).setContentTitle("Discord $latest")
            .setContentText(lang.pick("Güncelleme hazır", "Update available", "يتوفر تحديث", "Доступно обновление"))
            .setContentIntent(open).setAutoCancel(true).build())
        prefs.edit().putString("notified", latest).apply()
        return true
    }

    internal fun notifyConfirm(context: Context, action: Intent) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        val lang = SieveStrings.resolveLang(SievePrefs.load(context).language)
        manager.createNotificationChannel(NotificationChannel("discord", "Discord", NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(context, 48, action,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        manager.notify(4732, Notification.Builder(context, "discord")
            .setSmallIcon(R.drawable.ic_sieve_tile).setContentTitle("Discord")
            .setContentText(lang.pick("İndir ve kur", "Download and install", "تنزيل وتثبيت", "Скачать и установить"))
            .setContentIntent(open).setAutoCancel(true).build())
    }

    @Suppress("DEPRECATION")
    private fun signer(info: PackageInfo): String? {
        val cert = if (Build.VERSION.SDK_INT >= 28) info.signingInfo?.apkContentsSigners else info.signatures
        return cert?.singleOrNull()?.let { signature ->
            MessageDigest.getInstance("SHA-256").digest(signature.toByteArray()).joinToString("") { "%02X".format(it) }
        }
    }

    private fun copy(input: InputStream, output: OutputStream, limit: Long, progress: (Long) -> Unit = {}): Long {
        val buffer = ByteArray(65536)
        var total = 0L
        while (true) {
            val n = input.read(buffer)
            if (n < 0) return total
            total += n
            require(total <= limit)
            output.write(buffer, 0, n)
            progress(total)
        }
    }

    class Untrusted : Exception()

    fun install(context: Context, latest: String?, progress: (Float) -> Unit) {
        val archive = File(context.cacheDir, "discord-package.apk")
        val base = File(context.cacheDir, "discord-base.apk")
        synchronized(this) {
            try {
                install(context, latest, archive, base, progress)
            } finally {
                // The installer session keeps its own copy; these can take several hundred MB.
                archive.delete()
                base.delete()
            }
        }
    }

    private fun install(context: Context, latest: String?, archive: File, base: File, progress: (Float) -> Unit) {
        val abi = Build.SUPPORTED_ABIS.first()
        val downloaded = listOf("XAPK", "APK").any { type ->
            runCatching {
                fetch("https://d.apkpure.com/b/$type/com.discord?version=latest&arch=$abi") { conn ->
                    val length = conn.contentLengthLong
                    var reported = 0L
                    require(length <= MAX)
                    conn.inputStream.use { input ->
                        archive.outputStream().use { output ->
                            copy(input, output, MAX) {
                                val now = android.os.SystemClock.elapsedRealtime()
                                if (now - reported >= 100L) {
                                    reported = now
                                    progress(if (length > 0) (it.toFloat() / length).coerceIn(0f, 1f) else -1f)
                                }
                            }
                        }
                    }
                    ZipFile(archive).use { it.size() > 0 }
                }
            }.getOrDefault(false)
        }
        check(downloaded)
        ZipFile(archive).use { zip ->
            val single = zip.getEntry("AndroidManifest.xml") != null
            val apks = if (single) emptyList() else zip.entries().asSequence()
                .filter { !it.isDirectory && it.name.endsWith(".apk", true) }.take(129).toList()
            require(apks.size <= 128)
            val main = if (single) archive else {
                val entry = apks.single { it.name.substringAfterLast('/') in setOf("base.apk", "com.discord.apk", "base-master.apk") }
                zip.getInputStream(entry).use { input -> base.outputStream().use { copy(input, it, MAX) } }
                base
            }
            val pm = context.packageManager
            val candidate = pm.getPackageArchiveInfo(main.absolutePath, flags) ?: throw Untrusted()
            val current = info(context)
            val digest = signer(candidate) ?: throw Untrusted()
            if (candidate.packageName != PACKAGE || digest !in officialSigners) throw Untrusted()
            require(current == null || candidate.code() > current.code())
            val version = requireNotNull(stableVersion(candidate.versionName.orEmpty()))
            require(latest == null || UpdateChecker.compareSemver(version, latest) >= 0)
            val supported = Build.SUPPORTED_ABIS.map { it.replace('-', '_') }
            val abiNames = listOf("arm64_v8a", "armeabi_v7a", "x86_64", "x86", "armeabi")
            fun splitAbi(name: String) = abiNames.firstOrNull { name.replace('-', '_').endsWith(".$it.apk") ||
                name.endsWith("-$it.apk") }
            val variants = apks.mapNotNull { splitAbi(it.name) }
            val selected = supported.firstOrNull { it in variants }
            require(variants.isEmpty() || selected != null)
            if (single) {
                val native = zip.entries().asSequence().map { it.name }.filter { it.startsWith("lib/") && it.endsWith(".so") }
                    .map { it.split('/')[1] }.toSet()
                require(native.isEmpty() || Build.SUPPORTED_ABIS.any { it in native })
            }
            val installer = pm.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(PACKAGE)
            val id = installer.createSession(params)
            try {
                installer.openSession(id).use { session ->
                    var remaining = MAX
                    fun stage(index: Int, input: InputStream) {
                        input.use {
                            session.openWrite("part$index.apk", 0, -1).use { output ->
                                remaining -= copy(input, output, remaining)
                                session.fsync(output)
                            }
                        }
                    }
                    if (single) stage(0, main.inputStream())
                    else apks.filter { splitAbi(it.name)?.let { arch -> arch == selected } ?: true }
                        .forEachIndexed { i, entry -> stage(i, zip.getInputStream(entry)) }
                    val flags = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
                    val callback = PendingIntent.getBroadcast(context, id, Intent(context, DiscordInstallReceiver::class.java), flags)
                    session.commit(callback.intentSender)
                }
            } catch (e: Exception) {
                installer.abandonSession(id)
                throw e
            }
        }
    }
}

class DiscordInstallReceiver : BroadcastReceiver() {
    @Suppress("DEPRECATION")
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val action = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
                action.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                // Android drops activity starts from the background without an error, so a
                // notification keeps the confirmation reachable.
                val foreground = ActivityManager.RunningAppProcessInfo().also(ActivityManager::getMyMemoryState)
                    .importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
                val opened = foreground && runCatching { context.startActivity(action) }.isSuccess
                if (!opened) runCatching { DiscordApkManager.notifyConfirm(context, action) }
            }
            PackageInstaller.STATUS_SUCCESS -> Toast.makeText(context, "Discord ✓", Toast.LENGTH_LONG).show()
            else -> Toast.makeText(context, intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
                ?: "Discord ✕", Toast.LENGTH_LONG).show()
        }
    }
}
