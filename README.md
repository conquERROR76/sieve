<p align="center">
  <img src="docs/images/sieve-hero.jpg" alt="Sieve NetTools — Gürültüyü süz, İnterneti özgürleştir." width="100%" />
</p>

<h1 align="center">Sieve NetTools</h1>

<p align="center">
  <strong>Gürültüyü süz, İnterneti özgürleştir.</strong><br />
  <em>Filter the noise, free the internet.</em>
</p>

<p align="center">
  Windows ve Android için ortak Rust çekirdekli, sürücüsüz, anti-cheat dostu yerel DPI &amp; DNS geçidi, Reklam Engelleyici, Sanal LAN Oyun Odası ve Mobil Ağ Araçları.
</p>

<p align="center">
  <a href="https://github.com/conquERROR76/sieve/releases/latest/download/SieveSetup-v1.1.exe">
    <img src="https://img.shields.io/badge/Windows%20%C4%B0%C3%A7in%20%C4%B0ndir-v1.1%20EXE-facc15?style=for-the-badge&logo=windows&logoColor=black" alt="Windows İçin İndir" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/releases/download/android-v1.1.1-beta/Sieve-Android-v1.1.1-fieldtest-beta.apk">
    <img src="https://img.shields.io/badge/Android%20%C4%B0%C3%A7in%20%C4%B0ndir-v1.1.1%20Beta%20APK-22c55e?style=for-the-badge&logo=android&logoColor=white" alt="Android İçin İndir (Beta APK)" />
  </a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Yaz%C4%B1l%C4%B1m-Rust%20%2B%20Win32%20%2B%20Kotlin-dea584?style=for-the-badge&logo=rust&logoColor=black" alt="Rust" />
  <img src="https://img.shields.io/badge/S%C3%BCr%C3%BCc%C3%BCs%C3%BCz%20%26%20Rootsuz-WinDivert%20Yok-22c55e?style=for-the-badge" alt="Sürücüsüz ve Rootsuz" />
  <img src="https://img.shields.io/badge/Lisans-MIT-3b82f6?style=for-the-badge" alt="MIT Lisans" />
  <a href="https://buymeacoffee.com/bykyo">
    <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Destek%20Ol-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black" alt="Buy Me a Coffee" />
  </a>
</p>

---

**Sieve NetTools bir VPN değildir.** Trafiğinizi başka bir sunucuya yönlendirmez, çekirdek sürücüsü (`WinDivert`) veya root yetkisi gerektirmez, oyun pingini bozmaz ve Windows çalışma zamanında `netsh.exe` / `powershell.exe` / `cmd.exe` / `sc.exe` gibi kabuk (shell) süreçleri **kesinlikle çalıştırmaz**. Tüm işlemler doğrudan cihazınızın kendi içinde, ortak açık kaynaklı Rust motoruyla gerçekleşir.

<p align="center">
  <img src="docs/images/sieve-features.jpg" alt="Sieve NetTools Ekosistemi — Windows Masaüstü ve Android Mobil Özellikleri" width="100%" />
</p>

## Sieve NetTools (Windows) Neler Vaat Ediyor?

- **Sıfır Kernel Sürücüsü & Anti-Cheat Dostu:** `WinDivert` veya ağ sürücüsü yüklemez. **Riot Vanguard, Easy Anti-Cheat, Faceit, Steam**, e-Devlet ve Türk bankaları sabit **Hariç Tutma Kalkanı** ile her zaman doğrudan bağlanır.
- **Gerçek Kurulumlu & Ultra Hafif Masaüstü Deneyimi:** `SieveSetup-v1.1.exe` ile tek seferde kurulur. Arka planda yalnızca hafif Rust (`tokio`) servisi ve native Win32 tepsi simgesi (~2–6 MB RAM) çalışır; kontrol paneli kapatıldığında WebView2 arayüzü bellekten **tamamen çıkar (0 MB UI RAM)**.
- **3 Katmanlı Hibrit Motor:**
  - **Akıllı Otomatik Mod (Fail-Open PAC + HTTP CONNECT/SOCKS5):** DPI reset/timeout algılandığı anda otomatik strateji yarışı devreye girer; listeye tek tek eklemeden SNI engelli web sitelerini açar.
  - **Güçlendirilmiş Yerel DNS (`:53` IPv4 + `[::1]:53` IPv6):** Wildcard (`*.site.com`), Firefox DoH canary koruması, sistem geneli şifreli **DoH / DoT** ve DNS zehirlenmesi algılama.
  - **9 Güvenli Sürücüsüz TLS Stratejisi + Çok Kayıtlı ML-KEM ClientHello:** `tlsrec`, `tlsrec_mid`, `tlsrec_hdr`, `tlsrec_pos0`, `tlsrec_ver`, `recfrag`, `multi`, `tlsrec_2byte`, `frag`. (`OOB` varsayılan olarak kapalıdır.)
