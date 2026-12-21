# Sieve v1

**Sürücüsüz, anti-cheat dostu, Rust + Windows Servisi + modern WebView2 arayüzlü yerel DPI & DNS geçidi.**

Sieve bir VPN değildir; trafiğinizi başka bir sunucuya göndermez, çekirdek sürücüsü (`WinDivert`) kurmaz, oyun pingini etkilemez ve çalışma zamanında `netsh.exe` / `schtasks.exe` / `powershell.exe` çalıştırmaz.

## GSBWiFi ile kullanım

1. Yurt ağına bağlanın. Ana sayfada **GSBWiFi’yi kur** seçeneğini kullanın. Giriş istenirse **GSB girişi** ile resmi portalı açın, oturum açtıktan sonra **Tekrar dene** seçeneğine basın. Sieve portal parolasını almaz.
2. Sieve üç sağlayıcıya üçer DNS sorgusu gönderir. Önce yanıt sayısına, sonra ortanca süreye göre seçim yapar. Akıllı Otomatik, Dengeli, DoT yedeği ve Windows otomatik proxy ayarı etkinleşir. Önceden Sieve tarafından değiştirilmiş DNS geri yüklenir. Diğer uygulamaların DNS ayarı korunur. Yeni bir VPN veya relay kurulmaz.
3. **Hızı ölç** isteğe bağlıdır. Cloudflare üzerinden iki doğrudan ve iki yerel proxy indirmesi yapar. Yaklaşık 4 MB veri kullanır. Sonuç bağlantı kurulumu dahil kısa HTTPS indirme hızıdır. Trafik, kablosuz sinyal ve ağdaki sınırlar sonucu etkiler. Tüm sitelere erişim veya hız artışı garanti edilmez.
4. Profil elle seçilir ve ağ değişince kayıtlı kalır. **Geri al** önceki bağlantı ayarlarını yükler. **Yeniden ayarla** mevcut bağlantıda DNS ölçümünü tekrarlar. PAC ayarını kullanmayan uygulamalar bu moddan yararlanmayabilir.

Yerel test için `sieve-service.exe --gsb-check` geçici olarak 127.0.0.1 üzerinde 18080 portunu kullanır. Beş sitenin HTTPS yanıtını ve kısa indirme hızını karşılaştırır. Çalışan başka bir DNS veya VPN varsa doğrudan sonuç da bundan etkilenebilir. HTTP=0 geçerli HTTP yanıtı alınamadığını belirtir.

## Sieve v1'deki Yenilikler

- **Gerçek Kurulumlu Masaüstü Uygulaması (`SieveSetup.exe`):** Inno Setup 6 kurulum sihirbazı. `sieve-service.exe` (Windows Servisi, `PRESHUTDOWN` fail-safe) yalnızca kurulumda tek sefer UAC ister; `sieve-ui.exe` normal kullanıcı yetkisiyle çalışır.
- **Ultra Düşük Bellek Kullanımı:** Arka planda yalnızca Rust (`tokio`) servis + hafif native Win32 tepsi simgesi (~2–3 MB) çalışır. Ana pencere kapatıldığında WebView2 arayüzü bellekten **tamamen çıkar (0 MB UI RAM)**.
- **Neredeyse Açmadığı Site Kalmaması (3 Katmanlı Hibrit Motor):**
  - **Akıllı Otomatik Mod (Fail-Open PAC + HTTP CONNECT/SOCKS5):** Tarayıcı trafiğinde DPI reset/timeout algılandığı anda otomatik strateji yarışı devreye girer; listeye eklemeden neredeyse tüm SNI engelli web siteleri açılır.
  - **Güçlendirilmiş Yerel DNS (`:53` IPv4 + `[::1]:53` IPv6):** Wildcard (`*.site.com`), Firefox DoH canary (`use-application-dns.net` → `NXDOMAIN`), sistem geneli şifreli DoH ve opsiyonel DNS zehirlenmesi algılama.
  - **9 Güvenli Sürücüsüz TLS Stratejisi + Çok Kayıtlı ML-KEM ClientHello + Happy Eyeballs Paralel Yarış:** `tlsrec`, `tlsrec_mid`, `tlsrec_hdr`, `tlsrec_pos0`, `tlsrec_ver`, `recfrag`, `multi`, `tlsrec_2byte`, `frag`. (`OOB` varsayılan olarak kapalıdır.)
- **Windows Mobil Erişim Noktası (Hotspot) Paylaşımı:** PC'nin Hotspot'una bağlanan telefon, tablet ve konsolları tek tıkla sansürsüz internete çıkarır (**DNS + Evrensel Proxy / PAC + QR Kod**, sıkı `/24` alt ağ ACL ve SSRF korumasıyla).
- **Ekstra Akıllı Özellikler:**
  - **3 Saniyelik Hat & Sistem Sağlık Taraması** (ISS DNS müdahalesi, IPv6 kaçağı, tarayıcı DoH durumu, en hızlı DoH, en iyi strateji).
  - **Eksik CDN / Alt Domain Yakalayıcı** (son 30 sn DNS akışı ve 443 hatalarından kırık sitelerin eksik CDN'lerini bulup tek tıkla ekler).
  - **ISS Profilleri & Aşma Modları** (Turkcell Superonline, Türk Telekom, TurkNet, Vodafone, Kablonet, Millenicom + Turbo / Dengeli / Güçlü).
  - **Dahili DoH Ping Testi & Reklam Engellemeli AdGuard DoH seçeneği.**
  - **Anti-Cheat & Banka Koruması (Sabit Hariç Tutma Kalkanı):** Vanguard, EAC, Faceit, Steam, e-Devlet ve Türk bankaları asla proxy'ye sokulmaz.
  - **Opsiyonel Son Çare Relay:** Yalnızca DPI ile aşılamayan IP-bloklu/geo-block siteler için isteğe bağlı SOCKS5/HTTP uç noktası.
- **Bitdefender Temiz & SignPath Foundation Hazır:** Sıfır child shell süreci, tam PE `VERSIONINFO` + manifest + `.ico`, packer yok. Detaylar: [docs/SIGNPATH.md](docs/SIGNPATH.md).

## Derleme ve Doğrulama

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

## Acil Durum / Kaldırma

- Windows Denetim Masası / Ayarlar'dan kaldırmak servisi durdurur, DNS, PAC ve güvenlik duvarı kurallarını otomatik temizler.
- Acil kurtarma için Başlat Menüsü → **Sieve - Acil DNS Sıfırla** (`sieve-service.exe --restore-dns`).

## Lisans

[MIT](LICENSE)
