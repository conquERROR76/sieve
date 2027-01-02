<p align="center">
  <img src="docs/images/sieve-hero.jpg" alt="Sieve NetTools — Gürültüyü süz, İnterneti özgürleştir." width="100%" />
</p>

<h1 align="center">Sieve NetTools.</h1>

<p align="center">
  <strong>Gürültüyü süz, İnterneti özgürleştir.</strong><br />
  <em>Filter the noise, free the internet.</em>
</p>

<p align="center">
  <a href="https://github.com/conquERROR76/sieve/releases/tag/v1.2.1">
    <img src="https://img.shields.io/badge/Release-v1.2.1-FFDD00?style=for-the-badge&labelColor=0D0D0F" alt="Release v1.2.1" />
  </a>
  <img src="https://img.shields.io/badge/Theme-bykyo%20Brand-FFDD00?style=for-the-badge&labelColor=0D0D0F" alt="bykyo Brand Theme" />
  <img src="https://img.shields.io/badge/Languages-12%20(TR%20%7C%20EN%20%7C%20DE%20%7C%20ES%20%7C%20FR%20%7C%20ZH%20%7C%20HI%20%7C%20PT%20%7C%20SL%20%7C%20AR%20%7C%20RU)-18181D?style=for-the-badge&labelColor=0D0D0F" alt="12 Languages" />
  <img src="https://img.shields.io/badge/License-MIT-18181D?style=for-the-badge&labelColor=0D0D0F" alt="MIT License" />
</p>

<p align="center">
  <a href="https://github.com/conquERROR76/sieve/releases/latest/download/SieveSetup-v1.2.1.exe">
    <img src="https://img.shields.io/badge/Windows-v1.2.1%20EXE-FFDD00?style=for-the-badge&logo=windows&logoColor=FFDD00&labelColor=0D0D0F" alt="Windows v1.2.1 EXE" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/releases/latest/download/Sieve-NetTools-v1.2.1.apk">
    <img src="https://img.shields.io/badge/Android-v1.2.1%20APK-FFDD00?style=for-the-badge&logo=android&logoColor=FFDD00&labelColor=0D0D0F" alt="Android v1.2.1 APK" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/releases/latest/download/sieve-linux-v1.2.1-x86_64.tar.gz">
    <img src="https://img.shields.io/badge/Linux-v1.2.1%20x86__64-FFDD00?style=for-the-badge&logo=linux&logoColor=FFDD00&labelColor=0D0D0F" alt="Linux v1.2.1 x86_64" />
  </a>
  <img src="https://img.shields.io/badge/Stack-Rust%20%2B%20Win32%20%2B%20Kotlin%20%2B%20systemd-18181D?style=for-the-badge&logo=rust&logoColor=FFDD00&labelColor=0D0D0F" alt="Rust + Win32 + Kotlin + systemd" />
</p>

<p align="center">
  <a href="https://buymeacoffee.com/bykyo">
    <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-bykyo-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=0D0D0F&labelColor=0D0D0F" alt="Buy Me a Coffee" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/issues">
    <img src="https://img.shields.io/badge/GitHub-%C3%96neri%20%2F%20Feedback-18181D?style=for-the-badge&logo=github&logoColor=FFDD00&labelColor=0D0D0F" alt="GitHub Öneri ve Geri Bildirim" />
  </a>
</p>

<p align="center">
  <a href="#sieve-nettools-windows-v110">Windows</a> •
  <a href="#sieve-nettools-mobile-android-v110">Android</a> •
  <a href="#sieve-nettools-linux-v110">Linux</a> •
  <a href="#mimari">Mimari</a> •
  <a href="#gsbwifi-kyk-yurt-ağı-ile-kullanım">GSBWiFi</a> •
  <a href="#güvenlik-şeffaflığı--bağımsız-virüs-taramaları">Güvenlik</a> •
  <a href="#kaynaktan-derleme-ve-doğrulama">Derleme</a>
