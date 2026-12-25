package com.sieve.android.ui

internal val glossary = """
AdBlock|Reklam ve takip alanlarına yapılan istekleri engeller.|Blocks requests to advertising and tracking domains.
Alan adı / Domain|Bir sitenin okunabilir adı. Örneğin example.com.|A readable website name such as example.com.
Banka kalkanı|Hassas uygulamalara ayrı ağ kuralları uygular.|Applies separate network rules to sensitive apps.
Beyaz liste / Allowlist|Filtre dışında bıraktığın adresler.|Addresses excluded from filtering.
Bypass|Bağlantıda uygulanan ağ kısıtlamasını aşma yöntemi.|A method for working around network restrictions.
Captive portal|İnternet erişimi öncesinde giriş isteyen ağ sayfası.|A network login page shown before internet access.
CDN|İçeriği yakın sunuculardan ileten dağıtım ağı.|A network that delivers content from nearby servers.
ClientHello|Şifreli bağlantıyı başlatan ilk TLS mesajı.|The initial message of a TLS connection.
DNS|Alan adını bağlantı için gereken IP adresine çevirir.|Translates domain names into IP addresses.
DNS sızıntısı / DNS leak|Sorguların beklediğin sağlayıcı dışında bir sunucuya gitmesi.|Queries reaching a resolver outside the intended provider.
DNS zehirlenmesi / Poisoning|Bir alan adı için yanıltıcı adres döndürülmesi.|A misleading address returned for a domain.
DoH|DNS sorgularını HTTPS üzerinden şifreli taşır.|Sends encrypted DNS queries over HTTPS.
DoT / Özel DNS|Android’in sağlayıcı ana makine adıyla kullandığı TLS üzerinden DNS.|DNS over TLS used by Android Private DNS with a provider hostname.
DPI|Ağ paketlerinin içeriğini inceleyip sınıflandırma işlemi.|Deep packet inspection classifies network traffic.
Eduroam|Öğrenciler ve araştırmacılar için ortak kablosuz ağ.|A roaming wireless network for education and research.
Gecikme / Ping|İstekle yanıt arasındaki süre. Milisaniye (ms) ile ölçülür.|Time between a request and response in milliseconds.
Hotspot|Telefonun internet bağlantısını başka cihazlarla paylaşması.|Sharing a phone connection with other devices.
HTTP / HTTPS|Web verisi taşıyan protokoller. HTTPS aktarımı şifreler.|Web protocols. HTTPS encrypts data in transit.
IP / IPv4 / IPv6|Cihazın ağdaki adresi. IPv4 ve IPv6 iki farklı adres biçimidir.|A network address. IPv4 and IPv6 are two address formats.
ISS / ISP|İnternet bağlantını sağlayan şirket.|The company providing your internet connection.
Jitter|Ardışık gecikme ölçümleri arasındaki değişim.|Variation between successive latency measurements.
KYK|Öğrenci yurtlarında kullanılan ağa özel profil.|Network profile for Turkish student dormitories.
LAN|Aynı ev veya iş yerindeki cihazların yerel ağı.|Local network connecting devices at a home or workplace.
Log|Hata ayıklamak için tutulan zaman damgalı olay kaydı.|Timestamped events for troubleshooting.
Mbps|Saniyede aktarılan megabit miktarı.|Megabits transferred per second.
MITM|Bağlantının iki ucu arasına üçüncü tarafın girmesi.|Interception by a third party between endpoints.
Ortanca / Median|Sıralı ölçümlerin ortasındaki değer. Tek bir aşırı gecikmeden az etkilenir.|Middle of sorted samples, less affected by outliers.
Paket / Pack|Bir hizmete ait alan adlarını birlikte yöneten kural grubu.|A group of domain rules for a service.
Port|Bir ağ hizmetinin numaralı bağlantı noktası.|A numbered endpoint for a network service.
Proxy / SOCKS5|Trafiği ileten aracı sunucu. SOCKS5 bir vekil sunucu protokolüdür.|An intermediary forwarding traffic. SOCKS5 is a proxy protocol.
QUIC|UDP üzerinden çalışan, HTTP/3 tarafından kullanılan aktarım protokolü.|UDP-based transport used by HTTP/3.
SNI|TLS bağlantısında istenen sunucu adını belirten alan.|A TLS field identifying the requested server name.
SSID|Kablosuz ağın görünen adı.|The displayed name of a wireless network.
TCP / UDP|TCP sıralı teslim sağlar. UDP paketleri teslim garantisi olmadan gönderir.|TCP delivers in order. UDP sends datagrams without guaranteed delivery.
TLS|Bağlantıyı şifreleyip sunucu kimliğini doğrulayan protokol.|Protocol for encryption and server authentication.
TUN|Uygulamanın IP paketlerini aldığı sanal ağ arayüzü.|A virtual interface that receives IP packets.
Upstream / Tünel|Bağlantının iletildiği üst sunucu veya taşıma yolu.|The next server or tunnel carrying a connection.
VLESS|Bir uzak proxy sunucusuna bağlanma protokolü.|A protocol for connecting to a remote proxy.
VPN|Trafiği sanal bir ağ arayüzüne yönlendirir. Yerel VPN tek başına genel IP adresini değiştirmez.|Routes traffic through a virtual interface. Local VPN alone does not change your public IP.
""".trim().lines()