- **Tek Tıkla Windows Hotspot Paylaşımı:** Bilgisayarınızın Mobil Etkin Noktasına bağlanan telefon, tablet ve konsolları QR kod, iOS `.mobileconfig` profili veya PAC ile sansürsüz internete çıkarır. Sıkı `/24` alt ağ ACL ve SSRF korumasıyla çalışır.
- **GSBWiFi (KYK Yurt Ağı) Desteği:** Yurt ağında portal parolanızı almadan en hızlı DNS sağlayıcısını ölçer, tarayıcı proxy ayarını tek tıkla kurar ve ağ değiştirince tek tıkla geri alır.
- **3 Saniyelik Hat Sağlık Taraması & Eksik CDN Yakalayıcı:** Hattınızdaki DNS müdahalesini, en hızlı DoH sunucusunu ve yarım açılan sitelerin eksik CDN alt domainlerini bulup tek tıkla çözer.
- **Tek Tık Reklam Engelleyici (Bu PC + Hotspot Cihazları):** 100+ reklam ve izleyici ağını DNS + Proxy seviyesinde engeller; Hotspot'a bağlanan telefon, tablet ve TV'lerde de reklamları keser.
- **Sanal LAN & Oyun Odası (Hamachi / Radmin VPN Alternatifi):** Sıfır sanal ağ sürücüsü (TAP/TUN yok — anti-cheat güvenli), `ChaCha20-Poly1305` uçtan uca şifreli, otomatik UPnP port açma ve `sieve-lan://...` davet koduyla Minecraft, Terraria, Valheim, CS2, Factorio gibi oyunlarda arkadaşlarınla anında LAN odası kur.
- **Discord Güncelleme Köprüsü & 5 Aşamalı Discord Tanısı:** Kök sertifika (MITM) kurmadan `Checking for updates` takılmasını TLS 1.3 + DPI bypass köprüsüyle çözer; DNS, Web/API, Gateway, CDN ve Güncelleyiciyi aşama aşama test eder.
- **Tünel / Eduroam Modu (BYO):** Harici `.exe` olmadan saf Rust ile `vless://` (TLS TCP/WS), `https://`, `socks5://` ve `http://` tünel desteği + tek tıkla kopyalanabilir qBittorrent SOCKS5 rehberi.
- **Yenilenen Arayüz & Kalkan Elek Logosu:** Çerçevesiz özel üst çubuk, 2×2 hızlı kontrol ızgarası, 4 renk teması, minimal tepsi kartı ve otomatik imzalı GitHub güncelleme kontrolü.
- **Sıfır Telemetri, Sıfır Sertifika Müdahalesi:** TLS trafiğinin şifresi **asla çözülmez (MITM / Root CA yüklenmez)**. Bilgisayarınızdan dışarıya hiçbir kullanım istatistiği veya log gönderilmez.

---

## Sieve NetTools Mobile (Android v1.1.1 Beta)

Sieve NetTools artık **Android 8.0 ve üzeri** cihazlarda da çalışır. Masaüstü sürümüyle **aynı Rust çekirdeğini** (`crates/sieve-core` + `crates/sieve-android`) paylaşır; root gerektirmez, trafiğinizi uzak bir VPN sunucusuna göndermez ve tüm DPI / şifreli DNS işlemlerini telefonunuzun içinde yapar.

<p align="center">
  <a href="https://github.com/conquERROR76/sieve/releases/download/android-v1.1.1-beta/Sieve-Android-v1.1.1-fieldtest-beta.apk">
    <img src="https://img.shields.io/badge/APK%20%C4%B0ndir-Sieve%20Android%20v1.1.1%20Beta-22c55e?style=for-the-badge&logo=android&logoColor=white" alt="Sieve Android v1.1.1 Beta APK İndir" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/releases/tag/android-v1.1.1-beta">
    <img src="https://img.shields.io/badge/S%C3%BCr%C3%BCm%20Notlar%C4%B1-android--v1.1.1--beta-18181b?style=for-the-badge&logo=github&logoColor=white" alt="Android Beta Sürüm Notları" />
  </a>