</p>

---

**Sieve NetTools bir VPN değildir.** Trafiğinizi başka bir sunucuya yönlendirmez, çekirdek sürücüsü (`WinDivert`) veya root yetkisi gerektirmez, oyun pingini bozmaz ve Windows çalışma zamanında `netsh.exe` / `powershell.exe` / `cmd.exe` / `sc.exe` gibi kabuk (shell) süreçleri **kesinlikle çalıştırmaz**. Tüm işlemler doğrudan cihazınızın kendi içinde, ortak açık kaynaklı Rust motoruyla gerçekleşir.

<p align="center">
  <img src="docs/images/sieve-features.jpg" alt="Sieve NetTools v1.0.0 Ekosistemi — Windows Masaüstü ve Android Mobil Özellikleri" width="100%" />
</p>

## Sieve NetTools (Windows v1.2.1)

- **Sıfır Kernel Sürücüsü & Anti-Cheat Dostu:** `WinDivert` veya ağ sürücüsü yüklemez. **Riot Vanguard, Easy Anti-Cheat, Faceit, Steam**, e-Devlet ve Türk bankaları sabit **Hariç Tutma Kalkanı** ile her zaman doğrudan bağlanır.
- **Gerçek Kurulumlu & Ultra Hafif Masaüstü Deneyimi:** `SieveSetup-v1.2.1.exe` ile tek seferde kurulur. Arka planda yalnızca hafif Rust (`tokio`) servisi ve native Win32 tepsi simgesi (~2–6 MB RAM) çalışır; kontrol paneli kapatıldığında WebView2 arayüzü bellekten **tamamen çıkar (0 MB UI RAM)**.
- **v1.1.0 Yeni Masaüstü & Altyapı Özellikleri:**
  - **Eduroam / Kampüs Oyun Modu (FortiGate DPI + DoT + UDP Tünel)** ve **Sosyal Medya Kriz Modu** tek tık anahtarları.
  - **Gizlilik Korumalı Tanı Arşivi + Sorun İşaretle:** Alan adları, IP ve sırlar maskelenmiş `.txt` tanı raporu oluşturma.
  - **Ayar Dışa / İçe Aktarma (Maskelenmiş JSON):** Tüm profil ve ayarları güvenle yedekleme / geri yükleme.
  - **Geliştirilmiş DPI & DoH Altyapısı:** Kablonet/TurkNet/TT video CDN'leri için son çare agresif DPI geri dönüşü, AdGuard DoH kesintisinde otomatik Cloudflare/Google yedeklemesi, 2 saatlik hızlı güncelleme kontrolü + rate-limit'siz yönlendirme yedeği + Windows tepsi balonu bildirimi.
  - **12 Dil Desteği:** Türkçe, İngilizce, Almanca, Slovence, İspanyolca, Çince, Portekizce, Brezilya Portekizcesi, Fransızca, Hintçe, Arapça (RTL) ve Rusça.
- **3 Katmanlı Hibrit Motor:**
  - **Akıllı Otomatik Mod (Fail-Open PAC + HTTP CONNECT/SOCKS5):** DPI reset/timeout algılandığı anda otomatik strateji yarışı devreye girer; listeye tek tek eklemeden SNI engelli web sitelerini açar.
  - **Güçlendirilmiş Yerel DNS (`:53` IPv4 + `[::1]:53` IPv6):** Wildcard (`*.site.com`), Firefox DoH canary koruması, sistem geneli şifreli **DoH / DoT**, Split-DNS (`.local`, `.lan` vb.) ve DNS zehirlenmesi algılama.
  - **9 Güvenli Sürücüsüz TLS Stratejisi + Çok Kayıtlı ML-KEM ClientHello:** `tlsrec`, `tlsrec_mid`, `tlsrec_hdr`, `tlsrec_pos0`, `tlsrec_ver`, `recfrag`, `multi`, `tlsrec_2byte`, `frag`. (`OOB` varsayılan olarak kapalıdır.)
