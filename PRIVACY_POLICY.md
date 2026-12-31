# Privacy Policy / Gizlilik Politikası — Sieve NetTools

**Effective Date / Yürürlük Tarihi:** 2026-12-31  
**Application / Uygulama:** Sieve NetTools (`com.bykyo.sieve`)  
**Developer / Geliştirici:** bykyo  
**Repository / Kaynak Kod:** https://github.com/conquERROR76/sieve

---

## English

### 1. Summary
Sieve NetTools is an open-source, on-device network utility. **We do not collect, store, sell, or share any personal data, browsing history, DNS queries, or network traffic.** All network processing happens strictly locally on your device.

### 2. Android `VpnService` Usage
Sieve NetTools uses Android's `VpnService` API solely to create a **local, on-device network tunnel** for encrypted DNS-over-HTTPS (DoH) resolution, local ad/tracker domain filtering, and local connection diagnostics.
- Your network traffic is **not** routed through any remote VPN server operated by bykyo.
- No traffic logs, IP addresses, or DNS queries are collected or transmitted to us.
- Encrypted DNS queries are sent directly from your device to the public DoH resolver you choose in settings (e.g., Google DNS, Cloudflare, AdGuard DNS).

### 3. Installed Applications (`QUERY_ALL_PACKAGES`)
Sieve NetTools reads the list of installed applications on your device **only** to power the on-device **App Exclusion (Split-Tunneling)** feature, allowing you to choose which apps bypass the local tunnel (for example, banking or gaming apps). This list never leaves your device.

### 4. Network & Wi-Fi State Permissions
Network state, Wi-Fi state, and optional location permissions are used strictly on-device to detect network changes (Wi-Fi vs. mobile data) and optional Wi-Fi SSID rules. Location coordinates are never collected, stored, or transmitted.

### 5. Local Storage & Data Deletion
All preferences, custom rules, and optional local statistics are stored exclusively on your device's private storage. Uninstalling Sieve NetTools or clearing app data permanently deletes all locally stored settings.

### 6. Children's Privacy
Sieve NetTools does not knowingly collect any personal information from anyone, including children under 13.

### 7. Contact
If you have questions about this Privacy Policy, you can contact the developer via GitHub Issues:  
https://github.com/conquERROR76/sieve/issues

---

## Türkçe

### 1. Özet
Sieve NetTools açık kaynaklı, tamamen cihaz üzerinde çalışan bir ağ aracıdır. **Hiçbir kişisel veriyi, tarama geçmişini, DNS sorgusunu veya ağ trafiğini toplamaz, saklamaz, satmaz veya üçüncü taraflarla paylaşmaz.** Tüm işlemler yalnızca kendi cihazınız üzerinde yerel olarak gerçekleşir.

### 2. Android `VpnService` Kullanımı
Sieve NetTools, Android `VpnService` arayüzünü yalnızca cihaz içi (on-device) şifreli DNS-over-HTTPS (DoH) çözümlemesi, yerel reklam/izleyici alan adı filtrelemesi ve yerel bağlantı tanılaması sağlamak için kullanır.
- Ağ trafiğiniz bykyo'ya ait herhangi bir uzak VPN sunucusuna yönlendirilmez.
- Hiçbir trafik kaydı, IP adresi veya DNS sorgusu tarafımıza iletilmez.
- Şifreli DNS sorguları cihazınızdan doğrudan ayarlarda seçtiğiniz genel DoH sağlayıcısına (ör. Google DNS, Cloudflare, AdGuard DNS) gider.

### 3. Yüklü Uygulama Listesi (`QUERY_ALL_PACKAGES`)
Sieve NetTools cihazınızdaki yüklü uygulamaları **yalnızca** yerel **Uygulama Hariç Tutma (Split-Tunneling)** özelliği için okur; böylece örneğin bankacılık veya oyun uygulamalarını yerel tünelden hariç tutabilirsiniz. Bu liste cihazınızdan asla dışarı çıkmaz.

### 4. Ağ ve Wi-Fi İzinleri
Ağ durumu, Wi-Fi durumu ve isteğe bağlı konum izinleri yalnızca cihaz içi ağ değişikliğini (Wi-Fi / mobil veri) ve isteğe bağlı Wi-Fi SSID kurallarını algılamak için kullanılır. Konum verisi toplanmaz, saklanmaz veya paylaşılmaz.

### 5. Yerel Depolama ve Veri Silme
Tüm ayarlar, özel kurallar ve yerel istatistikler yalnızca cihazınızın uygulama içi özel alanında saklanır. Uygulamayı kaldırdığınızda veya uygulama verilerini temizlediğinizde tüm kayıtlar kalıcı olarak silinir.

### 6. İletişim
Bu Gizlilik Politikası hakkında sorularınız için geliştiriciye GitHub Issues üzerinden ulaşabilirsiniz:  
https://github.com/conquERROR76/sieve/issues
