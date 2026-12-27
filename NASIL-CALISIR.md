# Sieve v1 Nasıl Çalışır?

> **Gürültüyü süz, İnterneti özgürleştir.** · *Filter the noise, free the internet.*

Bu belge Sieve v1'in (Rust servis + WebView2 kontrol paneli) çalışma mantığını sade ve denetlenebilir şekilde açıklar.

## 1. İki Parçalı Güvenli Mimari

1. **`sieve-service.exe` (Windows Servisi — `LocalSystem`):**
   - Kurulum sırasında tek seferlik yönetici onayıyla kurulur.
   - `LocalDnsServer` (`:53` IPv4 + `[::1]:53` IPv6), `SniProxy` (`:443` / `:80`), `ConnectProxy` (HTTP CONNECT + SOCKS5 + `/sieve.pac` `:8080`) ve Win32 ağ yöneticisini çalıştırır.
   - `SERVICE_ACCEPT_PRESHUTDOWN` kancası sayesinde Windows kapanırken ağ yığını kapanmadan önce DNS, PAC ve Firewall kuralları geri yüklenir.
2. **`sieve-ui.exe` (Normal Kullanıcı — `asInvoker`):**
   - `--tray`: Yalnızca hafif Win32 görev çubuğu simgesini çalıştırır (~2–3 MB RAM, WebView2 yüklemez).
   - `--dashboard`: Açıldığında Edge WebView2 arayüzünü açar ve servisle ACL korumalı Named Pipe (`\\.\pipe\SieveControl`) üzerinden haberleşir. Pencere kapatıldığında bellekten tamamen çıkar.

## 2. Veri Akışı ve Gizlilik

- **Yönetim API'leri (sıfır shell spawn):** DNS ayarları `iphlpapi.dll` (`SetInterfaceDnsSettings`), önbellek `dnsapi.dll` (`DnsFlushResolverCache`), güvenlik duvarı COM `HNetCfg.FwPolicy2`, çakışma taraması Toolhelp32 + SCM API üzerinden doğrudan işlem içinde yapılır.
- **Anti-Cheat & Banka Hariç Tutma Kalkanı:** Oyun/anti-cheat alan adları, e-Devlet ve Türk bankaları hiçbir modda proxy veya sentetik DNS'e yönlendirilmez.
- **Şifreli DoH:** Tüm IP tabanlı RFC 8484 uç noktaları (`8.8.8.8`, `1.1.1.1`, `8.8.4.4`, `1.0.0.1`, `94.140.14.140`, `94.140.14.141`, opsiyonel AdGuard Reklam Engel `94.140.14.14` ve OpenDNS `208.67.222.222`). `9.9.9.9` timeout nedeniyle otomatik listeden çıkarılmıştır.
- **TLS Şifresi Çözülmez:** Sertifika kurulumu veya MITM yapılmaz; yalnızca ilk `ClientHello` paketi RFC uyumlu şekilde bölünür ve gerçek `0x16` (`ServerHello`) yanıtı doğrulandıktan sonra düz şifreli bayt akışı aktarılır.
- **Atomik Yedekleme:** `config.json`, `strategies.json`, `dns-backup.json` ve `proxy-backup.json` dosyaları `%ProgramData%\Sieve\` altında `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)` ile atomik yazılır.

## 3. Mobil Erişim Noktası (Hotspot) Paylaşımı

- Hotspot aktif olduğunda `Microsoft Wi-Fi Direct Virtual Adapter` (genellikle `192.168.137.1`) dinamik olarak algılanır.
- Proxy ve DNS asla `0.0.0.0`'a açılmaz; yalnızca `127.0.0.1` + tespit edilen Hotspot IP'sine bind edilir.
- Gelen bağlantılarda sıkı `/24` kaynak IP ACL'si ve hedef IP SSRF filtresi uygulanır (özel ağ, loopback, link-local, CGNAT, benchmark ve dokümantasyon blokları engellenir).
- Hotspot kaynaklı bağlantılarda `OOB` stratejileri otomatik kapalı tutulur.