- **27 DNS Hız Testi (DoT `:853`) & Yerel DNS Sızıntı Testi (`bash.ws`):** 27 DNS sağlayıcısını paralel yarıştırıp tek tıkla Sieve'e uygular; Standart (6) ve Geniş (24) DNS sızıntı testiyle dışarıdan görünen çözümleyicileri doğrular.
- **Halka Açık Wi-Fi Güvenlik Denetimi & Güvenilen SSID Listesi:** DNS Hijack + TLS MITM denetimi yapar, mevcut Wi-Fi ağını tek tıkla güvenilir listeye eklemenizi sağlar.
- **Reklam Engelleyici + İzin/Özel Engel Listesi:** 100+ reklam ve izleyici ağını bu PC ve Hotspot cihazlarında engeller; site bazlı beyaz liste (whitelist) ve özel engel listesi (custom blocklist) destekler.
- **7 Günlük Özet İstatistik Kartı & Aranabilir Terimler Sözlüğü:** Son 7 günün aşılan bağlantı ve engellenen reklam grafiği; üst çubuktan tek tıkla açılan **44 terimli, 4 dilli** (TR / EN / AR / RU) sözlük.
- **Tek Tıkla Windows Hotspot Paylaşımı:** Mobil Etkin Noktaya bağlanan telefon, tablet ve konsolları QR kod, iOS `.mobileconfig` profili veya PAC ile sansürsüz internete çıkarır.
- **Sanal LAN & Oyun Odası (Hamachi / Radmin Alternatifi):** Sıfır sanal ağ sürücüsü, `ChaCha20-Poly1305` uçtan uca şifreli, otomatik UPnP port açma ve `sieve-lan://...` davet kodu.
- **Discord Güncelleme Köprüsü & 5 Aşamalı Discord Tanısı:** MITM/Root CA kurmadan `Checking for updates` takılmasını TLS 1.3 + DPI bypass köprüsüyle çözer.
- **4 Dil Desteği (TR / EN / AR-RTL / RU) & bykyo Marka Teması:** Varsayılan Türkçe, eksiksiz İngilizce, sağdan sola (RTL) Arapça ve Rusça.

---

## Sieve NetTools Mobile (Android v1.2.1)

Sieve NetTools Mobile (**Android 8.0+**) masaüstüyle **aynı Rust çekirdeğini** (`crates/sieve-core` + `crates/sieve-android`) paylaşır; root gerektirmez, uzak VPN sunucusu kullanmaz. **v1.1.0** ile **Sanal LAN & Oyun Odası**, **Tek Tık Discord Erişim & Ses (UDP) Tanısı**, **Resmi İmza Doğrulamalı Discord APK İndirici & Güncelleme Uyarıcısı**, **WorkManager 2 Saatlik Hızlı Güncelleme Kontrolü**, **Eduroam Wi-Fi Simgesi & Kablonet/TurkNet DPI Altyapı Düzeltmeleri** ve **12 Dil Desteği** eklendi.

<p align="center">
  <a href="https://github.com/conquERROR76/sieve/releases/latest/download/Sieve-NetTools-v1.2.1.apk">
    <img src="https://img.shields.io/badge/APK%20%C4%B0ndir-Sieve%20Android%20v1.2.1-FFDD00?style=for-the-badge&logo=android&logoColor=0D0D0F&labelColor=0D0D0F" alt="Sieve Android v1.2.1 APK İndir" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/releases/tag/v1.2.1">
    <img src="https://img.shields.io/badge/S%C3%BCr%C3%BCm%20Notlar%C4%B1-v1.2.1-18181D?style=for-the-badge&logo=github&logoColor=FFDD00&labelColor=0D0D0F" alt="v1.2.1 Sürüm Notları" />
  </a>
</p>