</p>

<p align="center">
  <img src="docs/images/mobile-showcase.jpg" alt="Sieve NetTools Mobile — Ana Sayfa, Site Paketleri ve Ağ Araçları" width="100%" />
</p>

### Mobil Sürüm Öne Çıkan Özellikler

- **Sunucusuz & Rootsuz Yerel Tünel (`IPv4 + IPv6`):** Android `VpnService` üzerinden yalnızca cihaz içinde çalışan Dual-Stack tünel. Uzak sunucu yoktur; normal siteler ve oyunlar ek gecikme yaşamaz.
- **Ortak Rust DPI Motoru:** 9 güvenli TLS stratejisi, çok kayıtlı ML-KEM ClientHello desteği, QUIC koruması (TCP:443 zorunlu) ve Akıllı Otomatik mod.
- **DNS Reklam Engelleyici & Site Paketleri:** Tek tıkla reklam/izleyici engelleme, özel izin/engel listesi ve Discord, Roblox, MediaFire, GoFile gibi hazır paketler.
- **Banka & e-Devlet Kalkanı (Uygulama Bazlı Hariç Tutma):** Türk bankaları, e-Devlet ve seçtiğiniz oyunlar sıfır gecikmeyle Sieve tüneli dışında kalır; isteğe bağlı ters mod (*Sadece Seçililer*) desteklenir.
- **KYK / GSBWiFi & Ağ Geçiş Koruması:** Wi-Fi ve mobil veri (4.5G/5G) geçişlerinde kopmasız profil değişimi ve yurt ağı modu.
- **Hızlı Erişim:** Hızlı Ayarlar Kutucuğu (Quick Settings Tile), Ana Ekran Widget'ı ve Hotspot LAN Proxy + QR paylaşımı.

### Uygulama İçi Yeni Ağ Araçları (v1.1.1 Beta)

<p align="center">
  <img src="docs/images/mobile-nettools.jpg" alt="Sieve NetTools Mobile — 27 DNS Hız Testi, Özel DNS, Hız Testi ve Terimler Sözlüğü" width="100%" />
</p>

- **27 DNS Hız Testi & Tek Tıkla Özel DNS (DoT):** Cloudflare, Google, Quad9, AdGuard, NextDNS, Mullvad ve daha fazlası dahil **27 DNS profilini** TLS üzerinden yarıştırır. En hızlı sağlayıcının resmi Android Özel DNS (`one.one.one.one`, `dns.google` vb.) adresini tek tıkla kopyalar ve doğrudan Android **Ağ ve İnternet → Özel/Gizli DNS** ayar ekranını açar *(Android 9+)*.
- **Yerel DNS Sızıntı Testi:** Standart (6 sorgu) ve Geniş (36 sorgu) modlarıyla dışarıdan görünen DNS çözümleyicilerini uygulama içinde test eder.
- **Uygulama İçi İnternet Hız Testi:** Ayrı tarayıcı penceresi açmadan **Ookla Speedtest**, **FAST.com** ve **Cloudflare Speed Test** araçlarını doğrudan uygulama içinde çalıştırır.
- **Tek Tıkla Aranabilir Terimler Sözlüğü (TR / EN):** Ana ekranın sağ üst köşesinden erişilebilen sözlük ile *DPI, SNI, DoH, DoT, ClientHello, QUIC, Captive Portal* gibi tüm teknik terimlerin sade açıklamalarını anında görün.
- **Gizlilik Maskeli Günlük Beta Kayıtları:** Tarih, saat, kurulum günü ve cihaz modeliyle düzenlenmiş günlük tanılama arşivi (`25.12.2026-10.16-1.gün-CihazModeli`). Alan adları ve kişisel bilgiler otomatik maskelenir; dilerseniz tek tıkla rapor paylaşabilirsiniz.

