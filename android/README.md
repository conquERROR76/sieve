# Sieve Android

> **Gürültüyü süz, İnterneti özgürleştir.** · *Filter the noise, free the internet.*

[Android v1.1.1 Beta APK ve SHA-256](https://github.com/conquERROR76/sieve/releases/tag/android-v1.1.1-beta)

Android 8.0 ve üzeri desteklenir. Özel DNS ayarı Android 9 ve üzeri gerektirir.
Beta paket adı `com.sieve.android.beta`. Bu test paketi geliştirme sertifikasıyla imzalanmıştır.

## Windows üzerinde derleme

Android SDK 37, Android NDK, Rust ve rustup gerekir. Android Studio ile SDK yolunu yapılandırın.
Depo kökünden PowerShell ile önce dört mimarinin yerel kitaplıklarını, ardından APK'yı oluşturun.

```powershell
.\scripts\build-android-rust.ps1
Set-Location android
.\gradlew.bat :app:testDebugUnitTest :app:lintFieldTest :app:assembleFieldTest
```

Çıktı `app/build/outputs/apk/fieldTest/app-fieldTest.apk` konumundadır.
Yerel debug anahtarınız farklıysa derlediğiniz APK yayımlanan betanın üzerine kurulamaz.

## Gizlilik

Beta tanılama günlükleri cihazda tutulur ve otomatik silinmez. Cihaz modeli, olay saatleri, bağlantı türleri ve sayaçlar paylaşılacak raporda yer alabilir. Günlük paylaşmadan önce içeriğini kontrol edin.

Ağ testleri Sieve tüneli dışındaki bağlantıyı ölçer. DNS sızıntı testi bash.ws ile iletişim kurar. DNS hız testi listelenen sağlayıcılara sabit alan adı sorguları gönderir. İnternet hız testinde seçilen site IP adresinizi görür ve yüksek miktarda veri kullanabilir.