<p align="center">
  <img src="docs/images/mobile-showcase.jpg" alt="Sieve NetTools Mobile v1.0.3 — Ana Sayfa, Site Paketleri ve Ağ Araçları" width="100%" />
</p>

### Mobil Sürüm Öne Çıkan Özellikler (v1.0.3)

- **Vodafone Mobil 4.5G/5G & Android 15 Kararlılık Düzeltmesi (v1.0.3):** Tüm giden TCP/UDP/DoH/DoT soketleri `VpnService.protect(fd)` ile korunur; IPv6-only/NAT64 operatörler için IPv6 DoH/DoT uç noktaları, yalnızca gerçek IPv6 olan ağlarda TUN IPv6 rotası, fiziksel ağ değişimi (`NET_CAPABILITY_NOT_VPN`) takibi ve son çare güvenli operatör DNS yedeklemesi eklendi.
- **e-Devlet & Kamu Erişim İyileştirmesi (v1.0.3):** Genişletilmiş kamu paket hariç tutma listesi, `turkiye.gov.tr` / `e-devlet.gov.tr` için reklam engel muafiyeti + yerel Türk DNS önceliği ve ML-KEM TLS ClientHello normalizasyonu + IPv4 fallback eklendi.
- **Eduroam / Kampüs Oyun Modu + VLESS/SOCKS5 UDP Tünel (v1.0.3):** Oyunları Sieve'e dahil edip kampüs FortiGate DPI + DNS engelini aşar; L4 UDP/port engelli üniversite ağlarında port-443 `vless://` (`CMD=0x02`) ve `socks5://` (`UDP ASSOCIATE`) üzerinden tam **TCP + UDP** oyun trafiği taşır.
- **`Download/SieveLog` Günlük Arşiv & Eski Günlerin Loglarını Gör (v1.0.3):** Gizlilik korumalı günlük tanı kayıtları otomatik olarak cihazın `Download/SieveLog` klasöründe gün gün (30 gün) saklanır; Canlı ve Ayarlar sekmelerindeki **Eski Günlerin Loglarını Gör** tuşuyla tüm günler doğrudan incelenebilir.
- **Uygulama İçi Doğrudan APK Güncelleme:** Ayarlar'dan **Güncelle** tuşuna basıldığında Chrome veya harici tarayıcıya aktarmaz; yeni sürüm APK'sını canlı ilerleme çubuğuyla doğrudan uygulama içinden indirir, bütünlüğünü (ZIP + SHA-256) doğrular ve kurulum ekranını otomatik açar.

- **Gizlilik Odaklı Detaylı Tanı Kayıtları (Ayarlar → En Altta):** Beta'daki sorun raporlama deneyimi çok daha gelişmiş ve tamamen mahrem olarak geri döndü. Alan adları, URL'ler, IP adresleri, Wi-Fi SSID'leri ve tüm sırlar asla kaydedilmez / otomatik maskelenir. İsteyen kullanıcı Ayarlar'ın en altından açıp kapatabilir, günlük kayıtları inceleyebilir, **Sorun İşaretle** ile anlık fotoğraf düşebilir ve raporunu **Paylaş**, **WhatsApp**, **Panoya Kopyala** veya **Dosyaya Kaydet (.txt)** seçenekleriyle dilediği yerde paylaşabilir.