> **Android Beta Kurulum & Doğrulama:**
> - Sadece [Sieve-Android-v1.1.1-fieldtest-beta.apk](https://github.com/conquERROR76/sieve/releases/download/android-v1.1.1-beta/Sieve-Android-v1.1.1-fieldtest-beta.apk) dosyasını indirip kurmanız yeterlidir (`v1.1.0 Beta` kullanıcıları kaldırmadan üzerine güncelleyebilir).
> - **SHA-256:** `17f00a5b00c690fc06adc805bc04913dbe3b0561b0d63fbe08ea53c8d43e1101`
> - Kaynak kodları ve derleme adımları için [android/README.md](android/README.md) sayfasına bakabilirsiniz.

---

## Windows Masaüstü Uygulaması Nasıl Kullanılır?

### 1. Ana Sayfa — Tek Tıkla Bağlan & Sağlık Taraması
Uygulamayı açtıktan sonra **Bağlan** butonuna basmanız yeterlidir. Arka plan servisi hazırlanır, hattınıza uygun DoH ve DPI stratejisi seçilir. Dilerseniz **Şimdi Tara** ile 3 saniyede hattınızı test edebilir veya **GSBWiFi'yi kur** çubuğuyla KYK yurt ağı profilini etkinleştirebilirsiniz.

<p align="center">
  <img src="docs/images/screen-home.png" alt="Sieve Ana Sayfa ve Sağlık Taraması" width="96%" />
</p>

### 2. Siteler, Hazır Paketler & Eksik CDN Yakalayıcı
Discord, Roblox, Instagram, MediaFire, GoFile gibi hazır paketleri tek anahtarla açıp kapatabilir, kendi domainlerinizi wildcard desteğiyle ekleyebilirsiniz. Bir site yarım veya görselsiz açılıyorsa **Son 30 sn DNS Akışını Tara** butonu eksik CDN adreslerini otomatik yakalayıp tek tıkla eklemenizi sağlar.

<p align="center">
  <img src="docs/images/screen-sites.png" alt="Sieve Siteler ve Eksik CDN Yakalayıcı" width="96%" />
</p>

### 3. Windows Hotspot Paylaşımı (Telefon & Tablet İçin)
**Hotspot Paylaşım** sekmesindeki anahtarı açtığınızda Sieve:
1. Kapalıysa önce **Sieve korumasını otomatik başlatır**,
2. Yerel paylaşım geçidini ve güvenlik kurallarını hazırlar,
3. **Windows Mobil Etkin Nokta (Hotspot)** ayar penceresini otomatik açar.

Ardından telefonunuzla ekrandaki **QR kodu** okutarak iOS profilini veya Android PAC/Proxy ayarını saniyeler içinde uygulayabilirsiniz.

<p align="center">
  <img src="docs/images/screen-hotspot.png" alt="Sieve Windows Hotspot Paylaşımı ve QR Kurulum" width="96%" />
</p>

### 4. Sanal LAN & Oyun Odası (Hamachi / Radmin Alternatifi)
Sanal ağ sürücüsü kurmadan (Vanguard/EAC güvenli) tek tıkla şifreli oyun odası kurabilir, UPnP ile portu otomatik açıp oluşan `sieve-lan://...` davet kodunu arkadaşlarınla paylaşabilirsin.

<p align="center">
  <img src="docs/images/screen-lan.png" alt="Sieve Sanal LAN Oyun Odası" width="96%" />
</p>

### 5. DNS, Anti-Cheat Kalkanı & Tam Şeffaf Canlı Akış
Şifreli DNS (DoH/DoT) sağlayıcınızı seçip ping testi yapabilir, Anti-Cheat / Banka hariç tutma kalkanını ve `.exe` bazlı hariç tutma listesini yönetebilir, canlı akıştan hangi siteye hangi stratejinin uygulandığını şeffaf biçimde izleyebilirsiniz.

<p align="center">
  <img src="docs/images/screen-dns.png" alt="Sieve DNS, Anti-Cheat Kalkanı ve Canlı Akış" width="96%" />
</p>

---

## GSBWiFi (KYK Yurt Ağı) ile Kullanım

1. Yurt ağına bağlanın ve ana sayfada **GSBWiFi’yi kur** seçeneğine basın. Giriş istenirse **GSB girişi** ile resmi portalı açıp oturum açtıktan sonra **Tekrar dene** deyin (Sieve portal parolanızı asla almaz).
2. Sieve üç sağlayıcıya üçer DNS sorgusu gönderip yanıt sayısı ve ortanca gecikmeye göre en iyisini seçer. Akıllı Otomatik, Dengeli, DoT yedeği ve Windows otomatik proxy ayarı etkinleşir; diğer uygulamaların DNS ayarı korunur.
3. İsteğe bağlı **Hızı ölç** (~4 MB) ile doğrudan ve Sieve üzerinden kısa HTTPS indirme hızını karşılaştırabilirsiniz.
4. Başka bir ağa geçtiğinizde **Geri al** butonu önceki ayarlarınızı eksiksiz geri yükler.

---

## Güvenlik Şeffaflığı & Bağımsız Virüs Taramaları

Sieve, antivirüs yanlış alarmlarını (false positive) en aza indirmek için sıfır child shell süreci, packer/obfuscator kullanmama ve tam PE kimlik bilgileri ilkeleriyle derlenir. Kurulum dosyasının bütünlüğünü her sürümde yayınlanan `SHA256SUMS.txt` ile doğrulayabilirsiniz:

```powershell
Get-FileHash .\SieveSetup-v1.1.exe -Algorithm SHA256
```

| Tarama Platformu | Kapsam | Durum |
| :--- | :--- | :--- |
| **VirusTotal** | 62 antivirüs motoru | **60 / 62 Temiz** *(Bitdefender, Microsoft Defender, Kaspersky, ESET, CrowdStrike, Malwarebytes, SentinelOne temiz; 2 küçük ML motoru imzasız Inno Setup uyarısı)* |
| **MetaDefender Cloud (OPSWAT)** | 21 kurumsal tarama motoru | **20 / 21 Motor Temiz** *(Bitdefender, ESET, Avira, SentinelOne, Sophos, Trellix, OPSWAT AI temiz)* |
| **SignPath Foundation Kod İmzalama** | Dijital sertifika | *Açık kaynak başvuru aşamasında — onay sonrası tüm ikililer ve kurulum dosyası imzalı yayınlanacak* |
| **Microsoft Defender (WDSI)** | Resmi Microsoft incelemesi | *SignPath imzalı sürüm ile gönderim yapılacaktır* |

Kod imzalama (SignPath Foundation) ve antivirüs şeffaflık mimarimizin teknik ayrıntıları için [docs/SIGNPATH.md](docs/SIGNPATH.md) ve [NASIL-CALISIR.md](NASIL-CALISIR.md) belgelerine göz atabilirsiniz.

---

## Açık Kaynak Uygulamalara Körü Körü Güvenmeyin: Yapay Zeka ile Kendi Denetiminizi Yapın!

Bir yazılımın **"açık kaynak"** olması, tek başına güvenli olduğu anlamına gelmez. Çünkü kullanıcıların büyük çoğunluğu kodu indirip okumaz; kötü niyetli bir geliştirici bunu bildiği için kodun arasına gizli bir veri toplayıcı veya arka kapı saklayabilir.

**Biz kimsenin bize körü körüne güvenmesini istemiyoruz.** Yazılım bilginiz olmasa bile, günümüzdeki yapay zeka araçlarıyla (ChatGPT, Claude, Gemini vb.) bu projenin — veya internette bulduğunuz herhangi bir açık kaynak aracın — gerçekten temiz olup olmadığını **5 dakikada kendiniz denetleyebilirsiniz:**

### Adım 1: Kaynak Kodu İndirin
Bu GitHub sayfasının sağ üstündeki yeşil **`<> Code`** butonuna tıklayıp **`Download ZIP`** seçeneğiyle tüm kaynak kodu bilgisayarınıza indirin ve klasöre çıkarın.

### Adım 2: Kodu Bir Yapay Zekaya Yükleyin
Kullandığınız yapay zeka aracına (ChatGPT, Claude, Gemini, Cursor, Antigravity vb.) indirdiğiniz ZIP dosyasını veya özellikle şu klasörlerdeki kaynak dosyalarını yükleyin:
- `crates/sieve-core/src/` (tüm ağ, DNS, proxy ve Windows ayar kodları)
- `crates/sieve-service/src/` (arka plan Windows servisi)
- `crates/sieve-ui/src/` ve `crates/sieve-ui/ui/index.html` (arayüz ve köprü komutları)
- `.github/workflows/build-release.yml` (yayınlanan `.exe` dosyalarının nasıl derlendiği)

### Adım 3: Aşağıdaki Denetim İstemini (Prompt) Yapıştırın

```text
Bu açık kaynak Windows projesinin kaynak kodunu bir güvenlik denetçisi gibi incele.
Bana teknik olmayan, net ve dürüst bir dille şu 7 sorunun cevabını kanıtlarıyla (dosya adı ve satır belirterek) ver:

1. Veri sızdırma / Telemetri: Bilgisayarımdan herhangi bir kişisel veri, tarama geçmişi, şifre, dosya veya istatistik dışarıdaki bir sunucuya gönderiliyor mu?
2. Gizli sunucu / Arka kapı: Kodda şüpheli IP adresleri, bilinmeyen domainler, uzak kontrol (RAT/C2) veya gizli ağ bağlantıları var mı?
3. TLS / Şifre kırma (MITM): Windows'a kök sertifika (Root CA) yüklüyor mu veya HTTPS trafiğimin içeriğini çözüyor mu?
4. Gizli kabuk komutları: Arka planda gizlice powershell.exe, cmd.exe, netsh.exe veya harici zararlı komutlar çalıştırıyor mu?
5. Dosya ve sistem erişimi: Hangi klasörlere, kayıt defteri (Registry) anahtarlarına ve ağ ayarlarına dokunuyor? Kaldırıldığında bunları temizliyor mu?
6. Gizlenmiş (obfuscated) kod: Okunması bilerek zorlaştırılmış, şifrelenmiş veya şüpheli ikili (binary) veri var mı?
7. Genel sonuç: Bu kodu kendi kişisel bilgisayarıma kurmam güvenli mi? Riskli gördüğün tek bir satır bile varsa göster.
```

> **İpucu — İndirdiğiniz `.exe` gerçekten bu koddan mı üretildi?**
> GitHub Releases sayfasından indirdiğiniz `SieveSetup-v1.1.exe` dosyasının bu kaynak kodla birebir aynı olduğundan emin olmak için:
> - **Actions** sekmesinden ilgili sürümün derleme kaydını kontrol edebilir,
> - `SHA256SUMS.txt` dosyasındaki hash değerini `Get-FileHash` komutuyla karşılaştırabilir,
> - Veya aşağıda anlatıldığı gibi `cargo build --release --workspace` komutuyla **kendi bilgisayarınızda sıfırdan derleyebilirsiniz.**

---

## Kaynaktan Derleme ve Doğrulama

```powershell
cargo test --workspace
cargo build --release --workspace
.\target\release\sieve-service.exe --list-adapters
.\target\release\sieve-service.exe --ping-doh
.\target\release\sieve-service.exe --health-check
.\target\release\sieve-service.exe --test discord.com roblox.com www.mediafire.com gofile.io api.gofile.io
.\target\release\sieve-service.exe --self-test
.\target\release\sieve-ui.exe --version
.\installer\build-installer.ps1
```

## Acil Durum & Temiz Kaldırma

- Windows **Ayarlar → Uygulamalar** üzerinden Sieve'i kaldırdığınızda servis durdurulur; DNS, PAC ve güvenlik duvarı kuralları otomatik temizlenir.
- Acil kurtarma için Başlat Menüsü → **Sieve - Acil DNS Sıfırla** (`sieve-service.exe --restore-dns`) kısayolunu çalıştırabilirsiniz.

## Projeyi Destekle

Sieve tamamen ücretsiz ve açık kaynaklıdır. İşine yaradıysa bir kahve ısmarlayarak gelişimine destek olabilirsin:

<p>
  <a href="https://buymeacoffee.com/bykyo">
    <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-buymeacoffee.com%2Fbykyo-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black" alt="Buy Me a Coffee" />
  </a>
</p>

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Build & Signing Pipeline:** Official release binaries (`sieve-service.exe`, `sieve-ui.exe`, and `SieveSetup-v1.1.exe`) are built exclusively via GitHub Actions ([.github/workflows/build-release.yml](.github/workflows/build-release.yml)) directly from this public repository.
- **Roles:** Committers, Reviewers, and Approvers: [@conquERROR76](https://github.com/conquERROR76) (project maintainer).
- **Privacy Policy:** This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. No telemetry, analytics, or crash reports are collected. TLS traffic is never decrypted (no MITM / Root CA).

## Lisans

[MIT](LICENSE)
