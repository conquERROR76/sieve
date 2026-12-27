# Sieve NetTools Android (v1.0.0)

> **Gürültüyü süz, İnterneti özgürleştir.** · *Filter the noise, free the internet.*

[Android v1.0.0 Kararlı APK ve SHA-256](https://github.com/conquERROR76/sieve/releases/tag/v1.0.0)

Android 8.0 ve üzeri desteklenir. Özel DNS ayarı Android 9 ve üzeri gerektirir.
Kararlı paket adı `com.sieve.android` (`v1.0.0`, `versionCode = 10`). Türkçe, İngilizce, Arapça (RTL) ve Rusça destekler.

## Windows üzerinde derleme

Android SDK 37, Android NDK, Rust ve rustup gerekir. Android Studio ile SDK yolunu yapılandırın.
Depo kökünden PowerShell ile önce dört mimarinin 16KB hizalı yerel kitaplıklarını, ardından APK'yı oluşturun.

```powershell
.\scripts\build-android-rust.ps1
Set-Location android
.\gradlew.bat :app:testDebugUnitTest :app:assembleRelease
```

Çıktı `app/build/outputs/apk/release/app-release-unsigned.apk` konumundadır (dağıtım öncesi `zipalign` + `apksigner` ile imzalanır).

## Gizlilik

Sieve NetTools Android sunucusuz çalışır ve hiçbir kullanım telemetrisi veya tarama geçmişi dışarıya göndermez.

Ağ testleri Sieve tüneli dışındaki bağlantıyı ölçer. DNS sızıntı testi `bash.ws` ile iletişim kurar. DNS hız testi listelenen 27 sağlayıcıya sabit alan adı sorguları gönderir. İnternet hız testinde seçilen site IP adresinizi görür ve yüksek miktarda veri kullanabilir.