- **Sunucusuz & Rootsuz Yerel Tünel (`IPv4 + IPv6`, 16KB Sayfa Hizalı):** Android `VpnService` üzerinden yalnızca cihaz içinde çalışan Dual-Stack tünel. Android 15 arka plan ağ koruması ve `setUnderlyingNetworks` ile 4.5G/5G ↔ Wi-Fi geçişlerinde kopmasız çalışır.
- **Sosyal Medya Kriz Modu (Tek Tık):** Tek anahtarla Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok ve Telegram bant daraltma/erişim koruması.
- **Eksik CDN Yakalayıcı & Öğrenilmiş Strateji Yönetimi:** Son 30 saniyelik DNS akışını tarayıp yarım açılan sitelerin eksik CDN alt domainlerini tek tıkla ekleyin; öğrenilmiş stratejileri domain bazlı veya toplu sıfırlayın.
- **Özel Domain Grupları (`always_relay`) & Split-DNS:** Kendi domain gruplarınızı oluşturup yalnızca seçili grupları BYO Tünel (`vless://`, `socks5://`) üzerinden geçirin; `.local`, `.lan`, `.home.arpa` yerel ağ adreslerini bozmadan çözün.
- **Ayar Dışa / İçe Aktarma (JSON Yedekleme):** Tüm ayarları sırlar maskelenmiş olarak JSON dosyasına yedekleyip tek tıkla geri yükleyin.
- **DNS Reklam Engelleyici (Whitelist + Özel Engel) & Halka Açık Wi-Fi / Banka Kalkanı:** DNS Hijack + TLS MITM denetimi, güvenilen Wi-Fi SSID listesi ve katı HTTPS koruması.
- **4 Dil Desteği:** Türkçe, İngilizce, Arapça (RTL) ve **Rusça (RU)** — 9 tema paleti, Quick Settings Tile, Ana Ekran Widget'ı ve Hotspot LAN Proxy + QR paylaşımı.

### Uygulama İçi Ağ Araçları (v1.0.0)

<p align="center">
  <img src="docs/images/mobile-nettools.jpg" alt="Sieve NetTools Mobile — 27 DNS Hız Testi, Özel DNS, Hız Testi ve 4 Dilli Terimler Sözlüğü" width="100%" />
</p>

- **27 DNS Hız Testi & Tek Tıkla Özel DNS (DoT):** 27 DNS profilini TLS üzerinden yarıştırır; tek tıkla Sieve'e uygular veya Android Özel DNS (`one.one.one.one`, `dns.google` vb.) ayarını açar.
- **Yerel DNS Sızıntı Testi & Uygulama İçi İnternet Hız Testi:** `bash.ws` ile DNS sızıntı doğrulaması; Ookla Speedtest, FAST.com ve Cloudflare Speed Test.
- **Aranabilir Terimler Sözlüğü (TR / EN / AR / RU):** Tüm DPI, SNI, DoH, DoT, QUIC, MITM, PAC kavramlarının 4 dilde sade açıklamaları.

