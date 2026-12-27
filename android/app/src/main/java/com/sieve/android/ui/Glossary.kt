package com.sieve.android.ui

internal val glossary = """
AdBlock|Reklam ve takip alanlarına yapılan istekleri engeller.|Blocks requests to advertising and tracking domains.|يحظر الطلبات الموجهة إلى نطاقات الإعلانات والتتبع.|Блокирует запросы к рекламным и трекинговым доменам.
Alan adı / Domain|Bir sitenin okunabilir adı. Örneğin example.com.|A readable website name such as example.com.|اسم الموقع القابل للقراءة مثل example.com.|Читаемое имя сайта, например example.com.
Banka kalkanı|Hassas uygulamalara ayrı ağ kuralları uygular.|Applies separate network rules to sensitive apps.|يطبق قواعد شبكة منفصلة للتطبيقات البنكية والحساسة.|Применяет отдельные сетевые правила для банковских и важных приложений.
Beyaz liste / Allowlist|Filtre dışında bıraktığın adresler.|Addresses excluded from filtering.|العناوين المستثناة من الفلترة والحظر.|Адреса, исключённые из фильтрации и блокировки.
Bypass|Bağlantıda uygulanan ağ kısıtlamasını aşma yöntemi.|A method for working around network restrictions.|طريقة لتجاوز قيود الشبكة وفحص الحزم.|Метод обхода сетевых ограничений и фильтрации пакетов.
Captive portal|İnternet erişimi öncesinde giriş isteyen ağ sayfası.|A network login page shown before internet access.|صفحة تسجيل الدخول التي تظهر قبل الاتصال بالإنترنت.|Страница авторизации в сети, требуемая перед доступом в интернет.
CDN|İçeriği yakın sunuculardan ileten dağıtım ağı.|A network that delivers content from nearby servers.|شبكة توزيع محتوى تقدم البيانات من أقرب خادم.|Сеть доставки контента, передающая данные с ближайших серверов.
ClientHello|Şifreli bağlantıyı başlatan ilk TLS mesajı.|The initial message of a TLS connection.|الرسالة الأولى التي تبدأ اتصال TLS المشفر.|Первое сообщение, инициирующее зашифрованное TLS-соединение.
DNS|Alan adını bağlantı için gereken IP adresine çevirir.|Translates domain names into IP addresses.|يحول أسماء النطاقات إلى عناوين IP.|Преобразует доменные имена в IP-адреса.
DNS sızıntısı / DNS leak|Sorguların beklediğin sağlayıcı dışında bir sunucuya gitmesi.|Queries reaching a resolver outside the intended provider.|وصول استعلامات DNS إلى مزود غير المزود المحدد.|Уход DNS-запросов на сторонний сервер вместо выбранного провайдера.
DNS zehirlenmesi / Poisoning|Bir alan adı için yanıltıcı adres döndürülmesi.|A misleading address returned for a domain.|إرجاع عنوان IP مزيف أو مضلل لنطاق معين.|Подмена DNS-ответа с возвратом ложного IP-адреса для домена.
DoH|DNS sorgularını HTTPS üzerinden şifreli taşır.|Sends encrypted DNS queries over HTTPS.|يرسل استعلامات DNS مشفرة عبر بروتوكول HTTPS.|Передаёт зашифрованные DNS-запросы поверх протокола HTTPS.
DoT / Özel DNS|Android’in sağlayıcı ana makine adıyla kullandığı TLS üzerinden DNS.|DNS over TLS used by Android Private DNS with a provider hostname.|DNS مشفر عبر TLS يستخدمه نظام أندرويد في إعداد DNS الخاص.|DNS поверх TLS, используемый функцией «Частный DNS» в Android.
DPI|Ağ paketlerinin içeriğini inceleyip sınıflandırma işlemi.|Deep packet inspection classifies network traffic.|الفحص العميق للحزم لتحليل وتقييد حركة الشبكة.|Глубокий анализ пакетов (DPI) для проверки и ограничения трафика.
Eduroam|Öğrenciler ve araştırmacılar için ortak kablosuz ağ.|A roaming wireless network for education and research.|شبكة واي فاي جامعية مشتركة للطلاب والباحثين.|Общая беспроводная сеть для студентов и исследователей.
Gecikme / Ping|İstekle yanıt arasındaki süre. Milisaniye (ms) ile ölçülür.|Time between a request and response in milliseconds.|الزمن بين الطلب والاستجابة ويُقاس بالملي ثانية (ms).|Время между запросом и ответом, измеряемое в миллисекундах (мс).
Hotspot|Telefonun internet bağlantısını başka cihazlarla paylaşması.|Sharing a phone connection with other devices.|مشاركة إنترنت الهاتف مع الأجهزة الأخرى كنقطة اتصال.|Раздача интернета с телефона на другие устройства (точка доступа).
HTTP / HTTPS|Web verisi taşıyan protokoller. HTTPS aktarımı şifreler.|Web protocols. HTTPS encrypts data in transit.|بروتوكولات الويب؛ يقوم HTTPS بتشفير البيانات أثناء النقل.|Веб-протоколы; HTTPS шифрует передаваемые данные.
IP / IPv4 / IPv6|Cihazın ağdaki adresi. IPv4 ve IPv6 iki farklı adres biçimidir.|A network address. IPv4 and IPv6 are two address formats.|عنوان الجهاز على الشبكة بصيغتَي IPv4 و IPv6.|Сетевой адрес устройства; IPv4 и IPv6 — два формата адресации.
ISS / ISP|İnternet bağlantını sağlayan şirket.|The company providing your internet connection.|شركة مزود خدمة الإنترنت.|Интернет-провайдер, предоставляющий доступ к сети.
Jitter|Ardışık gecikme ölçümleri arasındaki değişim.|Variation between successive latency measurements.|التفاوت بين قياسات زمن الاستجابة المتتالية.|Разброс задержки между последовательными пакетами.
KYK|Öğrenci yurtlarında kullanılan ağa özel profil.|Network profile for Turkish student dormitories.|ملف شبكة مخصص لسكن الطلاب (KYK / GSBWiFi).|Сетевой профиль для студенческих общежитий (KYK / GSBWiFi).
LAN|Aynı ev veya iş yerindeki cihazların yerel ağı.|Local network connecting devices at a home or workplace.|الشبكة المحلية التي تربط الأجهزة في نفس المكان.|Локальная сеть, объединяющая устройства дома или в офисе.
Log|Hata ayıklamak için tutulan zaman damgalı olay kaydı.|Timestamped events for troubleshooting.|سجل أحداث مؤقت للمساعدة في تتبع الأخطاء.|Журнал событий с метками времени для диагностики.
Mbps|Saniyede aktarılan megabit miktarı.|Megabits transferred per second.|معدل نقل البيانات بالميجابت في الثانية.|Скорость передачи данных в мегабитах в секунду.
MITM|Bağlantının iki ucu arasına üçüncü tarafın girmesi.|Interception by a third party between endpoints.|هجوم الوسيط باعتراض الاتصال بين الطرفين.|Перехват соединения третьей стороной («человек посередине»).
Ortanca / Median|Sıralı ölçümlerin ortasındaki değer. Tek bir aşırı gecikmeden az etkilenir.|Middle of sorted samples, less affected by outliers.|القيمة الوسطى للقياسات، أقل تأثراً بالقيم الشاذة.|Медиана выборки — меньше зависит от случайных выбросов задержки.
Paket / Pack|Bir hizmete ait alan adlarını birlikte yöneten kural grubu.|A group of domain rules for a service.|مجموعة قواعد نطاقات مخصصة لخدمة معينة.|Набор правил доменов для определённого сервиса.
Port|Bir ağ hizmetinin numaralı bağlantı noktası.|A numbered endpoint for a network service.|منفذ رقمي لخدمة معينة على الشبكة.|Номер сетевого порта для подключения к службе.
Proxy / SOCKS5|Trafiği ileten aracı sunucu. SOCKS5 bir vekil sunucu protokolüdür.|An intermediary forwarding traffic. SOCKS5 is a proxy protocol.|خادم وسيط لتمرير الاتصال، وSOCKS5 هو أحد بروتوكولاته.|Промежуточный сервер для пересылки трафика; SOCKS5 — прокси-протокол.
QUIC|UDP üzerinden çalışan, HTTP/3 tarafından kullanılan aktarım protokolü.|UDP-based transport used by HTTP/3.|بروتوكول نقل يعتمد على UDP ويستخدمه HTTP/3.|Транспортный протокол поверх UDP, используемый в HTTP/3.
SNI|TLS bağlantısında istenen sunucu adını belirten alan.|A TLS field identifying the requested server name.|حقل في TLS يحدد اسم الخادم المطلوب الاتصال به.|Поле в TLS, указывающее имя запрашиваемого сервера.
SSID|Kablosuz ağın görünen adı.|The displayed name of a wireless network.|الاسم الظاهر لشبكة الواي فاي.|Отображаемое имя беспроводной сети Wi-Fi.
TCP / UDP|TCP sıralı teslim sağlar. UDP paketleri teslim garantisi olmadan gönderir.|TCP delivers in order. UDP sends datagrams without guaranteed delivery.|يوفر TCP تسليماً مرتباً بينما يرسل UDP الحزم بسرعة دون ضمان.|TCP гарантирует порядок доставки, а UDP отправляет пакеты без гарантии.
TLS|Bağlantıyı şifreleyip sunucu kimliğini doğrulayan protokol.|Protocol for encryption and server authentication.|بروتوكول لتشفير الاتصال والتحقق من هوية الخادم.|Протокол шифрования соединения и проверки подлинности сервера.
TUN|Uygulamanın IP paketlerini aldığı sanal ağ arayüzü.|A virtual interface that receives IP packets.|واجهة شبكة افتراضية يستقبل عبرها التطبيق حزم IP.|Виртуальный сетевой интерфейс, принимающий IP-пакеты.
Upstream / Tünel|Bağlantının iletildiği üst sunucu veya taşıma yolu.|The next server or tunnel carrying a connection.|الخادم الأعلى أو النفق الذي يتم تمرير الاتصال عبره.|Вышестоящий сервер или туннель для перенаправления трафика.
VLESS|Bir uzak proxy sunucusuna bağlanma protokolü.|A protocol for connecting to a remote proxy.|بروتوكول للاتصال بخادم بروكسي بعيد.|Протокол для подключения к удалённому прокси-серверу.
VPN|Trafiği sanal bir ağ arayüzüne yönlendirir. Yerel VPN tek başına genel IP adresini değiştirmez.|Routes traffic through a virtual interface. Local VPN alone does not change your public IP.|يوجّه الاتصال عبر واجهة افتراضية، ولا يغير الـ VPN المحلي عنوان IP العام.|Направляет трафик через виртуальный интерфейс; локальный VPN не меняет ваш внешний IP.
""".trim().lines()