> **Android v1.2.1 Kurulum & Doğrulama:**
> - [Sieve-NetTools-v1.2.1.apk](https://github.com/conquERROR76/sieve/releases/latest/download/Sieve-NetTools-v1.2.1.apk) (`com.sieve.android`, v1.2.1)
> - **SHA-256:** `134cbb2139d85eeb3a9a281d3f2576991057427d281b95725a148f3ea47a4ab6`
> - Kaynak kodları ve derleme adımları için [android/README.md](android/README.md) sayfasına bakabilirsiniz.

---

## Sieve NetTools Linux (v1.2.1)

Sieve artık **Ubuntu, Debian, Arch, Fedora ve SteamOS (Steam Deck)** üzerinde tek bir hafif Rust ikilisi (`sieve-linux`) olarak çalışır. Ağır masaüstü/WebKitGTK bağımlılığı taşımaz; yalnızca `127.0.0.1:18090` üzerinde çalışan modern **bykyo** web kontrol paneli, `systemd` servis desteği ve root gerektirmeyen yerel PAC/SOCKS5/HTTP CONNECT proxy modu sunar.

<p align="center">
  <a href="https://github.com/conquERROR76/sieve/releases/latest/download/sieve-linux-v1.2.1-x86_64.tar.gz">
    <img src="https://img.shields.io/badge/Linux%20%C4%B0ndir-sieve--linux%20v1.2.1%20x86__64-FFDD00?style=for-the-badge&logo=linux&logoColor=0D0D0F&labelColor=0D0D0F" alt="Sieve Linux v1.2.1 İndir" />
  </a>
</p>

```bash
tar -xzf sieve-linux-v1.2.1-x86_64.tar.gz
cd sieve-linux-v1.2.1-x86_64
./install.sh
# Kontrol Paneli: http://127.0.0.1:18090  |  PAC: http://127.0.0.1:18080/sieve.pac
```

- **SHA-256 (`sieve-linux-v1.2.1-x86_64.tar.gz`):** `111724850a8df9c9bad5c34a058d00ca69ac183e204bc86e18c4eabd86b9de9b`
- Ayrıntılı kurulum ve `systemd` komutları için [linux/README.md](linux/README.md) dosyasına bakın.

---

## Mimari

```mermaid
flowchart LR
    subgraph UI["Kullanıcı Arayüzü (12 Dil)"]
        WUI["Windows Win32 Tray + WebView2<br/>(sieve-ui)"]
        AUI["Android Jetpack Compose<br/>(VpnService + Tile + Widget)"]
        LUI["Linux 127.0.0.1 Web Paneli<br/>(sieve-linux + systemd)"]
    end

    subgraph IPC["Yerel Köprü"]
        PIPE["SDDL Named Pipe<br/>\\\\.\\pipe\\SieveControl"]
        JNI["16KB Hizalı Rust JNI<br/>(crates/sieve-android)"]
        REST["Yerel REST API<br/>(127.0.0.1:18090)"]
    end

    subgraph CORE["Ortak Rust Çekirdeği (crates/sieve-core)"]
        DNS["Yerel DNS + Split-DNS<br/>+ AdBlock (Whitelist/Blocklist)"]
        SNI["SNI / HTTP DPI Proxy<br/>(TLS Stratejileri + ML-KEM + Fallback)"]
        PAC["HTTP CONNECT / SOCKS5<br/>+ /sieve.pac + Hotspot"]
        DIAG["27 DoT · DNS Sızıntı · Discord UDP<br/>Wi-Fi MITM · Gizli Tanı Arşivi"]
        SHIELD["Hariç Tutma Kalkanı<br/>(Anti-Cheat · Banka · e-Devlet)"]
    end

    subgraph NET["Dış Ağ"]
        DOH["Şifreli DoH / DoT<br/>(Cloudflare · Google · AdGuard)"]
        BYO["Opsiyonel BYO Tünel<br/>(VLESS · SOCKS5 · HTTPS)"]
        DIRECT["Doğrudan İnternet<br/>(Sıfır Gecikme)"]
    end

    WUI --> PIPE --> CORE
    AUI --> JNI --> CORE
    LUI --> REST --> CORE
    DNS --> DOH
    SNI --> DIRECT
    PAC --> BYO
    SHIELD -.-> DIRECT
```

- **Arayüz Katmanı:** Windows'ta kapanınca 0 MB RAM kullanan WebView2 + native Win32 tepsi (`sieve-ui`); Android'de Jetpack Compose + `VpnService` (`com.sieve.android`); Linux'ta yalnızca `127.0.0.1` üzerinde çalışan hafif bykyo web paneli (`sieve-linux`).
- **Ortak Rust Çekirdeği (`sieve-core`):** Sürücüsüz 9 TLS DPI bypass stratejisi, çok kayıtlı ML-KEM ClientHello birleştirici, DoH/DoT istemcisi, AdBlock (izin/engel listeli), Split-DNS, Eksik CDN Yakalayıcı ve Wi-Fi MITM güvenlik denetimi.
- **Güvenlik & Hariç Tutma Kalkanı:** Anti-cheat, Türk bankaları ve e-Devlet trafiği her zaman doğrudan geçer; sıfır child shell süreci ve sıfır MITM/Root CA politikası uygulanır.

---

## Windows Masaüstü Uygulaması Nasıl Kullanılır?

### 1. Ana Sayfa — Tek Tıkla Bağlan, 7 Günlük İstatistik & Sağlık Taraması
Uygulamayı açtıktan sonra **Bağlan** butonuna basmanız yeterlidir. Arka plan servisi hazırlanır, hattınıza uygun DoH ve DPI stratejisi seçilir. Üst çubuktan **Terimler Sözlüğü** ve **4 dil seçici**ye, ana ekrandan **7 Günlük Özet İstatistik** ve **GSBWiFi** çubuğuna tek tıkla erişebilirsiniz.

<p align="center">
  <img src="docs/images/screen-home.png" alt="Sieve Ana Sayfa ve Sağlık Taraması" width="96%" />
</p>

### 2. Siteler, Hazır Paketler & Eksik CDN Yakalayıcı
Discord, Roblox, Instagram, MediaFire, GoFile gibi hazır paketleri tek anahtarla açıp kapatabilir, kendi domain gruplarınızı wildcard ve `always_relay` desteğiyle yönetebilirsiniz.

<p align="center">
  <img src="docs/images/screen-sites.png" alt="Sieve Siteler ve Eksik CDN Yakalayıcı" width="96%" />
</p>

### 3. Windows Hotspot Paylaşımı (Telefon & Tablet İçin)
**Hotspot Paylaşım** sekmesindeki anahtarı açtığınızda Sieve yerel paylaşım geçidini hazırlar ve ekrandaki **QR kod** ile iOS `.mobileconfig` veya Android PAC/Proxy kurulumunu saniyeler içinde tamamlar.

<p align="center">
  <img src="docs/images/screen-hotspot.png" alt="Sieve Windows Hotspot Paylaşımı ve QR Kurulum" width="96%" />
</p>

### 4. Sanal LAN & Oyun Odası (Hamachi / Radmin Alternatifi)
Sanal ağ sürücüsü kurmadan (Vanguard/EAC güvenli) tek tıkla `ChaCha20-Poly1305` şifreli oyun odası kurabilir, UPnP ile portu otomatik açıp `sieve-lan://...` davet kodunu paylaşabilirsiniz.

<p align="center">
  <img src="docs/images/screen-lan.png" alt="Sieve Sanal LAN Oyun Odası" width="96%" />
</p>

### 5. DNS, 27 DNS Hız Testi, DNS Sızıntı & Wi-Fi Güvenlik Denetimi
27 DNS sağlayıcısını ölçüp tek tıkla uygulayabilir, `bash.ws` ile DNS sızıntı testi ve halka açık Wi-Fi MITM/Hijack denetimi yapabilir, Anti-Cheat / Banka kalkanını ve canlı akışı şeffaf biçimde izleyebilirsiniz.

<p align="center">
  <img src="docs/images/screen-dns.png" alt="Sieve DNS, Anti-Cheat Kalkanı ve Canlı Akış" width="96%" />
</p>

---

## GSBWiFi (KYK Yurt Ağı) ile Kullanım

1. Yurt ağına bağlanın ve ana sayfada **GSBWiFi’yi kur** seçeneğine basın. Giriş istenirse **GSB girişi** ile resmi portalı açıp oturum açtıktan sonra **Tekrar dene** deyin (Sieve portal parolanızı asla almaz).
2. Sieve sağlayıcıları ölçüp en hızlısını seçer; Akıllı Otomatik, Dengeli, DoT yedeği ve Windows otomatik proxy ayarı etkinleşir.
3. İsteğe bağlı **Hızı ölç** (~4 MB) ile doğrudan ve Sieve üzerinden kısa HTTPS indirme hızını karşılaştırabilirsiniz.
4. Başka bir ağa geçtiğinizde **Geri al** butonu önceki ayarlarınızı eksiksiz geri yükler.

---

## Güvenlik Şeffaflığı & Bağımsız Virüs Taramaları

Sieve, antivirüs yanlış alarmlarını (false positive) en aza indirmek için sıfır child shell süreci, packer/obfuscator kullanmama ve tam PE kimlik bilgileri ilkeleriyle derlenir. Kurulum dosyasının bütünlüğünü her sürümde yayınlanan `SHA256SUMS.txt` ile doğrulayabilirsiniz:

```powershell
Get-FileHash .\SieveSetup-v1.2.1.exe -Algorithm SHA256
# dd5c260e119e1577f5ff39c228fa559b1e80306041b851976b33809168fabf91
```

| Tarama Platformu | Kapsam | Durum |
| :--- | :--- | :--- |
| **VirusTotal** | 62 antivirüs motoru | **60 / 62 Temiz** *(Bitdefender, Microsoft Defender, Kaspersky, ESET, CrowdStrike, Malwarebytes, SentinelOne temiz)* |
| **MetaDefender Cloud (OPSWAT)** | 21 kurumsal tarama motoru | **20 / 21 Motor Temiz** *(Bitdefender, ESET, Avira, SentinelOne, Sophos, Trellix, OPSWAT AI temiz)* |
| **SignPath Foundation Kod İmzalama** | Dijital sertifika | *Açık kaynak başvuru aşamasında — onay sonrası tüm ikililer ve kurulum dosyası imzalı yayınlanacak* |
| **Microsoft Defender (WDSI)** | Resmi Microsoft incelemesi | *SignPath imzalı sürüm ile gönderim yapılacaktır* |

Kod imzalama (SignPath Foundation) ve antivirüs şeffaflık mimarimizin teknik ayrıntıları için [docs/SIGNPATH.md](docs/SIGNPATH.md) ve [NASIL-CALISIR.md](NASIL-CALISIR.md) belgelerine göz atabilirsiniz.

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

## Projeyi Destekle & Geri Bildirim

Sieve tamamen ücretsiz ve açık kaynaklıdır. İşine yaradıysa bir kahve ısmarlayabilir veya GitHub Issues üzerinden öneri/hata bildirebilirsin:

<p>
  <a href="https://buymeacoffee.com/bykyo">
    <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-buymeacoffee.com%2Fbykyo-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=0D0D0F&labelColor=0D0D0F" alt="Buy Me a Coffee" />
  </a>
  <a href="https://github.com/conquERROR76/sieve/issues">
    <img src="https://img.shields.io/badge/GitHub-%C3%96neri%20%2F%20Geri%20Bildirim-18181D?style=for-the-badge&logo=github&logoColor=FFDD00&labelColor=0D0D0F" alt="GitHub Öneri ve Geri Bildirim" />
  </a>
</p>

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

---

## Marka ve Logo Hakları

Bu projenin kaynak kodu `MIT` lisansı kapsamındadır; ancak **`Sieve`** ve **`bykyo.`** marka adları, logoları, resmi uygulama ikonları ve banner görselleri bu açık kaynak lisansının **dışındadır** (tüm hakları saklıdır — bykyo.). Ayrıntılar için [BRAND_NOTICE.md](BRAND_NOTICE.md) ve [TRADEMARKS.md](TRADEMARKS.md) dosyalarına bakın.


---

## Sorumluluk Reddi / Disclaimer

> [!WARNING]
> **TR — Sorumluluk Reddi:** Bu yazılım [MIT Lisansı](LICENSE) kapsamında **"OLDUĞU GİBİ" (AS IS)**, açık veya zımni herhangi bir garanti verilmeksizin sunulur. Kurulum, yapılandırma ve kullanım tamamen kullanıcının kendi sorumluluğundadır; geliştirici olası donanım/yazılım sorunları, sistem değişiklikleri, veri kaybı veya diğer zararlardan sorumlu tutulamaz.
>
> **EN — Disclaimer:** This software is provided **"AS IS"**, without warranty of any kind, express or implied, under the [MIT License](LICENSE). Use at your own risk; the author assumes no liability for any hardware/software issues, system changes, data loss, or damages arising from its use.
