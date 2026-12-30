package com.sieve.android.core

internal fun localizedStrings(lang: AppLang): SieveStrings = when (lang) {
    AppLang.DE -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "Start",
        tabPacks = "Pakete",
        tabApps = "Apps",
        tabLive = "Live",
        tabSettings = "Einstellungen",
        connect = "VERBINDEN",
        stop = "STOPPEN",
        statusActive = "Schutz aktiv",
        statusReady = "Bereit",
        slogan = "Störungen filtern, frei surfen.",
        heroSubIdle = "Kein externer Server. Der Datenverkehr bleibt auf deinem Gerät.",
        netGuardBadge = "Schutz beim Netzwechsel aktiv",
        autoKykBadge = "Wohnheim / GSBWiFi aktiv",
        metricTls = "TLS-Umgehungen",
        metricAds = "Blockierte Anzeigen",
        metricLatency = "Latenz",
        quickControls = "Schnelleinstellungen",
        adBlock = "Werbeblocker",
        adBlockOnSub = "DNS-Filter aktiv",
        kykMode = "KYK / Wohnheim",
        kykModeOnSub = "Wohnheimmodus aktiv",
        kykModeOffSub = "Standardverbindung",
        quicGuard = "QUIC-Schutz",
        quicOnSub = "TCP:443 erzwungen",
        quicOffSub = "HTTP/3 erlaubt",
        smartAuto = "Intelligente Automatik",
        smartAutoOnSub = "Zuerst direkt, dann DPI-Umgehung",
        smartAutoOffSub = "Nur Liste",
        off = "Aus",
        last7DaysTitle = "Letzte 7 Tage",
        wifiShieldTitle = "WLAN- und Bankschutz",
        wifiShieldAuditBtn = "WLAN prüfen",
        wifiShieldAuditing = "WLAN wird geprüft…",
        batteryTitle = "Akkuoptimierung aktiv",
        batterySub = "Nimm Sieve aus der Optimierung aus, damit es im Hintergrund aktiv bleibt.",
        batteryBtn = "Ausnahme hinzufügen",
        packsTitle = "Pakete und Werberegeln",
        packsSub = "Websites, Pakete und Ausnahmen für Werbung verwalten.",
        appsTitle = "Apps",
        appsExcludeChip = "Ausschließen",
        appsIncludeChip = "Nur ausgewählte",
        appsSearchHint = "App suchen…",
        appsSystemChip = "System-Apps",
        liveHealthTitle = "Schnelle Netzprüfung",
        liveScanBtn = "Prüfen",
        liveDomainTestTitle = "Verbindung zur Website testen",
        liveTestBtn = "Testen",
        liveTrafficTab = "Datenverkehr",
        liveLogsTab = "Protokolle",
        liveEmptyIdle = "Verbinde dich auf der Startseite, um den Datenverkehr zu sehen.",
        liveEmptyRunning = "Warte auf Datenverkehr. Öffne eine Website oder App.",
        liveLogsEmpty = "Noch keine Einträge.",
        themeTitle = "Design",
        languageTitle = "Sprache",
        customDohHint = "Eigene DoH-/DoT-URL",
        save = "Speichern",
        updateTitle = "Updates",
        checkUpdates = "Prüfen",
        updateSub = "Sucht je nach Installationsquelle nach Updates.",
        qrTooLarge = "Sicherung zu groß für QR. JSON teilen oder kopieren.",
        hotspotNoIface = "Kein Hotspot aktiv. Der Proxy nutzt kein normales WLAN.",
        hotspotPortLabel = "Proxy-Port (1024–65535)",
        close = "Schließen",
    )
    AppLang.SL -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "Domov",
        tabPacks = "Paketi",
        tabApps = "Aplikacije",
        tabLive = "V živo",
        tabSettings = "Nastavitve",
        connect = "POVEŽI",
        stop = "USTAVI",
        statusActive = "Zaščita deluje",
        statusReady = "Pripravljeno",
        slogan = "Odstrani motnje in brskaj svobodno.",
        heroSubIdle = "Brez oddaljenega strežnika. Promet ostane na telefonu.",
        netGuardBadge = "Zaščita ob menjavi omrežja deluje",
        autoKykBadge = "Način za domove / GSBWiFi je vklopljen",
        metricTls = "Obhodi TLS",
        metricAds = "Blokirani oglasi",
        metricLatency = "Zakasnitev",
        quickControls = "Hitre nastavitve",
        adBlock = "Blokiranje oglasov",
        adBlockOnSub = "Filter DNS deluje",
        kykMode = "KYK / študentski dom",
        kykModeOnSub = "Način za domove deluje",
        kykModeOffSub = "Običajna povezava",
        quicGuard = "Zaščita QUIC",
        quicOnSub = "Obvezen TCP:443",
        quicOffSub = "HTTP/3 je dovoljen",
        smartAuto = "Pametna avtomatika",
        smartAutoOnSub = "Najprej neposredno, nato obhod DPI",
        smartAutoOffSub = "Samo seznam",
        off = "Izklopljeno",
        last7DaysTitle = "Zadnjih 7 dni",
        wifiShieldTitle = "Zaščita omrežja Wi-Fi in bančništva",
        wifiShieldAuditBtn = "Preveri Wi-Fi",
        wifiShieldAuditing = "Preverjanje omrežja Wi-Fi…",
        batteryTitle = "Optimizacija baterije je vklopljena",
        batterySub = "Izvzemi Sieve iz optimizacije, da bo deloval v ozadju.",
        batteryBtn = "Dodaj izjemo",
        packsTitle = "Paketi in pravila za oglase",
        packsSub = "Upravljaj spletna mesta, pakete in izjeme za oglase.",
        appsTitle = "Aplikacije",
        appsExcludeChip = "Izključi",
        appsIncludeChip = "Vključi samo",
        appsSearchHint = "Poišči aplikacijo…",
        appsSystemChip = "Sistemske aplikacije",
        liveHealthTitle = "Hitri pregled povezave",
        liveScanBtn = "Preglej",
        liveDomainTestTitle = "Preizkus povezave s spletnim mestom",
        liveTestBtn = "Preizkusi",
        liveTrafficTab = "Promet",
        liveLogsTab = "Dnevniki",
        liveEmptyIdle = "Za prikaz prometa se poveži na začetnem zaslonu.",
        liveEmptyRunning = "Čakanje na promet. Odpri spletno mesto ali aplikacijo.",
        liveLogsEmpty = "Dnevnik je prazen.",
        themeTitle = "Tema",
        languageTitle = "Jezik",
        customDohHint = "URL po meri za DoH / DoT",
        save = "Shrani",
        updateTitle = "Posodobitve",
        checkUpdates = "Preveri",
        updateSub = "Preveri posodobitve glede na vir namestitve.",
        qrTooLarge = "Varnostna kopija je prevelika za QR. Deli ali kopiraj JSON.",
        hotspotNoIface = "Dostopna točka ni aktivna. Posrednik ne uporablja običajnega omrežja Wi-Fi.",
        hotspotPortLabel = "Vrata posrednika (1024–65535)",
        close = "Zapri",
    )
    AppLang.ES -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "Inicio",
        tabPacks = "Paquetes",
        tabApps = "Aplicaciones",
        tabLive = "En vivo",
        tabSettings = "Ajustes",
        connect = "CONECTAR",
        stop = "DETENER",
        statusActive = "Protección activa",
        statusReady = "Listo",
        slogan = "Filtra el ruido y navega en libertad.",
        heroSubIdle = "Sin servidor remoto. El tráfico se queda en tu teléfono.",
        netGuardBadge = "Protección al cambiar de red activa",
        autoKykBadge = "Modo residencia / GSBWiFi activo",
        metricTls = "Conexiones TLS desbloqueadas",
        metricAds = "Anuncios bloqueados",
        metricLatency = "Latencia",
        quickControls = "Controles rápidos",
        adBlock = "Bloqueador de anuncios",
        adBlockOnSub = "Filtro DNS activo",
        kykMode = "KYK / Residencia",
        kykModeOnSub = "Modo residencia activo",
        kykModeOffSub = "Conexión normal",
        quicGuard = "Protección QUIC",
        quicOnSub = "TCP:443 obligatorio",
        quicOffSub = "HTTP/3 permitido",
        smartAuto = "Modo automático inteligente",
        smartAutoOnSub = "Primero conexión directa, luego evasión de DPI",
        smartAutoOffSub = "Solo la lista",
        off = "Desactivado",
        last7DaysTitle = "Últimos 7 días",
        wifiShieldTitle = "Protección wifi y bancaria",
        wifiShieldAuditBtn = "Comprobar esta red wifi",
        wifiShieldAuditing = "Comprobando wifi…",
        batteryTitle = "Optimización de batería activa",
        batterySub = "Excluye Sieve de la optimización para que siga funcionando en segundo plano.",
        batteryBtn = "Excluir",
        packsTitle = "Paquetes y reglas de anuncios",
        packsSub = "Gestiona sitios, paquetes y reglas para permitir o bloquear anuncios.",
        appsTitle = "Aplicaciones",
        appsExcludeChip = "Excluir",
        appsIncludeChip = "Incluir solo",
        appsSearchHint = "Buscar aplicación…",
        appsSystemChip = "Aplicaciones del sistema",
        liveHealthTitle = "Análisis rápido de la conexión",
        liveScanBtn = "Analizar",
        liveDomainTestTitle = "Prueba de conexión a un sitio",
        liveTestBtn = "Probar",
        liveTrafficTab = "Tráfico",
        liveLogsTab = "Registros",
        liveEmptyIdle = "Conéctate desde Inicio para ver el tráfico.",
        liveEmptyRunning = "Esperando tráfico. Abre un sitio o una aplicación.",
        liveLogsEmpty = "Aún no hay registros.",
        themeTitle = "Tema",
        languageTitle = "Idioma",
        customDohHint = "URL personalizada de DoH / DoT",
        save = "Guardar",
        updateTitle = "Actualizaciones",
        checkUpdates = "Comprobar",
        updateSub = "Busca actualizaciones según el origen de instalación.",
        qrTooLarge = "La copia no cabe en un QR. Comparte o copia el JSON.",
        hotspotNoIface = "No hay un punto de acceso activo. El proxy no usa la red wifi normal.",
        hotspotPortLabel = "Puerto del proxy (1024–65535)",
        close = "Cerrar",
    )
    AppLang.ZH -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "首页",
        tabPacks = "规则包",
        tabApps = "应用",
        tabLive = "实时",
        tabSettings = "设置",
        connect = "连接",
        stop = "停止",
        statusActive = "保护已开启",
        statusReady = "就绪",
        slogan = "过滤干扰，自由上网。",
        heroSubIdle = "无需远程服务器，流量留在手机上。",
        netGuardBadge = "已开启网络切换保护",
        autoKykBadge = "宿舍 / GSBWiFi 模式已开启",
        metricTls = "已绕过限制的 TLS 连接",
        metricAds = "已拦截广告",
        metricLatency = "延迟",
        quickControls = "快捷控制",
        adBlock = "广告拦截",
        adBlockOnSub = "DNS 过滤已开启",
        kykMode = "KYK / 宿舍",
        kykModeOnSub = "宿舍模式已开启",
        kykModeOffSub = "标准连接",
        quicGuard = "QUIC 防护",
        quicOnSub = "强制使用 TCP:443",
        quicOffSub = "允许 HTTP/3",
        smartAuto = "智能自动模式",
        smartAutoOnSub = "优先直连，失败后绕过 DPI",
        smartAutoOffSub = "仅列表",
        off = "已关闭",
        last7DaysTitle = "最近 7 天统计",
        wifiShieldTitle = "Wi-Fi 与银行安全防护",
        wifiShieldAuditBtn = "检查当前 Wi-Fi",
        wifiShieldAuditing = "正在检查 Wi-Fi…",
        batteryTitle = "已开启电池优化",
        batterySub = "请将 Sieve 排除在电池优化之外，以保持后台运行。",
        batteryBtn = "设为例外",
        packsTitle = "规则包与广告规则",
        packsSub = "管理自定义网站、规则包和广告放行与拦截规则。",
        appsTitle = "应用",
        appsExcludeChip = "排除",
        appsIncludeChip = "仅包含",
        appsSearchHint = "搜索应用…",
        appsSystemChip = "系统应用",
        liveHealthTitle = "快速检测网络",
        liveScanBtn = "检测",
        liveDomainTestTitle = "网站连接测试",
        liveTestBtn = "测试",
        liveTrafficTab = "流量",
        liveLogsTab = "日志",
        liveEmptyIdle = "请在首页连接后查看实时流量。",
        liveEmptyRunning = "正在等待流量，请打开网站或应用。",
        liveLogsEmpty = "暂无日志。",
        themeTitle = "主题",
        languageTitle = "语言",
        customDohHint = "自定义 DoH / DoT 地址",
        save = "保存",
        updateTitle = "更新",
        checkUpdates = "检查",
        updateSub = "根据安装来源检查更新。",
        qrTooLarge = "备份超出二维码容量，请分享或复制 JSON。",
        hotspotNoIface = "未检测到热点。代理不会绑定普通 Wi-Fi。",
        hotspotPortLabel = "代理端口 (1024–65535)",
        close = "关闭",
    )
    AppLang.PT -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "Início",
        tabPacks = "Pacotes",
        tabApps = "Aplicações",
        tabLive = "Em direto",
        tabSettings = "Definições",
        connect = "LIGAR",
        stop = "PARAR",
        statusActive = "Proteção ativa",
        statusReady = "Pronto",
        slogan = "Filtre o ruído e navegue em liberdade.",
        heroSubIdle = "Sem servidor remoto. O tráfego fica no telemóvel.",
        netGuardBadge = "Proteção ativa ao mudar de rede",
        autoKykBadge = "Modo residência / GSBWiFi ativo",
        metricTls = "Ligações TLS desbloqueadas",
        metricAds = "Anúncios bloqueados",
        metricLatency = "Latência",
        quickControls = "Controlos rápidos",
        adBlock = "Bloqueador de anúncios",
        adBlockOnSub = "Filtro DNS ativo",
        kykMode = "KYK / Residência",
        kykModeOnSub = "Modo residência ativo",
        kykModeOffSub = "Ligação normal",
        quicGuard = "Proteção QUIC",
        quicOnSub = "TCP:443 obrigatório",
        quicOffSub = "HTTP/3 permitido",
        smartAuto = "Modo automático inteligente",
        smartAutoOnSub = "Primeiro ligação direta, depois contorno de DPI",
        smartAutoOffSub = "Apenas a lista",
        off = "Desativado",
        last7DaysTitle = "Últimos 7 dias",
        wifiShieldTitle = "Proteção de Wi-Fi e banca",
        wifiShieldAuditBtn = "Verificar esta rede Wi-Fi",
        wifiShieldAuditing = "A verificar o Wi-Fi…",
        batteryTitle = "Otimização da bateria ativa",
        batterySub = "Exclua o Sieve da otimização para que continue a funcionar em segundo plano.",
        batteryBtn = "Excluir",
        packsTitle = "Pacotes e regras de anúncios",
        packsSub = "Faça a gestão de sites, pacotes e regras de bloqueio de anúncios.",
        appsTitle = "Aplicações",
        appsExcludeChip = "Excluir",
        appsIncludeChip = "Incluir apenas",
        appsSearchHint = "Pesquisar aplicação…",
        appsSystemChip = "Aplicações do sistema",
        liveHealthTitle = "Análise rápida da ligação",
        liveScanBtn = "Analisar",
        liveDomainTestTitle = "Teste de ligação ao site",
        liveTestBtn = "Testar",
        liveTrafficTab = "Tráfego",
        liveLogsTab = "Registos",
        liveEmptyIdle = "Ligue-se no ecrã inicial para ver o tráfego.",
        liveEmptyRunning = "A aguardar tráfego. Abra um site ou uma aplicação.",
        liveLogsEmpty = "Ainda não há registos.",
        themeTitle = "Tema",
        languageTitle = "Idioma",
        customDohHint = "URL personalizado de DoH / DoT",
        save = "Guardar",
        updateTitle = "Atualizações",
        checkUpdates = "Verificar",
        updateSub = "Procura atualizações de acordo com a origem da instalação.",
        qrTooLarge = "A cópia não cabe num código QR. Partilhe ou copie o JSON.",
        hotspotNoIface = "Nenhum ponto de acesso ativo. O proxy não usa a rede Wi-Fi normal.",
        hotspotPortLabel = "Porta do proxy (1024–65535)",
        close = "Fechar",
    )
    AppLang.PT_BR -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "Início",
        tabPacks = "Pacotes",
        tabApps = "Aplicativos",
        tabLive = "Ao vivo",
        tabSettings = "Configurações",
        connect = "CONECTAR",
        stop = "PARAR",
        statusActive = "Proteção ativa",
        statusReady = "Pronto",
        slogan = "Filtre o ruído e navegue em liberdade.",
        heroSubIdle = "Sem servidor remoto. O tráfego fica no celular.",
        netGuardBadge = "Proteção ativa ao mudar de rede",
        autoKykBadge = "Modo alojamento / GSBWiFi ativo",
        metricTls = "Conexões TLS desbloqueadas",
        metricAds = "Anúncios bloqueados",
        metricLatency = "Latência",
        quickControls = "Controles rápidos",
        adBlock = "Bloqueador de anúncios",
        adBlockOnSub = "Filtro DNS ativo",
        kykMode = "KYK / Alojamento",
        kykModeOnSub = "Modo alojamento ativo",
        kykModeOffSub = "Conexão normal",
        quicGuard = "Proteção QUIC",
        quicOnSub = "TCP:443 obrigatório",
        quicOffSub = "HTTP/3 permitido",
        smartAuto = "Modo automático inteligente",
        smartAutoOnSub = "Primeiro conexão direta, depois contorno de DPI",
        smartAutoOffSub = "Apenas a lista",
        off = "Desativado",
        last7DaysTitle = "Últimos 7 dias",
        wifiShieldTitle = "Proteção de Wi-Fi e serviços bancários",
        wifiShieldAuditBtn = "Verificar esta rede Wi-Fi",
        wifiShieldAuditing = "Verificando o Wi-Fi…",
        batteryTitle = "Otimização da bateria ativa",
        batterySub = "Exclua o Sieve da otimização para que continue funcionando em segundo plano.",
        batteryBtn = "Excluir",
        packsTitle = "Pacotes e regras de anúncios",
        packsSub = "Gerencie sites, pacotes e regras de bloqueio de anúncios.",
        appsTitle = "Aplicativos",
        appsExcludeChip = "Excluir",
        appsIncludeChip = "Incluir apenas",
        appsSearchHint = "Buscar aplicativo…",
        appsSystemChip = "Aplicativos do sistema",
        liveHealthTitle = "Análise rápida da conexão",
        liveScanBtn = "Analisar",
        liveDomainTestTitle = "Teste de conexão ao site",
        liveTestBtn = "Testar",
        liveTrafficTab = "Tráfego",
        liveLogsTab = "Registros",
        liveEmptyIdle = "Conecte-se na tela inicial para ver o tráfego.",
        liveEmptyRunning = "Aguardando tráfego. Abra um site ou um aplicativo.",
        liveLogsEmpty = "Ainda não há registros.",
        themeTitle = "Tema",
        languageTitle = "Idioma",
        customDohHint = "URL personalizado de DoH / DoT",
        save = "Salvar",
        updateTitle = "Atualizações",
        checkUpdates = "Verificar",
        updateSub = "Procura atualizações de acordo com a origem da instalação.",
        qrTooLarge = "A cópia não cabe em um código QR. Compartilhe ou copie o JSON.",
        hotspotNoIface = "Nenhum ponto de acesso ativo. O proxy não usa a rede Wi-Fi normal.",
        hotspotPortLabel = "Porta do proxy (1024–65535)",
        close = "Fechar",
    )
    AppLang.FR -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "Accueil",
        tabPacks = "Packs",
        tabApps = "Applis",
        tabLive = "En direct",
        tabSettings = "Paramètres",
        connect = "CONNECTER",
        stop = "ARRÊTER",
        statusActive = "Protection active",
        statusReady = "Prêt",
        slogan = "Filtrez le bruit, naviguez librement.",
        heroSubIdle = "Sans serveur distant, le trafic reste sur votre téléphone.",
        netGuardBadge = "Changement de réseau protégé",
        autoKykBadge = "Mode résidence / GSBWiFi actif",
        metricTls = "Connexions TLS débloquées",
        metricAds = "Publicités bloquées",
        metricLatency = "Latence",
        quickControls = "Commandes rapides",
        adBlock = "Bloqueur de publicités",
        adBlockOnSub = "Filtre DNS actif",
        kykMode = "KYK / Résidence",
        kykModeOnSub = "Mode résidence actif",
        kykModeOffSub = "Connexion standard",
        quicGuard = "Protection QUIC",
        quicOnSub = "TCP:443 imposé",
        quicOffSub = "HTTP/3 autorisé",
        smartAuto = "Mode automatique intelligent",
        smartAutoOnSub = "Connexion directe, puis contournement du DPI",
        smartAutoOffSub = "Liste uniquement",
        off = "Désactivé",
        last7DaysTitle = "Les 7 derniers jours",
        wifiShieldTitle = "Protection Wi-Fi et bancaire",
        wifiShieldAuditBtn = "Vérifier ce Wi-Fi",
        wifiShieldAuditing = "Vérification du Wi-Fi…",
        batteryTitle = "Optimisation de la batterie active",
        batterySub = "Excluez Sieve de l’optimisation pour le garder actif en arrière-plan.",
        batteryBtn = "Exclure",
        packsTitle = "Packs et règles publicitaires",
        packsSub = "Gérez les sites, les packs et les règles de blocage publicitaire.",
        appsTitle = "Applications",
        appsExcludeChip = "Exclure",
        appsIncludeChip = "Inclure uniquement",
        appsSearchHint = "Rechercher une appli…",
        appsSystemChip = "Applications système",
        liveHealthTitle = "Analyse rapide de la connexion",
        liveScanBtn = "Analyser",
        liveDomainTestTitle = "Test de connexion au site",
        liveTestBtn = "Tester",
        liveTrafficTab = "Trafic",
        liveLogsTab = "Journaux",
        liveEmptyIdle = "Connectez-vous depuis l’accueil pour voir le trafic.",
        liveEmptyRunning = "En attente de trafic. Ouvrez un site ou une application.",
        liveLogsEmpty = "Aucune entrée pour le moment.",
        themeTitle = "Thème",
        languageTitle = "Langue",
        customDohHint = "URL DoH / DoT personnalisée",
        save = "Enregistrer",
        updateTitle = "Mises à jour",
        checkUpdates = "Vérifier",
        updateSub = "Recherche des mises à jour selon la source d’installation.",
        qrTooLarge = "Sauvegarde trop grande pour un QR code. Partagez ou copiez le JSON.",
        hotspotNoIface = "Aucun point d’accès actif. Le proxy ne se lie pas au Wi-Fi ordinaire.",
        hotspotPortLabel = "Port du proxy (1024–65535)",
        close = "Fermer",
    )
    AppLang.HI -> SieveStrings(
        lang = lang, isEn = false,
        tabHome = "होम",
        tabPacks = "पैक",
        tabApps = "ऐप",
        tabLive = "लाइव",
        tabSettings = "सेटिंग",
        connect = "कनेक्ट करें",
        stop = "रोकें",
        statusActive = "सुरक्षा चालू है",
        statusReady = "तैयार",
        slogan = "रुकावटें हटाएँ, खुलकर इंटरनेट चलाएँ।",
        heroSubIdle = "कोई रिमोट सर्वर नहीं। ट्रैफ़िक फ़ोन पर ही रहता है।",
        netGuardBadge = "नेटवर्क बदलते समय सुरक्षा चालू है",
        autoKykBadge = "छात्रावास / GSBWiFi मोड चालू है",
        metricTls = "अनब्लॉक किए गए TLS कनेक्शन",
        metricAds = "रोके गए विज्ञापन",
        metricLatency = "विलंब",
        quickControls = "त्वरित नियंत्रण",
        adBlock = "विज्ञापन अवरोधक",
        adBlockOnSub = "DNS फ़िल्टर चालू है",
        kykMode = "KYK / छात्रावास",
        kykModeOnSub = "छात्रावास मोड चालू है",
        kykModeOffSub = "सामान्य कनेक्शन",
        quicGuard = "QUIC सुरक्षा",
        quicOnSub = "TCP:443 अनिवार्य है",
        quicOffSub = "HTTP/3 की अनुमति है",
        smartAuto = "स्मार्ट ऑटो",
        smartAutoOnSub = "पहले सीधा कनेक्शन, फिर DPI बायपास",
        smartAutoOffSub = "केवल सूची",
        off = "बंद",
        last7DaysTitle = "पिछले 7 दिनों के आँकड़े",
        wifiShieldTitle = "वाई-फ़ाई और बैंकिंग सुरक्षा",
        wifiShieldAuditBtn = "इस वाई-फ़ाई की जाँच करें",
        wifiShieldAuditing = "वाई-फ़ाई की जाँच हो रही है…",
        batteryTitle = "बैटरी ऑप्टिमाइज़ेशन चालू है",
        batterySub = "Sieve को बैकग्राउंड में चलने के लिए बैटरी ऑप्टिमाइज़ेशन से छूट दें।",
        batteryBtn = "छूट दें",
        packsTitle = "पैक और विज्ञापन नियम",
        packsSub = "साइटें, पैक और विज्ञापन दिखाने या रोकने के नियम प्रबंधित करें।",
        appsTitle = "ऐप",
        appsExcludeChip = "बाहर रखें",
        appsIncludeChip = "केवल ये शामिल करें",
        appsSearchHint = "ऐप खोजें…",
        appsSystemChip = "सिस्टम ऐप",
        liveHealthTitle = "कनेक्शन की त्वरित जाँच",
        liveScanBtn = "स्कैन करें",
        liveDomainTestTitle = "साइट कनेक्शन की जाँच",
        liveTestBtn = "जाँचें",
        liveTrafficTab = "ट्रैफ़िक",
        liveLogsTab = "लॉग",
        liveEmptyIdle = "लाइव ट्रैफ़िक देखने के लिए होम से कनेक्ट करें।",
        liveEmptyRunning = "ट्रैफ़िक की प्रतीक्षा है। कोई साइट या ऐप खोलें।",
        liveLogsEmpty = "अभी कोई लॉग नहीं है।",
        themeTitle = "थीम",
        languageTitle = "भाषा",
        customDohHint = "कस्टम DoH / DoT यूआरएल",
        save = "सेव करें",
        updateTitle = "अपडेट",
        checkUpdates = "जाँचें",
        updateSub = "इंस्टॉलेशन स्रोत के अनुसार अपडेट खोजता है।",
        qrTooLarge = "बैकअप क्यूआर कोड से बड़ा है। JSON शेयर या कॉपी करें।",
        hotspotNoIface = "कोई हॉटस्पॉट चालू नहीं है। प्रॉक्सी सामान्य वाई-फ़ाई से नहीं जुड़ता।",
        hotspotPortLabel = "प्रॉक्सी पोर्ट (1024–65535)",
        close = "बंद करें",
    )
    else -> error("Built-in locale")
}

private fun AppLang.select(de: String, sl: String, es: String, zh: String,
                           pt: String, br: String, fr: String, hi: String) = when (this) {
    AppLang.DE -> de
    AppLang.SL -> sl
    AppLang.ES -> es
    AppLang.ZH -> zh
    AppLang.PT -> pt
    AppLang.PT_BR -> br
    AppLang.FR -> fr
    AppLang.HI -> hi
    else -> error("Built-in locale")
}

internal fun AppLang.translated(en: String): String = when (en) {
    "Virtual LAN / Game room" -> select("Virtuelles LAN / Spielraum", "Navidezni LAN / igralna soba", "LAN virtual / Sala de juego", "虚拟局域网 / 游戏房间", "LAN virtual / Sala de jogo", "LAN virtual / Sala de jogo", "Réseau local virtuel / Salon de jeu", "वर्चुअल LAN / गेम रूम")
    "Room name" -> select("Raumname", "Ime sobe", "Nombre de la sala", "房间名称", "Nome da sala", "Nome da sala", "Nom du salon", "रूम का नाम")
    "Game port" -> select("Spielport", "Vrata igre", "Puerto del juego", "游戏端口", "Porta do jogo", "Porta do jogo", "Port du jeu", "गेम पोर्ट")
    "Host room" -> select("Raum erstellen", "Ustvari sobo", "Crear sala", "创建房间", "Criar sala", "Criar sala", "Créer un salon", "रूम बनाएँ")
    "Invite code" -> select("Einladungscode", "Koda povabila", "Código de invitación", "邀请码", "Código de convite", "Código de convite", "Code d’invitation", "आमंत्रण कोड")
    "Join" -> select("Beitreten", "Pridruži se", "Unirse", "加入", "Entrar", "Entrar", "Rejoindre", "जुड़ें")
    "Connected peers" -> select("Verbundene Teilnehmer", "Povezani igralci", "Jugadores conectados", "在线玩家", "Jogadores ligados", "Jogadores conectados", "Joueurs connectés", "जुड़े खिलाड़ी")
    "Copy code" -> select("Code kopieren", "Kopiraj kodo", "Copiar código", "复制邀请码", "Copiar código", "Copiar código", "Copier le code", "कोड कॉपी करें")
    "Share" -> select("Teilen", "Deli", "Compartir", "分享", "Partilhar", "Compartilhar", "Partager", "शेयर करें")
    "Leave room" -> select("Raum verlassen", "Zapusti sobo", "Salir de la sala", "离开房间", "Sair da sala", "Sair da sala", "Quitter le salon", "रूम छोड़ें")
    "Cannot open room" -> select("Raum konnte nicht geöffnet werden", "Sobe ni mogoče odpreti", "No se pudo abrir la sala", "无法打开房间", "Não foi possível abrir a sala", "Não foi possível abrir a sala", "Impossible d’ouvrir le salon", "रूम नहीं खुल सका")
    "Discord access and voice (UDP)" -> select("Discord-Zugang und Sprachchat (UDP)", "Dostop do Discorda in glasovni klepet (UDP)", "Acceso y voz de Discord (UDP)", "Discord 连接与语音 (UDP)", "Acesso e voz do Discord (UDP)", "Acesso e voz do Discord (UDP)", "Accès et voix Discord (UDP)", "Discord कनेक्शन और आवाज़ (UDP)")
    "Run diagnostics" -> select("Diagnose starten", "Zaženi diagnostiko", "Ejecutar diagnóstico", "开始诊断", "Executar diagnóstico", "Executar diagnóstico", "Lancer le diagnostic", "जाँच शुरू करें")
    "Download / update Discord" -> select("Discord herunterladen / aktualisieren", "Prenesi / posodobi Discord", "Descargar / actualizar Discord", "下载或更新 Discord", "Transferir / atualizar o Discord", "Baixar / atualizar o Discord", "Télécharger / mettre à jour Discord", "Discord डाउनलोड या अपडेट करें")
    "Download failed. Opening APKMirror." -> select("Download fehlgeschlagen. APKMirror wird geöffnet.", "Prenos ni uspel. Odpiram APKMirror.", "Error de descarga. Se abrirá APKMirror.", "下载失败，正在打开 APKMirror。", "Falha na transferência. A abrir o APKMirror.", "Falha no download. Abrindo o APKMirror.", "Échec du téléchargement. Ouverture d’APKMirror.", "डाउनलोड विफल। APKMirror खुल रहा है।")
    "Installed" -> select("Installiert", "Nameščeno", "Instalada", "已安装", "Instalada", "Instalada", "Installée", "इंस्टॉल किया गया")
    "Latest version" -> select("Neueste Version", "Najnovejša različica", "Última versión", "最新版本", "Versão mais recente", "Versão mais recente", "Dernière version", "नवीनतम संस्करण")
    "Update available" -> select("Update verfügbar", "Na voljo je posodobitev", "Actualización disponible", "有可用更新", "Atualização disponível", "Atualização disponível", "Mise à jour disponible", "अपडेट उपलब्ध है")
    "Download and install" -> select("Herunterladen und installieren", "Prenesi in namesti", "Descargar e instalar", "下载并安装", "Transferir e instalar", "Baixar e instalar", "Télécharger et installer", "डाउनलोड और इंस्टॉल करें")
    "Unverified signature. Installation stopped." -> select("Signatur nicht bestätigt. Installation abgebrochen.", "Podpis ni potrjen. Namestitev ustavljena.", "Firma sin verificar. Instalación detenida.", "无法验证签名，安装已停止。", "Assinatura não verificada. Instalação interrompida.", "Assinatura não verificada. Instalação interrompida.", "Signature non vérifiée. Installation interrompue.", "हस्ताक्षर की पुष्टि नहीं हुई। इंस्टॉलेशन रोक दिया गया।")
    "Check" -> select("Prüfen", "Preveri", "Comprobar", "检查", "Verificar", "Verificar", "Vérifier", "जाँचें")
    "System" -> select("System", "Sistemski jezik", "Sistema", "跟随系统", "Sistema", "Sistema", "Système", "सिस्टम")
    "Skip" -> select("Überspringen", "Preskoči", "Omitir", "跳过", "Ignorar", "Pular", "Passer", "छोड़ें")
    "Back" -> select("Zurück", "Nazaj", "Atrás", "返回", "Voltar", "Voltar", "Retour", "पीछे")
    "Start" -> select("Los geht’s", "Začni", "Empezar", "开始", "Começar", "Começar", "Commencer", "शुरू करें")
    "Next" -> select("Weiter", "Naprej", "Siguiente", "下一步", "Seguinte", "Próximo", "Suivant", "आगे")
    "Auto DoH" -> select("Automatisches DoH", "Samodejni DoH", "DoH automático", "自动 DoH", "DoH automático", "DoH automático", "DoH automatique", "स्वचालित DoH")
    "Custom DoH" -> select("Eigenes DoH", "DoH po meri", "DoH personalizado", "自定义 DoH", "DoH personalizado", "DoH personalizado", "DoH personnalisé", "कस्टम DoH")
    "Eduroam mode · Local AdBlock on" -> select("Eduroam · Lokaler Werbeblocker aktiv", "Eduroam · Lokalno blokiranje oglasov", "Eduroam · Bloqueo local activo", "Eduroam · 本地广告拦截已开启", "Eduroam · Bloqueio local ativo", "Eduroam · Bloqueio local ativo", "Eduroam · Blocage local actif", "Eduroam · स्थानीय विज्ञापन रोकथाम चालू")
    "Untrusted Wi-Fi · Bank Shield on" -> select("Unbekanntes WLAN · Bankschutz aktiv", "Neznan Wi-Fi · Bančna zaščita deluje", "Wifi no fiable · Protección bancaria activa", "不受信任的 Wi-Fi · 银行防护已开启", "Wi-Fi não fiável · Proteção bancária ativa", "Wi-Fi não confiável · Proteção bancária ativa", "Wi-Fi non fiable · Protection bancaire active", "अविश्वसनीय वाई-फ़ाई · बैंक सुरक्षा चालू")
    "Social Media Crisis Mode (1-Tap)" -> select("Krisenmodus für soziale Medien (1 Tipp)", "Krizni način za družbena omrežja (1 dotik)", "Modo de crisis para redes sociales (1 toque)", "社交媒体应急模式（一键）", "Modo de crise para redes sociais (1 toque)", "Modo de crise para redes sociais (1 toque)", "Mode de crise des réseaux sociaux (1 geste)", "सोशल मीडिया संकट मोड (एक टैप)")
    "Eduroam / Campus Gaming Mode" -> select("Eduroam / Campus-Spielmodus", "Eduroam / Igranje v kampusu", "Eduroam / Juegos en el campus", "Eduroam / 校园游戏模式", "Eduroam / Jogos no campus", "Eduroam / Jogos no campus", "Eduroam / Jeux sur le campus", "Eduroam / कैंपस गेमिंग मोड")
    "↓ Download" -> select("↓ Download", "↓ Prejemanje", "↓ Descarga", "↓ 下载", "↓ Receção", "↓ Download", "↓ Réception", "↓ डाउनलोड")
    "↑ Upload" -> select("↑ Upload", "↑ Pošiljanje", "↑ Subida", "↑ 上传", "↑ Envio", "↑ Upload", "↑ Envoi", "↑ अपलोड")
    "Idle" -> select("Inaktiv", "V mirovanju", "En espera", "空闲", "Em espera", "Em espera", "En attente", "निष्क्रिय")
    "Session Uptime" -> select("Sitzungsdauer", "Trajanje seje", "Duración de la sesión", "本次连接时长", "Duração da sessão", "Duração da sessão", "Durée de session", "सत्र अवधि")
    "New Domain Group" -> select("Neue Domaingruppe", "Nova skupina domen", "Nuevo grupo de dominios", "新建域名组", "Novo grupo de domínios", "Novo grupo de domínios", "Nouveau groupe de domaines", "नया डोमेन समूह")
    "Edit Domain Group" -> select("Domaingruppe bearbeiten", "Uredi skupino domen", "Editar grupo de dominios", "编辑域名组", "Editar grupo de domínios", "Editar grupo de domínios", "Modifier le groupe de domaines", "डोमेन समूह संपादित करें")
    "Group Name" -> select("Gruppenname", "Ime skupine", "Nombre del grupo", "组名", "Nome do grupo", "Nome do grupo", "Nom du groupe", "समूह का नाम")
    "e.g. Work Sites" -> select("z. B. Arbeit", "npr. službene strani", "p. ej., Trabajo", "例如工作网站", "Ex. Trabalho", "Ex. Trabalho", "Ex. Travail", "जैसे काम की साइटें")
    "Note (optional)" -> select("Notiz (optional)", "Opomba (neobvezno)", "Nota (opcional)", "备注（可选）", "Nota (opcional)", "Nota (opcional)", "Note (facultative)", "नोट (वैकल्पिक)")
    "Cancel" -> select("Abbrechen", "Prekliči", "Cancelar", "取消", "Cancelar", "Cancelar", "Annuler", "रद्द करें")
    "Add" -> select("Hinzufügen", "Dodaj", "Añadir", "添加", "Adicionar", "Adicionar", "Ajouter", "जोड़ें")
    "+ Group" -> select("+ Gruppe", "+ Skupina", "+ Grupo", "+ 分组", "+ Grupo", "+ Grupo", "+ Groupe", "+ समूह")
    "domains" -> select("Domains", "domene", "dominios", "域名", "domínios", "domínios", "domaines", "डोमेन")
    "Edit" -> select("Bearbeiten", "Uredi", "Editar", "编辑", "Editar", "Editar", "Modifier", "संपादित करें")
    "Delete" -> select("Löschen", "Izbriši", "Eliminar", "删除", "Eliminar", "Excluir", "Supprimer", "हटाएँ")
    "Remove" -> select("Entfernen", "Odstrani", "Quitar", "移除", "Remover", "Remover", "Retirer", "निकालें")
    "Shield" -> select("Schutz", "Zaščita", "Protección", "防护", "Proteção", "Proteção", "Protection", "सुरक्षा")
    "Refresh" -> select("Aktualisieren", "Osveži", "Actualizar", "刷新", "Atualizar", "Atualizar", "Actualiser", "रीफ़्रेश करें")
    "Reset" -> select("Zurücksetzen", "Ponastavi", "Restablecer", "重置", "Repor", "Redefinir", "Réinitialiser", "रीसेट करें")
    "Reset All" -> select("Alles zurücksetzen", "Ponastavi vse", "Restablecer todo", "全部重置", "Repor tudo", "Redefinir tudo", "Tout réinitialiser", "सभी रीसेट करें")
    "Test DPI Strategy" -> select("DPI-Strategie testen", "Preizkusi strategijo DPI", "Probar estrategia DPI", "测试 DPI 策略", "Testar estratégia DPI", "Testar estratégia DPI", "Tester la stratégie DPI", "DPI रणनीति जाँचें")
    "Add to Custom DPI List" -> select("Zur eigenen DPI-Liste hinzufügen", "Dodaj na seznam DPI po meri", "Añadir a la lista DPI personalizada", "添加至自定义 DPI 列表", "Adicionar à lista DPI personalizada", "Adicionar à lista DPI personalizada", "Ajouter à la liste DPI personnalisée", "कस्टम DPI सूची में जोड़ें")
    "Exempt from AdBlock (Allow)" -> select("Werbung zulassen", "Dovoli oglase", "Permitir anuncios", "允许广告", "Permitir anúncios", "Permitir anúncios", "Autoriser les publicités", "विज्ञापन की अनुमति दें")
    "Add to Custom AdBlock List" -> select("Zur Werbesperrliste hinzufügen", "Dodaj na seznam za blokiranje oglasov", "Añadir a la lista de bloqueo de anuncios", "加入广告拦截列表", "Adicionar à lista de bloqueio de anúncios", "Adicionar à lista de bloqueio de anúncios", "Ajouter à la liste de blocage publicitaire", "विज्ञापन अवरोध सूची में जोड़ें")
    "Timeout" -> select("Zeitüberschreitung", "Čas je potekel", "Tiempo agotado", "超时", "Tempo esgotado", "Tempo esgotado", "Délai dépassé", "समय समाप्त")
    "Missing CDN Catcher (Last 30s)" -> select("Fehlende CDNs (letzte 30 s)", "Manjkajoči CDN-ji (zadnjih 30 s)", "CDN faltantes (últimos 30 s)", "检测缺失的 CDN（最近 30 秒）", "CDN em falta (últimos 30 s)", "CDNs ausentes (últimos 30 s)", "CDN manquants (30 dernières secondes)", "छूटे हुए CDN (पिछले 30 सेकंड)")
    "Added" -> select("Hinzugefügt", "Dodano", "Añadido", "已添加", "Adicionado", "Adicionado", "Ajouté", "जोड़ा गया")
    "Manage" -> select("Verwalten", "Upravljaj", "Gestionar", "管理", "Gerir", "Gerenciar", "Gérer", "प्रबंधित करें")
    "Clear" -> select("Leeren", "Počisti", "Limpiar", "清空", "Limpar", "Limpar", "Effacer", "साफ़ करें")
    "Import Settings Backup" -> select("Einstellungen importieren", "Uvozi varnostno kopijo nastavitev", "Importar copia de ajustes", "导入设置备份", "Importar cópia das definições", "Importar backup das configurações", "Importer la sauvegarde des paramètres", "सेटिंग बैकअप आयात करें")
    "Paste Sieve JSON backup here..." -> select("Sieve-JSON hier einfügen…", "Prilepi kopijo Sieve JSON…", "Pega aquí la copia JSON de Sieve…", "在此粘贴 Sieve JSON 备份…", "Cole aqui a cópia JSON do Sieve…", "Cole o backup JSON do Sieve aqui…", "Coller ici la sauvegarde JSON de Sieve…", "Sieve JSON बैकअप यहाँ पेस्ट करें…")
    "Invalid Sieve JSON format." -> select("Ungültiges Sieve-JSON-Format.", "Neveljavna oblika JSON za Sieve.", "Formato JSON de Sieve no válido.", "Sieve JSON 格式无效。", "Formato JSON do Sieve inválido.", "Formato JSON do Sieve inválido.", "Format JSON Sieve incorrect.", "Sieve JSON प्रारूप अमान्य है।")
    "Restore" -> select("Wiederherstellen", "Obnovi", "Restaurar", "恢复", "Restaurar", "Restaurar", "Restaurer", "बहाल करें")
    "Settings Sync QR Code" -> select("QR-Code zum Synchronisieren", "Koda QR za sinhronizacijo nastavitev", "QR de sincronización de ajustes", "设置同步二维码", "Código QR de sincronização", "QR Code de sincronização", "Code QR de synchronisation", "सेटिंग सिंक क्यूआर कोड")
    "Settings QR" -> select("Einstellungs-QR", "QR nastavitev", "QR de ajustes", "设置二维码", "QR das definições", "QR das configurações", "QR des paramètres", "सेटिंग क्यूआर")
    "Black & Gold" -> select("Schwarz und Gold", "Črna in zlata", "Negro y dorado", "黑金", "Preto e dourado", "Preto e dourado", "Noir et or", "काला और सुनहरा")
    "Dark Blue" -> select("Dunkelblau", "Temno modra", "Azul oscuro", "深蓝", "Azul escuro", "Azul escuro", "Bleu foncé", "गहरा नीला")
    "Light" -> select("Hell", "Svetla", "Claro", "浅色", "Claro", "Claro", "Clair", "हल्का")
    "Emerald" -> select("Smaragd", "Smaragdna", "Esmeralda", "翡翠绿", "Esmeralda", "Esmeralda", "Émeraude", "पन्ना")
    "Crimson" -> select("Karminrot", "Škrlatna", "Carmesí", "绯红", "Carmesim", "Carmesim", "Cramoisi", "गहरा लाल")
    "Violet" -> select("Violett", "Vijolična", "Violeta", "紫罗兰", "Violeta", "Violeta", "Violet", "बैंगनी")
    "Ocean" -> select("Ozean", "Ocean", "Océano", "海洋", "Oceano", "Oceano", "Océan", "समुद्र")
    "Sunset" -> select("Sonnenuntergang", "Sončni zahod", "Atardecer", "日落", "Pôr do sol", "Pôr do sol", "Coucher de soleil", "सूर्यास्त")
    "Wi-Fi name (e.g. Home_WiFi)" -> select("WLAN-Name (z. B. Zuhause)", "Ime omrežja Wi-Fi (npr. Dom)", "Nombre wifi (p. ej., Casa)", "Wi-Fi 名称（例如家庭网络）", "Nome da rede Wi-Fi (ex. Casa)", "Nome do Wi-Fi (ex. Casa)", "Nom du Wi-Fi (ex. Maison)", "वाई-फ़ाई नाम (जैसे घर)")
    "Add current Wi-Fi as trusted" -> select("Diesem WLAN vertrauen", "Zaupaj trenutnemu omrežju Wi-Fi", "Confiar en esta wifi", "信任当前 Wi-Fi", "Confiar nesta rede Wi-Fi", "Confiar nesta rede Wi-Fi", "Approuver ce Wi-Fi", "इस वाई-फ़ाई पर भरोसा करें")
    "Public Wi-Fi Shield" -> select("Schutz in öffentlichen WLANs", "Zaščita javnih omrežij Wi-Fi", "Protección en wifi pública", "公共 Wi-Fi 防护", "Proteção em Wi-Fi público", "Proteção em Wi-Fi público", "Protection Wi-Fi public", "सार्वजनिक वाई-फ़ाई सुरक्षा")
    "Encrypted DNS for Banks" -> select("Verschlüsseltes DNS für Banken", "Šifrirani DNS za banke", "DNS cifrado para bancos", "银行加密 DNS", "DNS cifrado para bancos", "DNS criptografado para bancos", "DNS chiffré pour les banques", "बैंकों के लिए एन्क्रिप्टेड DNS")
    "Block Unencrypted HTTP:80" -> select("Unverschlüsseltes HTTP:80 blockieren", "Blokiraj nešifrirani HTTP:80", "Bloquear HTTP:80 sin cifrar", "拦截未加密的 HTTP:80", "Bloquear HTTP:80 não cifrado", "Bloquear HTTP:80 sem criptografia", "Bloquer HTTP:80 non chiffré", "बिना एन्क्रिप्शन वाला HTTP:80 रोकें")
    "Custom Tunnel (Optional)" -> select("Eigener Tunnel (optional)", "Tunel po meri (neobvezno)", "Túnel personalizado (opcional)", "自定义隧道（可选）", "Túnel personalizado (opcional)", "Túnel personalizado (opcional)", "Tunnel personnalisé (facultatif)", "कस्टम टनल (वैकल्पिक)")
    "Enable BYO Privacy Tunnel" -> select("Eigenen Privatsphäre-Tunnel aktivieren", "Omogoči lasten zasebni tunel", "Activar túnel privado propio", "启用自备隐私隧道", "Ativar túnel privado próprio", "Ativar túnel privado próprio", "Activer son propre tunnel privé", "अपनी निजी टनल चालू करें")
    "Off (local DPI + DoH mode)" -> select("Aus (lokales DPI + DoH)", "Izklopljeno (lokalni DPI + DoH)", "Desactivado (DPI local + DoH)", "关闭（本地 DPI + DoH）", "Desativado (DPI local + DoH)", "Desativado (DPI local + DoH)", "Désactivé (DPI local + DoH)", "बंद (स्थानीय DPI + DoH)")
    "Tunnel Routing Mode" -> select("Tunnel-Routing", "Usmerjanje skozi tunel", "Enrutamiento del túnel", "隧道路由模式", "Encaminhamento do túnel", "Roteamento do túnel", "Routage du tunnel", "टनल रूटिंग मोड")
    "All Except e-Gov" -> select("Alle außer e-Gov", "Vse razen e-Gov", "Todo excepto e-Gov", "除 e-Gov 外全部", "Tudo exceto e-Gov", "Tudo exceto e-Gov", "Tout sauf e-Gov", "e-Gov को छोड़कर सभी")
    "Banks Only" -> select("Nur Banken", "Samo banke", "Solo bancos", "仅银行", "Apenas bancos", "Apenas bancos", "Banques uniquement", "केवल बैंक")
    "DPI Fallback Only" -> select("Nur bei DPI-Fehlern", "Samo ob napaki DPI", "Solo si falla DPI", "仅在 DPI 失败时", "Só se o DPI falhar", "Só se o DPI falhar", "Seulement si le DPI échoue", "केवल DPI विफल होने पर")
    "Test Tunnel" -> select("Tunnel testen", "Preizkusi tunel", "Probar túnel", "测试隧道", "Testar túnel", "Testar túnel", "Tester le tunnel", "टनल जाँचें")
    "Automation, Notifications & Tunnel" -> select("Automatik, Benachrichtigungen und Tunnel", "Avtomatizacija, obvestila in tunel", "Automatización, avisos y túnel", "自动化、通知和隧道", "Automação, notificações e túnel", "Automação, notificações e túnel", "Automatisation, notifications et tunnel", "ऑटोमेशन, सूचनाएँ और टनल")
    "Auto-Start on Boot" -> select("Beim Einschalten starten", "Samodejni zagon ob vklopu", "Iniciar al encender", "开机自启", "Iniciar ao ligar", "Iniciar ao ligar", "Démarrage automatique", "फ़ोन चालू होने पर शुरू करें")
    "Dual-Stack IPv6 Support" -> select("IPv6-Dual-Stack", "Podpora za dvojni sklad IPv6", "Compatibilidad con doble pila IPv6", "IPv6 双栈支持", "Pilha dupla IPv6", "Pilha dupla IPv6", "Double pile IPv6", "IPv6 डुअल स्टैक समर्थन")
    "Show Status Notification" -> select("Statusmeldung anzeigen", "Prikaži obvestilo o stanju", "Mostrar aviso de estado", "显示状态通知", "Mostrar notificação de estado", "Mostrar notificação de status", "Afficher la notification d’état", "स्थिति की सूचना दिखाएँ")
    "Open Always-On VPN Settings" -> select("Einstellungen für dauerhaftes VPN", "Nastavitve stalne povezave VPN", "Ajustes de VPN siempre activa", "打开始终开启 VPN 设置", "Definições de VPN sempre ativa", "Configurações de VPN sempre ativa", "Paramètres du VPN permanent", "हमेशा चालू VPN सेटिंग खोलें")
    "Auto" -> select("Automatisch", "Samodejno", "Automático", "自动", "Automático", "Automático", "Automatique", "स्वचालित")
    "Per-Network ISP Profile" -> select("Anbieterprofil je Netz", "Profil ponudnika po omrežju", "Perfil de proveedor por red", "按网络设置运营商", "Perfil de operador por rede", "Perfil de provedor por rede", "Profil opérateur par réseau", "प्रति नेटवर्क ISP प्रोफ़ाइल")
    "Wi-Fi Network ISP Profile" -> select("WLAN-Anbieterprofil", "Profil ponudnika Wi-Fi", "Perfil de proveedor wifi", "Wi-Fi 运营商配置", "Operador Wi-Fi", "Provedor Wi-Fi", "Opérateur Wi-Fi", "वाई-फ़ाई ISP प्रोफ़ाइल")
    "4.5G / 5G Mobile Data ISP Profile" -> select("Mobilfunkprofil 4.5G / 5G", "Mobilni operater 4.5G / 5G", "Operador móvil 4.5G / 5G", "4.5G / 5G 移动运营商配置", "Operador móvel 4.5G / 5G", "Operadora móvel 4.5G / 5G", "Opérateur mobile 4.5G / 5G", "4.5G / 5G मोबाइल ISP प्रोफ़ाइल")
    "Cellular → Hotspot" -> select("Mobilfunk → Hotspot", "Mobilno → dostopna točka", "Datos móviles → Punto de acceso", "移动数据 → 热点", "Dados móveis → Hotspot", "Dados móveis → Roteador", "Réseau mobile → Point d’accès", "मोबाइल → हॉटस्पॉट")
    "Copy IP:Port" -> select("IP:Port kopieren", "Kopiraj IP:vrata", "Copiar IP:puerto", "复制 IP:端口", "Copiar IP:porta", "Copiar IP:porta", "Copier IP:port", "IP:पोर्ट कॉपी करें")
    "Copy PAC" -> select("PAC kopieren", "Kopiraj PAC", "Copiar PAC", "复制 PAC", "Copiar PAC", "Copiar PAC", "Copier PAC", "PAC कॉपी करें")
    "DPI Bypass Mode" -> select("DPI-Umgehungsmodus", "Način obhoda DPI", "Modo de evasión de DPI", "DPI 绕过模式", "Modo de contorno de DPI", "Modo de contorno de DPI", "Mode de contournement DPI", "DPI बायपास मोड")
    "Turbo (Fast)" -> select("Turbo (schnell)", "Turbo (hitro)", "Turbo (rápido)", "极速（快速）", "Turbo (rápido)", "Turbo (rápido)", "Turbo (rapide)", "टर्बो (तेज़)")
    "Balanced (Recommended)" -> select("Ausgewogen (empfohlen)", "Uravnoteženo (priporočeno)", "Equilibrado (recomendado)", "均衡（推荐）", "Equilibrado (recomendado)", "Equilibrado (recomendado)", "Équilibré (recommandé)", "संतुलित (अनुशंसित)")
    "Strong (OOB)" -> select("Stark (OOB)", "Močno (OOB)", "Fuerte (OOB)", "强力 (OOB)", "Forte (OOB)", "Forte (OOB)", "Renforcé (OOB)", "शक्तिशाली (OOB)")
    "Encrypted DNS (DoH)" -> select("Verschlüsseltes DNS (DoH)", "Šifrirani DNS (DoH)", "DNS cifrado (DoH)", "加密 DNS (DoH)", "DNS cifrado (DoH)", "DNS criptografado (DoH)", "DNS chiffré (DoH)", "एन्क्रिप्टेड DNS (DoH)")
    "Custom DoH / DoT" -> select("Eigenes DoH / DoT", "DoH / DoT po meri", "DoH / DoT personalizado", "自定义 DoH / DoT", "DoH / DoT personalizado", "DoH / DoT personalizado", "DoH / DoT personnalisé", "कस्टम DoH / DoT")
    "Split-DNS Local Suffixes" -> select("Lokale Split-DNS-Suffixe", "Lokalne pripone razdeljenega DNS", "Sufijos locales de DNS dividido", "分流 DNS 本地后缀", "Sufixos locais de DNS dividido", "Sufixos locais de DNS dividido", "Suffixes locaux du DNS fractionné", "स्प्लिट DNS के स्थानीय प्रत्यय")
    "Reset to Defaults" -> select("Standardwerte wiederherstellen", "Povrni privzete vrednosti", "Restablecer valores predeterminados", "恢复默认设置", "Repor predefinições", "Restaurar padrões", "Rétablir les valeurs par défaut", "डिफ़ॉल्ट बहाल करें")
    "Backup & Sync" -> select("Sicherung und Synchronisierung", "Varnostna kopija in sinhronizacija", "Copia y sincronización", "备份与同步", "Cópia e sincronização", "Backup e sincronização", "Sauvegarde et synchronisation", "बैकअप और सिंक")
    "Export (JSON)" -> select("Exportieren (JSON)", "Izvozi (JSON)", "Exportar (JSON)", "导出 (JSON)", "Exportar (JSON)", "Exportar (JSON)", "Exporter (JSON)", "निर्यात (JSON)")
    "Import (JSON)" -> select("Importieren (JSON)", "Uvozi (JSON)", "Importar (JSON)", "导入 (JSON)", "Importar (JSON)", "Importar (JSON)", "Importer (JSON)", "आयात (JSON)")
    "Copy" -> select("Kopieren", "Kopiraj", "Copiar", "复制", "Copiar", "Copiar", "Copier", "कॉपी करें")
    "QR Code" -> select("QR-Code", "Koda QR", "Código QR", "二维码", "Código QR", "QR Code", "Code QR", "क्यूआर कोड")
    "Paste JSON" -> select("JSON einfügen", "Prilepi JSON", "Pegar JSON", "粘贴 JSON", "Colar JSON", "Colar JSON", "Coller JSON", "JSON पेस्ट करें")
    "Update" -> select("Aktualisieren", "Posodobi", "Actualizar", "更新", "Atualizar", "Atualizar", "Mettre à jour", "अपडेट करें")
    "Install APK" -> select("APK installieren", "Namesti APK", "Instalar APK", "安装 APK", "Instalar APK", "Instalar APK", "Installer l’APK", "APK इंस्टॉल करें")
    "Open Page" -> select("Seite öffnen", "Odpri stran", "Abrir página", "打开页面", "Abrir página", "Abrir página", "Ouvrir la page", "पेज खोलें")
    "Disable Battery Restriction" -> select("Akkueinschränkung aufheben", "Odstrani omejitev baterije", "Quitar restricción de batería", "取消电池限制", "Remover restrição de bateria", "Remover restrição de bateria", "Retirer la restriction de batterie", "बैटरी पाबंदी हटाएँ")
    "Battery Exempt Active" -> select("Akkuausnahme aktiv", "Izjema za baterijo deluje", "Sin límite de batería", "已解除电池限制", "Sem restrição de bateria", "Sem restrição de bateria", "Batterie sans restriction", "बैटरी छूट चालू")
    "App Tour" -> select("App-Rundgang", "Predstavitev aplikacije", "Guía de la aplicación", "应用导览", "Guia da aplicação", "Guia do aplicativo", "Visite guidée", "ऐप परिचय")
    "Privacy-Focused Diagnostic Logs" -> select("Datensparsame Diagnoseprotokolle", "Zasebni diagnostični dnevniki", "Registros de diagnóstico privados", "隐私诊断日志", "Registos de diagnóstico privados", "Registros de diagnóstico privados", "Journaux de diagnostic privés", "निजी डायग्नोस्टिक लॉग")
    "Detailed Diagnostic Logging" -> select("Detaillierte Diagnoseprotokolle", "Podrobni diagnostični dnevniki", "Registro detallado", "详细诊断日志", "Registo detalhado", "Registro detalhado", "Diagnostic détaillé", "विस्तृत जाँच लॉग")
    "Write error" -> select("Schreibfehler", "Napaka pisanja", "Error de escritura", "写入错误", "Erro de escrita", "Erro de gravação", "Erreur d’écriture", "लिखने में त्रुटि")
    "View Past Days' Logs" -> select("Frühere Protokolle anzeigen", "Poglej dnevnike prejšnjih dni", "Ver registros anteriores", "查看历史日志", "Ver registos anteriores", "Ver registros anteriores", "Voir les anciens journaux", "पिछले लॉग देखें")
    "Share Report" -> select("Bericht teilen", "Deli poročilo", "Compartir informe", "分享报告", "Partilhar relatório", "Compartilhar relatório", "Partager le rapport", "रिपोर्ट शेयर करें")
    "Mark Issue" -> select("Problem markieren", "Označi težavo", "Marcar problema", "标记问题", "Marcar problema", "Marcar problema", "Signaler un problème", "समस्या चिह्नित करें")
    "Save .txt" -> select("Als .txt speichern", "Shrani .txt", "Guardar .txt", "保存 .txt", "Guardar .txt", "Salvar .txt", "Enregistrer .txt", ".txt सेव करें")
    "Short note (optional)" -> select("Kurze Notiz (optional)", "Kratka opomba (neobvezno)", "Nota breve (opcional)", "简短备注（可选）", "Nota breve (opcional)", "Nota curta (opcional)", "Note courte (facultative)", "छोटा नोट (वैकल्पिक)")
    "Save Marker" -> select("Markierung speichern", "Shrani oznako", "Guardar marca", "保存标记", "Guardar marcador", "Salvar marcador", "Enregistrer le repère", "चिह्न सेव करें")
    "Clear All Diagnostic Logs?" -> select("Alle Diagnoseprotokolle löschen?", "Počistim vse diagnostične dnevnike?", "¿Borrar todos los registros de diagnóstico?", "清除所有诊断日志？", "Limpar registos de diagnóstico?", "Limpar registros de diagnóstico?", "Effacer tous les journaux de diagnostic ?", "सभी जाँच लॉग साफ़ करें?")
    "Diagnostic Logs (Private)" -> select("Diagnoseprotokolle (privat)", "Diagnostični dnevniki (zasebno)", "Registros de diagnóstico (privados)", "诊断日志（私密）", "Registos de diagnóstico (privados)", "Registros de diagnóstico (privados)", "Journaux de diagnostic (privés)", "जाँच लॉग (निजी)")
    "No diagnostic log files yet." -> select("Noch keine Diagnoseprotokolle.", "Diagnostičnih dnevnikov še ni.", "Aún no hay registros.", "暂无诊断日志。", "Ainda não há registos.", "Ainda não há registros.", "Aucun journal pour le moment.", "अभी जाँच लॉग नहीं हैं।")
    "days" -> select("Tage", "dni", "días", "天", "dias", "dias", "jours", "दिन")
    "← Scroll →" -> select("← Scrollen →", "← Pomik →", "← Desplazar →", "← 滚动 →", "← Deslocar →", "← Rolar →", "← Défiler →", "← स्क्रॉल करें →")
    "Today" -> select("Heute", "Danes", "Hoy", "今天", "Hoje", "Hoje", "Aujourd’hui", "आज")
    "Yesterday" -> select("Gestern", "Včeraj", "Ayer", "昨天", "Ontem", "Ontem", "Hier", "कल")
    "‹ Prev" -> select("‹ Zurück", "‹ Prejšnji", "‹ Anterior", "‹ 上一页", "‹ Anterior", "‹ Anterior", "‹ Précédent", "‹ पिछला")
    "Next ›" -> select("Weiter ›", "Naslednji ›", "Siguiente ›", "下一页 ›", "Seguinte ›", "Próximo ›", "Suivant ›", "अगला ›")
    "Share Day" -> select("Tag teilen", "Deli dan", "Compartir día", "分享当天日志", "Partilhar dia", "Compartilhar dia", "Partager la journée", "दिन का लॉग शेयर करें")
    "Share Full Report" -> select("Gesamtbericht teilen", "Deli celotno poročilo", "Compartir informe completo", "分享完整报告", "Partilhar relatório completo", "Compartilhar relatório completo", "Partager le rapport complet", "पूरी रिपोर्ट शेयर करें")
    "Copy Page" -> select("Seite kopieren", "Kopiraj stran", "Copiar página", "复制页面", "Copiar página", "Copiar página", "Copier la page", "पेज कॉपी करें")
    "Clear All" -> select("Alles leeren", "Počisti vse", "Borrar todo", "全部清除", "Limpar tudo", "Limpar tudo", "Tout effacer", "सब साफ़ करें")
    "● Ads" -> select("● Werbung", "● Oglasi", "● Anuncios", "● 广告", "● Anúncios", "● Anúncios", "● Publicités", "● विज्ञापन")
    "Installed via Google Play. Updates are managed automatically by the Play Store." -> select("Über Google Play installiert. Der Play Store verwaltet Updates automatisch.", "Nameščeno iz Google Play. Trgovina samodejno posodablja aplikacijo.", "Instalada desde Google Play. Play Store gestiona las actualizaciones automáticamente.", "通过 Google Play 安装，由 Play 商店自动更新。", "Instalada pelo Google Play, que gere as atualizações automaticamente.", "Instalado pelo Google Play, que gerencia as atualizações automaticamente.", "Installation via Google Play. Le Play Store gère automatiquement les mises à jour.", "Google Play से इंस्टॉल किया गया। Play Store अपने आप अपडेट करता है।")
    "Installed via Huawei AppGallery. Updates are managed by AppGallery." -> select("Installation und Updates über Huawei AppGallery.", "Namestitev in posodobitve prek Huawei AppGallery.", "Instalación y actualizaciones mediante Huawei AppGallery.", "由华为应用市场安装和更新。", "Instalação e atualizações pela Huawei AppGallery.", "Instalação e atualizações pela Huawei AppGallery.", "Installation et mises à jour via Huawei AppGallery.", "इंस्टॉलेशन और अपडेट Huawei AppGallery से होते हैं।")
    "Installed via Samsung Galaxy Store. Updates are managed by Galaxy Store." -> select("Installation und Updates über Samsung Galaxy Store.", "Namestitev in posodobitve prek Samsung Galaxy Store.", "Instalación y actualizaciones mediante Samsung Galaxy Store.", "由三星 Galaxy Store 安装和更新。", "Instalação e atualizações pela Samsung Galaxy Store.", "Instalação e atualizações pela Samsung Galaxy Store.", "Installation et mises à jour via Samsung Galaxy Store.", "इंस्टॉलेशन और अपडेट Samsung Galaxy Store से होते हैं।")
    "App Updates" -> select("App-Updates", "Posodobitve aplikacije", "Actualizaciones de la app", "应用更新", "Atualizações da aplicação", "Atualizações do aplicativo", "Mises à jour de l’appli", "ऐप अपडेट")
    "Notifies when a new Sieve NetTools release is published on GitHub." -> select("Meldet neue Sieve NetTools-Versionen auf GitHub.", "Obvesti o novih izdajah Sieve NetTools na GitHubu.", "Avisa de nuevas versiones de Sieve NetTools en GitHub.", "在 GitHub 发布新版 Sieve NetTools 时通知。", "Avisa quando há versões novas do Sieve NetTools no GitHub.", "Avisa sobre novas versões do Sieve NetTools no GitHub.", "Signale les nouvelles versions de Sieve NetTools sur GitHub.", "GitHub पर Sieve NetTools के नए संस्करण की सूचना देता है।")
    "Sieve Update Available (v@0)" -> select("Sieve-Update verfügbar (v@0)", "Na voljo je Sieve v@0", "Actualización de Sieve disponible (v@0)", "Sieve 有新版本 (v@0)", "Atualização do Sieve disponível (v@0)", "Atualização do Sieve disponível (v@0)", "Mise à jour de Sieve disponible (v@0)", "Sieve अपडेट उपलब्ध (v@0)")
    "A new version (v@0) is available. Tap to download and install directly in-app." -> select("Tippe hier, um v@0 in der App herunterzuladen und zu installieren.", "Tapni za prenos in namestitev v@0 v aplikaciji.", "Toca para descargar e instalar v@0 desde la app.", "点按即可在应用内下载并安装 v@0。", "Toque para transferir e instalar a v@0 na aplicação.", "Toque para baixar e instalar a v@0 no aplicativo.", "Touchez pour télécharger et installer la v@0 dans l’appli.", "ऐप से v@0 डाउनलोड और इंस्टॉल करने के लिए टैप करें।")
    "No valid APK download link found." -> select("Kein gültiger APK-Link gefunden.", "Ni veljavne povezave za APK.", "No hay enlace válido al APK.", "未找到有效的 APK 下载链接。", "Ligação APK inválida.", "Link de APK inválido.", "Aucun lien APK valide.", "मान्य APK लिंक नहीं मिला।")
    "Could not connect to server. Check your connection and try again." -> select("Server nicht erreichbar. Verbindung prüfen und erneut versuchen.", "Strežnik ni dosegljiv. Preveri povezavo in poskusi znova.", "Servidor inaccesible. Comprueba la conexión y vuelve a intentarlo.", "无法连接服务器，请检查网络后重试。", "Servidor inacessível. Verifique a ligação e tente novamente.", "Servidor inacessível. Verifique a conexão e tente novamente.", "Serveur inaccessible. Vérifiez la connexion et réessayez.", "सर्वर नहीं मिला। कनेक्शन जाँचकर फिर कोशिश करें।")
    "APK file exceeds expected size limit." -> select("APK größer als erwartet.", "APK je večji od pričakovanega.", "El APK supera el tamaño previsto.", "APK 超出预期大小。", "O APK excede o tamanho previsto.", "O APK excede o tamanho previsto.", "APK plus grand que prévu.", "APK अपेक्षित आकार से बड़ा है।")
    "Download exceeded size limit." -> select("Download zu groß.", "Prenos presega omejitev.", "La descarga supera el límite.", "下载超出大小限制。", "Transferência demasiado grande.", "Download acima do limite.", "Limite de téléchargement dépassée.", "डाउनलोड आकार सीमा से बड़ा है।")
    "Downloaded file is not a valid APK." -> select("Ungültige APK-Datei.", "Neveljavna datoteka APK.", "El archivo no es un APK válido.", "下载的 APK 无效。", "Ficheiro APK inválido.", "Arquivo APK inválido.", "Fichier APK non valide.", "डाउनलोड की गई APK अमान्य है।")
    "APK integrity check (SHA-256) failed. Please try again." -> select("APK-Prüfung (SHA-256) fehlgeschlagen. Erneut versuchen.", "Preverjanje APK (SHA-256) ni uspelo. Poskusi znova.", "Error al verificar el APK (SHA-256). Vuelve a intentarlo.", "APK 完整性验证 (SHA-256) 失败，请重试。", "Falha na verificação do APK (SHA-256). Tente novamente.", "Falha na verificação do APK (SHA-256). Tente novamente.", "Échec de la vérification APK (SHA-256). Réessayez.", "APK जाँच (SHA-256) विफल। फिर कोशिश करें।")
    "Download interrupted. Please try again." -> select("Download unterbrochen. Erneut versuchen.", "Prenos prekinjen. Poskusi znova.", "Descarga interrumpida. Inténtalo de nuevo.", "下载中断，请重试。", "Transferência interrompida. Tente novamente.", "Download interrompido. Tente novamente.", "Téléchargement interrompu. Réessayez.", "डाउनलोड रुक गया। फिर कोशिश करें।")
    "Could not reach GitHub release info. Check your connection or open Releases." -> select("GitHub nicht erreichbar. Verbindung prüfen oder Releases öffnen.", "GitHub ni dosegljiv. Preveri povezavo ali odpri Releases.", "No se pudo consultar GitHub. Comprueba la conexión o abre Releases.", "无法获取 GitHub 版本信息，请检查连接或打开发布页。", "GitHub inacessível. Verifique a ligação ou abra Releases.", "GitHub inacessível. Verifique a conexão ou abra Releases.", "GitHub inaccessible. Vérifiez la connexion ou ouvrez Releases.", "GitHub नहीं खुला। कनेक्शन जाँचें या Releases खोलें।")
    "No published GitHub release found yet." -> select("Noch keine Version auf GitHub.", "Na GitHubu še ni izdaje.", "No hay versiones en GitHub.", "GitHub 暂无发布版本。", "Sem versões no GitHub.", "Sem versões no GitHub.", "Aucune version sur GitHub.", "GitHub पर कोई संस्करण नहीं है।")
    "New version available: v@0 (current: v@1). Tap Update to download and install directly in-app." -> select("Neu v@0 (installiert v@1). Zum Installieren auf „Aktualisieren“ tippen.", "Nova v@0 (trenutna v@1). Za namestitev tapni Posodobi.", "Nueva v@0 (actual v@1). Toca Actualizar para instalarla.", "新版本 v@0（当前 v@1）。点按更新即可下载安装。", "Nova v@0 (atual v@1). Toque em Atualizar para instalar.", "Nova v@0 (atual v@1). Toque em Atualizar para instalar.", "Nouvelle v@0 (actuelle v@1). Touchez Mettre à jour pour l’installer.", "नया v@0 (वर्तमान v@1)। इंस्टॉल करने के लिए अपडेट पर टैप करें।")
    "New version available: v@0 (current: v@1). Download from GitHub Releases." -> select("Neu v@0 (installiert v@1). Von GitHub Releases herunterladen.", "Nova v@0 (trenutna v@1). Prenesi iz GitHub Releases.", "Nueva v@0 (actual v@1). Descárgala en GitHub Releases.", "新版本 v@0（当前 v@1）。请从 GitHub Releases 下载。", "Nova v@0 (atual v@1). Transfira do GitHub Releases.", "Nova v@0 (atual v@1). Baixe no GitHub Releases.", "Nouvelle v@0 (actuelle v@1). Téléchargez-la sur GitHub Releases.", "नया v@0 (वर्तमान v@1)। GitHub Releases से डाउनलोड करें।")
    "You're up to date! Latest GitHub release: v@0." -> select("Aktuell. Neueste GitHub-Version v@0.", "Posodobljeno. Zadnja izdaja na GitHubu je v@0.", "Al día. Última versión de GitHub v@0.", "已是 GitHub 最新版本 v@0。", "Atualizado. Última versão no GitHub v@0.", "Atualizado. Última versão no GitHub v@0.", "À jour. Dernière version GitHub v@0.", "GitHub का नवीनतम v@0 इंस्टॉल है।")
    "Could not parse GitHub release response." -> select("Ungültige GitHub-Antwort.", "Neveljaven odgovor GitHuba.", "Respuesta de GitHub no válida.", "无法解析 GitHub 响应。", "Resposta inválida do GitHub.", "Resposta inválida do GitHub.", "Réponse de GitHub illisible.", "GitHub का उत्तर नहीं पढ़ सके।")
    "Could not reach F-Droid version info. You can check inside the F-Droid app." -> select("F-Droid nicht erreichbar. In F-Droid nachsehen.", "F-Droid ni dosegljiv. Preveri v aplikaciji F-Droid.", "No se pudo consultar F-Droid. Comprueba su aplicación.", "无法获取版本信息，请在 F-Droid 应用中检查。", "Sem ligação ao F-Droid. Consulte a aplicação.", "Sem conexão com o F-Droid. Consulte o aplicativo.", "F-Droid inaccessible. Consultez l’appli F-Droid.", "F-Droid उपलब्ध नहीं। उसके ऐप में जाँचें।")
    "F-Droid entry not found yet." -> select("Noch kein F-Droid-Eintrag.", "Vnosa v F-Droid še ni.", "Aún no figura en F-Droid.", "F-Droid 暂无此应用。", "Ainda sem entrada no F-Droid.", "Ainda não consta no F-Droid.", "Aucune entrée F-Droid.", "F-Droid में प्रविष्टि नहीं मिली।")
    "New version on F-Droid: v@0 (current: v@1)." -> select("F-Droid bietet v@0 (installiert v@1).", "Na F-Droid je v@0 (trenutna v@1).", "Nueva v@0 en F-Droid (actual v@1).", "F-Droid 新版本 v@0（当前 v@1）。", "Nova v@0 no F-Droid (atual v@1).", "Nova v@0 no F-Droid (atual v@1).", "Nouvelle v@0 sur F-Droid (actuelle v@1).", "F-Droid पर नया v@0 (वर्तमान v@1)।")
    "You're up to date! Latest F-Droid version: v@0." -> select("Aktuell. Neueste F-Droid-Version v@0.", "Posodobljeno. Zadnja izdaja na F-Droid je v@0.", "Al día. Última versión de F-Droid v@0.", "已是 F-Droid 最新版本 v@0。", "Atualizado. Última versão no F-Droid v@0.", "Atualizado. Última versão no F-Droid v@0.", "À jour. Dernière version F-Droid v@0.", "F-Droid का नवीनतम v@0 इंस्टॉल है।")
    "Could not read F-Droid version response." -> select("Ungültige F-Droid-Antwort.", "Neveljaven odgovor F-Droid.", "Respuesta de F-Droid no válida.", "无法读取 F-Droid 响应。", "Resposta inválida do F-Droid.", "Resposta inválida do F-Droid.", "Réponse de F-Droid illisible.", "F-Droid का उत्तर नहीं पढ़ सके।")
    "Settings exported to JSON file (secrets redacted)." -> select("Einstellungen ohne Geheimnisse als JSON exportiert.", "Nastavitve brez skrivnosti izvožene v JSON.", "Ajustes exportados a JSON sin secretos.", "已导出 JSON 设置，敏感信息已隐藏。", "Definições exportadas em JSON sem segredos.", "Configurações exportadas em JSON sem segredos.", "Paramètres exportés en JSON sans secrets.", "गोपनीय जानकारी हटाकर सेटिंग JSON में निर्यात की गईं।")
    "Could not write JSON file." -> select("JSON konnte nicht geschrieben werden.", "Zapis v JSON ni uspel.", "No se pudo escribir el JSON.", "无法写入 JSON。", "Não foi possível escrever o JSON.", "Não foi possível gravar o JSON.", "Impossible d’écrire le JSON.", "JSON नहीं लिख सके।")
    "Privacy-safe diagnostic report saved." -> select("Anonymisierter Diagnosebericht gespeichert.", "Anonimizirano poročilo shranjeno.", "Informe de diagnóstico anonimizado guardado.", "已保存脱敏诊断报告。", "Relatório anónimo guardado.", "Relatório anônimo salvo.", "Rapport anonymisé enregistré.", "पहचान रहित जाँच रिपोर्ट सेव हुई।")
    "Could not save diagnostic report." -> select("Diagnosebericht nicht gespeichert.", "Shranjevanje poročila ni uspelo.", "No se pudo guardar el informe.", "无法保存诊断报告。", "Não foi possível guardar o relatório.", "Não foi possível salvar o relatório.", "Enregistrement du rapport impossible.", "रिपोर्ट सेव नहीं हुई।")
    "Invalid or oversized JSON file." -> select("JSON ungültig oder zu groß.", "Neveljaven ali prevelik JSON.", "JSON no válido o demasiado grande.", "JSON 无效或过大。", "JSON inválido ou demasiado grande.", "JSON inválido ou muito grande.", "JSON invalide ou trop volumineux.", "JSON अमान्य या बहुत बड़ा है।")
    "Could not read JSON file." -> select("JSON nicht lesbar.", "Branje JSON ni uspelo.", "No se pudo leer el JSON.", "无法读取 JSON。", "Não foi possível ler o JSON.", "Não foi possível ler o JSON.", "Lecture du JSON impossible.", "JSON नहीं पढ़ सके।")
    "Could not read Wi-Fi name. Enable Location and retry or type manually." -> select("WLAN-Name unbekannt. Standort aktivieren und erneut versuchen oder manuell eingeben.", "Ime omrežja ni znano. Vklopi lokacijo in poskusi znova ali ga vnesi ročno.", "No se pudo leer el nombre wifi. Activa la ubicación o escríbelo.", "无法读取 Wi-Fi 名称，请开启定位重试或手动输入。", "Nome Wi-Fi indisponível. Ative a localização ou introduza-o manualmente.", "Nome do Wi-Fi indisponível. Ative a localização ou digite o nome.", "Nom Wi-Fi indisponible. Activez la localisation ou saisissez-le.", "वाई-फ़ाई नाम नहीं मिला। लोकेशन चालू करें या नाम लिखें।")
    "Location permission is required to read Wi-Fi name automatically. You can still add it manually." -> select("Für den WLAN-Namen ist Standortzugriff nötig. Manuelle Eingabe ist möglich.", "Za samodejno branje imena Wi-Fi dovoli dostop do lokacije ali ime vnesi ročno.", "Para leer el nombre wifi se necesita permiso de ubicación. Puedes añadirlo a mano.", "自动读取 Wi-Fi 名称需要定位权限，也可手动添加。", "É preciso acesso à localização para ler o nome Wi-Fi. Pode introduzi-lo manualmente.", "Permita a localização para ler o nome do Wi-Fi ou digite-o.", "La lecture du nom Wi-Fi nécessite la localisation. La saisie manuelle reste possible.", "वाई-फ़ाई नाम पढ़ने के लिए लोकेशन की अनुमति दें या नाम लिखें।")
    "Please allow this app to install packages to apply the update." -> select("Erlaube der App für das Update die Paketinstallation.", "Za posodobitev dovoli namestitev paketov.", "Permite que la app instale paquetes para actualizar.", "请允许此应用安装软件包以更新。", "Autorize a instalação de pacotes para atualizar.", "Permita a instalação de pacotes para atualizar.", "Autorisez l’installation de paquets pour mettre à jour.", "अपडेट के लिए पैकेज इंस्टॉल करने की अनुमति दें।")
    "Could not read Wi-Fi name. Turn on Wi-Fi and Location or add it manually." -> select("WLAN und Standort aktivieren oder WLAN-Namen eingeben.", "Vklopi Wi-Fi in lokacijo ali ročno vnesi ime.", "Activa wifi y ubicación o escribe el nombre.", "请开启 Wi-Fi 和定位，或手动输入名称。", "Ative o Wi-Fi e a localização ou introduza o nome.", "Ative o Wi-Fi e a localização ou digite o nome.", "Activez le Wi-Fi et la localisation ou saisissez le nom.", "वाई-फ़ाई और लोकेशन चालू करें या नाम लिखें।")
    "Could not open VPN settings." -> select("VPN-Einstellungen nicht verfügbar.", "Nastavitev VPN ni mogoče odpreti.", "No se pudieron abrir los ajustes de VPN.", "无法打开 VPN 设置。", "Não foi possível abrir as definições de VPN.", "Não foi possível abrir as configurações de VPN.", "Impossible d’ouvrir les paramètres VPN.", "VPN सेटिंग नहीं खुलीं।")
    "Downloaded APK file not found." -> select("Heruntergeladene APK fehlt.", "Prenesenega APK ni mogoče najti.", "No se encuentra el APK descargado.", "找不到已下载的 APK。", "APK transferido não encontrado.", "APK baixado não encontrado.", "APK téléchargé introuvable.", "डाउनलोड की गई APK नहीं मिली।")
    "Enable install permission — update will launch automatically when you return." -> select("Installation erlauben. Das Update startet bei der Rückkehr automatisch.", "Dovoli namestitev. Posodobitev se bo ob vrnitvi začela samodejno.", "Permite la instalación. La actualización se iniciará al volver.", "请授权安装，返回后将自动更新。", "Autorize a instalação. A atualização começa quando voltar.", "Permita a instalação. A atualização começa quando voltar.", "Autorisez l’installation. La mise à jour démarrera à votre retour.", "इंस्टॉल की अनुमति दें। लौटते ही अपडेट शुरू होगा।")
    "Could not open APK installer." -> select("APK-Installer nicht verfügbar.", "Namestitvenega programa APK ni mogoče odpreti.", "No se pudo abrir el instalador de APK.", "无法打开 APK 安装程序。", "Não foi possível abrir o instalador APK.", "Não foi possível abrir o instalador de APK.", "Impossible d’ouvrir le programme d’installation APK.", "APK इंस्टॉलर नहीं खुला।")
    "Rust core is not loaded." -> select("Rust-Kern nicht geladen.", "Jedro Rust ni naloženo.", "Núcleo Rust sin cargar.", "Rust 核心未加载。", "Núcleo Rust não carregado.", "Núcleo Rust não carregado.", "Moteur Rust non chargé.", "Rust कोर लोड नहीं हुआ।")
    "Settings restored from JSON file." -> select("Einstellungen aus JSON wiederhergestellt.", "Nastavitve obnovljene iz JSON.", "Ajustes restaurados desde JSON.", "已从 JSON 恢复设置。", "Definições restauradas do JSON.", "Configurações restauradas do JSON.", "Paramètres restaurés depuis le JSON.", "JSON से सेटिंग बहाल हुईं।")
    "Invalid Sieve JSON backup." -> select("Ungültige Sieve-JSON-Sicherung.", "Neveljavna kopija Sieve JSON.", "Copia JSON de Sieve no válida.", "Sieve JSON 备份无效。", "Cópia JSON do Sieve inválida.", "Backup JSON do Sieve inválido.", "Sauvegarde JSON Sieve invalide.", "Sieve JSON बैकअप अमान्य है।")
    "Trusted Wi-Fi added: @0" -> select("Vertrauenswürdiges WLAN hinzugefügt – @0", "Dodano zaupanja vredno omrežje @0", "Wifi de confianza añadida · @0", "已添加受信任的 Wi-Fi @0", "Rede de confiança adicionada · @0", "Wi-Fi confiável adicionado · @0", "Wi-Fi approuvé ajouté · @0", "भरोसेमंद वाई-फ़ाई जोड़ा · @0")
    "Strategy reset for @0" -> select("Strategie für @0 zurückgesetzt", "Strategija za @0 ponastavljena", "Estrategia de @0 restablecida", "已重置 @0 的策略", "Estratégia de @0 reposta", "Estratégia de @0 redefinida", "Stratégie de @0 réinitialisée", "@0 की रणनीति रीसेट हुई")
    "All learned strategies reset" -> select("Alle erlernten Strategien zurückgesetzt", "Vse naučene strategije ponastavljene", "Estrategias aprendidas restablecidas", "已重置所有学习到的策略", "Estratégias aprendidas repostas", "Estratégias aprendidas redefinidas", "Stratégies apprises réinitialisées", "सभी सीखी रणनीतियाँ रीसेट हुईं")
    "@0 added to custom list" -> select("@0 zur eigenen Liste hinzugefügt", "@0 je na seznamu po meri", "@0 añadido a la lista personalizada", "已将 @0 加入自定义列表", "@0 adicionado à lista personalizada", "@0 adicionado à lista personalizada", "@0 ajouté à la liste personnalisée", "@0 कस्टम सूची में जोड़ा")
    "@0 exempted from AdBlock" -> select("Werbung für @0 erlaubt", "Oglasi za @0 dovoljeni", "Anuncios permitidos en @0", "已允许 @0 的广告", "Anúncios permitidos em @0", "Anúncios permitidos em @0", "Publicités autorisées sur @0", "@0 पर विज्ञापन की अनुमति दी")
    "@0 added to custom AdBlock list" -> select("@0 zur Werbesperrliste hinzugefügt", "@0 dodano na seznam za blokiranje oglasov", "@0 añadido a la lista de bloqueo", "已将 @0 加入广告拦截列表", "@0 adicionado à lista de bloqueio", "@0 adicionado à lista de bloqueio", "@0 ajouté à la liste de blocage", "@0 विज्ञापन अवरोध सूची में जोड़ा")
    "Sieve Settings Backup" -> select("Sieve-Einstellungen sichern", "Varnostna kopija nastavitev Sieve", "Copia de ajustes de Sieve", "Sieve 设置备份", "Cópia das definições do Sieve", "Backup das configurações do Sieve", "Sauvegarde des paramètres Sieve", "Sieve सेटिंग बैकअप")
    "Share Sieve Settings" -> select("Sieve-Einstellungen teilen", "Deli nastavitve Sieve", "Compartir ajustes de Sieve", "分享 Sieve 设置", "Partilhar definições do Sieve", "Compartilhar configurações do Sieve", "Partager les paramètres Sieve", "Sieve सेटिंग शेयर करें")
    "Settings JSON copied (secrets redacted)" -> select("JSON ohne Geheimnisse kopiert", "JSON brez skrivnosti kopiran", "JSON copiado sin secretos", "已复制脱敏设置 JSON", "JSON copiado sem segredos", "JSON copiado sem segredos", "JSON copié sans secrets", "गोपनीय जानकारी के बिना JSON कॉपी हुआ")
    "Copied: @0" -> select("Kopiert · @0", "Kopirano · @0", "Copiado · @0", "已复制 @0", "Copiado · @0", "Copiado · @0", "Copié · @0", "कॉपी हुआ · @0")
    "Settings restored successfully" -> select("Einstellungen wiederhergestellt", "Nastavitve obnovljene", "Ajustes restaurados", "设置已恢复", "Definições restauradas", "Configurações restauradas", "Paramètres restaurés", "सेटिंग बहाल हुईं")
    "Could not open link." -> select("Link nicht verfügbar.", "Povezave ni mogoče odpreti.", "No se pudo abrir el enlace.", "无法打开链接。", "Não foi possível abrir a ligação.", "Não foi possível abrir o link.", "Impossible d’ouvrir le lien.", "लिंक नहीं खुला।")
    "Untrusted link blocked." -> select("Unsicherer Link blockiert.", "Nezaupanja vredna povezava blokirana.", "Enlace no fiable bloqueado.", "已拦截不受信任的链接。", "Ligação não fiável bloqueada.", "Link não confiável bloqueado.", "Lien non fiable bloqué.", "अविश्वसनीय लिंक रोका गया।")
    "Privacy-safe diagnostic report copied to clipboard." -> select("Anonymisierter Bericht kopiert.", "Anonimizirano poročilo kopirano.", "Informe anonimizado copiado.", "已复制脱敏诊断报告。", "Relatório anónimo copiado.", "Relatório anônimo copiado.", "Rapport anonymisé copié.", "पहचान रहित रिपोर्ट कॉपी हुई।")
    "Could not copy report." -> select("Bericht nicht kopiert.", "Kopiranje poročila ni uspelo.", "No se pudo copiar el informe.", "无法复制报告。", "Falha ao copiar o relatório.", "Falha ao copiar o relatório.", "Impossible de copier le rapport.", "रिपोर्ट कॉपी नहीं हुई।")
    "Issue marker saved: @0" -> select("Problem markiert · @0", "Težava označena · @0", "Problema marcado · @0", "已标记问题 @0", "Problema marcado · @0", "Problema marcado · @0", "Problème signalé · @0", "समस्या चिह्नित · @0")
    "Log page copied to clipboard." -> select("Protokollseite kopiert.", "Stran dnevnika kopirana.", "Página del registro copiada.", "已复制日志页。", "Página do registo copiada.", "Página do registro copiada.", "Page du journal copiée.", "लॉग पेज कॉपी हुआ।")
    "All diagnostic logs cleared." -> select("Alle Diagnoseprotokolle geleert.", "Vsi diagnostični dnevniki počiščeni.", "Registros de diagnóstico borrados.", "已清除所有诊断日志。", "Registos de diagnóstico limpos.", "Registros de diagnóstico apagados.", "Journaux de diagnostic effacés.", "सभी जाँच लॉग साफ़ हुए।")
    "Glossary" -> select("Glossar", "Slovar", "Glosario", "术语表", "Glossário", "Glossário", "Glossaire", "शब्दावली")
    "Search terms and definitions" -> select("Begriffe und Definitionen suchen", "Išči izraze in opise", "Buscar términos y definiciones", "搜索术语和定义", "Pesquisar termos e definições", "Buscar termos e definições", "Rechercher termes et définitions", "शब्द और परिभाषाएँ खोजें")
    "No matches" -> select("Keine Treffer", "Ni zadetkov", "Sin coincidencias", "无匹配项", "Sem resultados", "Sem resultados", "Aucun résultat", "कोई मेल नहीं")
    "Feedback" -> select("Feedback", "Povratne informacije", "Comentarios", "反馈", "Comentários", "Comentários", "Avis", "सुझाव")
    "Buy Me a Coffee ✨" -> select("Spendier mir einen Kaffee ✨", "Časti me s kavo ✨", "Invítame a un café ✨", "请我喝杯咖啡 ✨", "Ofereça-me um café ✨", "Me pague um café ✨", "Offrez-moi un café ✨", "मुझे कॉफ़ी पिलाएँ ✨")
    "DNS leak test" -> select("DNS-Lecktest", "Preizkus uhajanja DNS", "Prueba de fugas DNS", "DNS 泄漏测试", "Teste de fugas de DNS", "Teste de vazamento de DNS", "Test de fuite DNS", "DNS लीक जाँच")
    "Internet speed test" -> select("Internetgeschwindigkeit testen", "Merjenje hitrosti interneta", "Prueba de velocidad", "网速测试", "Teste de velocidade", "Teste de velocidade", "Test de débit", "इंटरनेट स्पीड जाँच")
    "DNS benchmark & Private DNS" -> select("DNS-Vergleich und privates DNS", "Primerjava DNS in zasebni DNS", "Comparativa y DNS privado", "DNS 性能测试和私人 DNS", "Comparação e DNS privado", "Comparação e DNS privado", "Comparatif et DNS privé", "DNS तुलना और निजी DNS")
    "Tests use the connection outside Sieve’s tunnel. Other apps may get different results." -> select("Tests laufen außerhalb des Sieve-Tunnels. Andere Apps können abweichende Ergebnisse liefern.", "Preizkusi potekajo zunaj tunela Sieve. Druge aplikacije lahko dobijo drugačne rezultate.", "Las pruebas se realizan fuera del túnel de Sieve. Otras apps pueden dar resultados distintos.", "测试使用 Sieve 隧道外的连接，其他应用的结果可能不同。", "Testes fora do túnel Sieve. Outras aplicações podem obter resultados diferentes.", "Testes fora do túnel do Sieve. Outros aplicativos podem ter resultados diferentes.", "Tests hors du tunnel Sieve. Les résultats d’autres applis peuvent varier.", "जाँच Sieve टनल के बाहर होती है। दूसरे ऐप के नतीजे अलग हो सकते हैं।")
    "Network tools" -> select("Netzwerktools", "Omrežna orodja", "Herramientas de red", "网络工具", "Ferramentas de rede", "Ferramentas de rede", "Outils réseau", "नेटवर्क टूल")
    "When started, bash.ws sees your public IP and the resolvers querying random test names. Addresses are not logged." -> select("Beim Start sieht bash.ws deine öffentliche IP und die DNS-Server für zufällige Testnamen. Adressen werden nicht protokolliert.", "Ob zagonu bash.ws vidi javni IP in strežnike DNS za naključna testna imena. Naslovi se ne beležijo.", "Al empezar, bash.ws ve tu IP pública y los servidores DNS que consultan nombres aleatorios. No se registran direcciones.", "开始时 bash.ws 会看到你的公网 IP 和查询随机测试域名的 DNS 服务器。地址不会记入日志。", "O bash.ws vê o IP público e os servidores DNS que consultam nomes aleatórios. Os endereços não são registados.", "O bash.ws vê o IP público e os servidores DNS que consultam nomes aleatórios. Os endereços não são registrados.", "bash.ws voit votre IP publique et les résolveurs qui interrogent des noms aléatoires. Les adresses ne sont pas journalisées.", "शुरू करने पर bash.ws आपका सार्वजनिक IP और रैंडम नामों को खोजने वाले DNS सर्वर देखता है। पते लॉग नहीं होते।")
    "Standard · 6" -> select("Standard · 6", "Običajno · 6", "Normal · 6", "标准 · 6", "Normal · 6", "Padrão · 6", "Standard · 6", "सामान्य · 6")
    "Extended · 36" -> select("Erweitert · 36", "Razširjeno · 36", "Ampliada · 36", "扩展 · 36", "Alargado · 36", "Ampliado · 36", "Étendu · 36", "विस्तृत · 36")
    "No results. Leak status unknown." -> select("Keine Ergebnisse. Leckstatus unbekannt.", "Ni rezultatov. Uhajanje ni znano.", "Sin resultados. No se sabe si hay fugas.", "无结果，无法判断是否泄漏。", "Sem resultados. Fuga indeterminada.", "Sem resultados. Vazamento indeterminado.", "Aucun résultat. Fuite indéterminée.", "नतीजे नहीं मिले। लीक की स्थिति अज्ञात है।")
    "Observed resolvers" -> select("Erkannte DNS-Server", "Zaznani strežniki DNS", "Servidores DNS detectados", "检测到的 DNS 解析器", "Servidores DNS detetados", "Servidores DNS detectados", "Résolveurs détectés", "मिले हुए DNS सर्वर")
    "Public IP" -> select("Öffentliche IP", "Javni IP", "IP pública", "公网 IP", "IP público", "IP público", "IP publique", "सार्वजनिक IP")
    "Compare with your expected provider. Unexpected operators may indicate a leak. Count or country alone is inconclusive." -> select("Vergleiche mit deinem Anbieter. Fremde Betreiber können auf Lecks hindeuten. Anzahl oder Land allein reichen nicht.", "Primerjaj s ponudnikom. Neznani operaterji lahko kažejo na uhajanje. Število ali država ne zadošča.", "Compara con tu proveedor. Otros operadores pueden indicar fugas. El número o país no bastan.", "请对照预期提供商。陌生运营商可能表示泄漏，数量或国家无法单独作为依据。", "Compare com o operador esperado. Outros operadores podem indicar fugas. O número ou país não basta.", "Compare com o provedor esperado. Outros operadores podem indicar vazamentos. A quantidade ou o país não basta.", "Comparez avec votre fournisseur. Des opérateurs inattendus peuvent indiquer une fuite. Le nombre ou le pays ne suffit pas.", "अपने प्रदाता से मिलाएँ। अनजान ऑपरेटर लीक का संकेत हो सकते हैं। केवल संख्या या देश पर्याप्त नहीं।")
    "Copied. Private DNS requires Android 9." -> select("Kopiert. Privates DNS erfordert Android 9.", "Kopirano. Zasebni DNS zahteva Android 9.", "Copiado. DNS privado requiere Android 9.", "已复制。私人 DNS 需要 Android 9。", "Copiado. DNS privado requer Android 9.", "Copiado. DNS privado requer Android 9.", "Copié. DNS privé nécessite Android 9.", "कॉपी हुआ। निजी DNS के लिए Android 9 चाहिए।")
    "Copied. Private DNS → Provider hostname → Paste → Save" -> select("Kopiert. Privates DNS → Anbieterhostname → Einfügen → Speichern", "Kopirano. Zasebni DNS → Ime gostitelja → Prilepi → Shrani", "Copiado. DNS privado → Nombre del proveedor → Pegar → Guardar", "已复制。私人 DNS → 提供商主机名 → 粘贴 → 保存", "Copiado. DNS privado → Nome do anfitrião → Colar → Guardar", "Copiado. DNS privado → Nome do host → Colar → Salvar", "Copié. DNS privé → Nom d’hôte → Coller → Enregistrer", "कॉपी हुआ। निजी DNS → होस्ट नाम → पेस्ट करें → सेव करें")
    "Copied. Search settings for Private DNS." -> select("Kopiert. In den Einstellungen nach privatem DNS suchen.", "Kopirano. V nastavitvah poišči zasebni DNS.", "Copiado. Busca DNS privado en Ajustes.", "已复制。在设置中搜索私人 DNS。", "Copiado. Procure DNS privado nas definições.", "Copiado. Procure DNS privado nas configurações.", "Copié. Cherchez DNS privé dans les paramètres.", "कॉपी हुआ। सेटिंग में निजी DNS खोजें।")
    "Benchmarks 27 DoT (:853) resolvers, sorted fastest first. Copy for Android Private DNS or apply directly to Sieve." -> select("Testet 27 DoT-Server (:853), schnellste zuerst. Für privates DNS kopieren oder in Sieve verwenden.", "Preizkusi 27 strežnikov DoT (:853), najhitrejše najprej. Kopiraj za zasebni DNS ali uporabi v Sieve.", "Prueba 27 servidores DoT (:853) por velocidad. Copia para DNS privado o aplica en Sieve.", "按速度排列 27 个 DoT (:853) 服务器，可复制到私人 DNS 或直接应用于 Sieve。", "Testa 27 servidores DoT (:853) por velocidade. Copie para DNS privado ou aplique no Sieve.", "Testa 27 servidores DoT (:853) por velocidade. Copie para DNS privado ou aplique no Sieve.", "Classe 27 résolveurs DoT (:853) par vitesse. Copiez pour le DNS privé ou appliquez dans Sieve.", "27 DoT (:853) सर्वर की गति जाँचता है। सबसे तेज़ पहले। निजी DNS के लिए कॉपी करें या Sieve में लगाएँ।")
    "Test all" -> select("Alle testen", "Preizkusi vse", "Probar todos", "全部测试", "Testar todos", "Testar todos", "Tout tester", "सभी जाँचें")
    "Search..." -> select("Suchen…", "Išči…", "Buscar…", "搜索…", "Pesquisar…", "Buscar…", "Rechercher…", "खोजें…")
    "Insufficient replies. Your network may block TLS port 853." -> select("Zu wenige Antworten. TLS-Port 853 eventuell gesperrt.", "Premalo odgovorov. Vrata TLS 853 so morda blokirana.", "Respuestas insuficientes. El puerto TLS 853 podría estar bloqueado.", "响应不足。网络可能封锁了 TLS 端口 853。", "Poucas respostas. A porta TLS 853 pode estar bloqueada.", "Poucas respostas. A porta TLS 853 pode estar bloqueada.", "Réponses insuffisantes. Le port TLS 853 est peut-être bloqué.", "पर्याप्त उत्तर नहीं। TLS पोर्ट 853 बंद हो सकता है।")
    "Median" -> select("Median", "Mediana", "Mediana", "中位数", "Mediana", "Mediana", "Médiane", "माध्यिका")
    "Insufficient replies" -> select("Zu wenige Antworten", "Premalo odgovorov", "Respuestas insuficientes", "响应不足", "Poucas respostas", "Poucas respostas", "Réponses insuffisantes", "अपर्याप्त उत्तर")
    "Min / Avg / Max" -> select("Min. / Ø / Max.", "Najm. / Povp. / Najv.", "Mín. / Media / Máx.", "最小 / 平均 / 最大", "Mín. / Média / Máx.", "Mín. / Média / Máx.", "Min. / Moy. / Max.", "न्यून / औसत / अधिकतम")
    "Sieve DNS set: @0" -> select("Sieve-DNS auf @0 gesetzt", "DNS za Sieve je @0", "DNS de Sieve configurado en @0", "Sieve DNS 已设为 @0", "DNS do Sieve definido como @0", "DNS do Sieve definido como @0", "DNS de Sieve réglé sur @0", "Sieve DNS @0 पर सेट हुआ")
    "Use in Sieve" -> select("In Sieve verwenden", "Uporabi v Sieve", "Usar en Sieve", "在 Sieve 中使用", "Usar no Sieve", "Usar no Sieve", "Utiliser dans Sieve", "Sieve में इस्तेमाल करें")
    "Copy and open settings" -> select("Kopieren und Einstellungen öffnen", "Kopiraj in odpri nastavitve", "Copiar y abrir ajustes", "复制并打开设置", "Copiar e abrir definições", "Copiar e abrir configurações", "Copier et ouvrir les paramètres", "कॉपी करके सेटिंग खोलें")
    "Your chosen site sees your IP. Tests may start automatically and use substantial mobile data." -> select("Die gewählte Website sieht deine IP. Tests starten eventuell automatisch und verbrauchen viele mobile Daten.", "Izbrana stran vidi tvoj IP. Preizkusi se lahko začnejo samodejno in porabijo veliko podatkov.", "El sitio verá tu IP. Las pruebas pueden iniciarse solas y consumir muchos datos móviles.", "所选网站会看到你的 IP。测试可能自动开始并消耗大量移动数据。", "O site vê o seu IP. Os testes podem iniciar automaticamente e consumir muitos dados móveis.", "O site vê seu IP. Os testes podem iniciar automaticamente e consumir muitos dados móveis.", "Le site voit votre IP. Les tests peuvent démarrer seuls et consommer beaucoup de données mobiles.", "चुनी साइट आपका IP देखती है। जाँच अपने आप शुरू होकर बहुत मोबाइल डेटा ले सकती है।")
    "‹ Choose site" -> select("‹ Website wählen", "‹ Izberi stran", "‹ Elegir sitio", "‹ 选择网站", "‹ Escolher site", "‹ Escolher site", "‹ Choisir un site", "‹ साइट चुनें")
    "Site unavailable. Choose another test." -> select("Website nicht erreichbar. Anderen Test wählen.", "Stran ni dosegljiva. Izberi drug preizkus.", "Sitio inaccesible. Elige otra prueba.", "网站不可用，请选择其他测试。", "Site indisponível. Escolha outro teste.", "Site indisponível. Escolha outro teste.", "Site indisponible. Choisissez un autre test.", "साइट उपलब्ध नहीं। दूसरी जाँच चुनें।")
    "Rust core is not loaded" -> select("Rust-Kern nicht geladen.", "Jedro Rust ni naloženo.", "Núcleo Rust sin cargar.", "Rust 核心未加载。", "Núcleo Rust não carregado.", "Núcleo Rust não carregado.", "Moteur Rust non chargé.", "Rust कोर लोड नहीं हुआ।")
    "Cannot open link" -> select("Link nicht verfügbar.", "Povezave ni mogoče odpreti.", "No se pudo abrir el enlace.", "无法打开链接。", "Não foi possível abrir a ligação.", "Não foi possível abrir o link.", "Impossible d’ouvrir le lien.", "लिंक नहीं खुला।")
    "AdGuard AdBlock" -> select("AdGuard-Werbeblocker", "Blokiranje oglasov AdGuard", "Bloqueador de AdGuard", "AdGuard 广告拦截", "Bloqueio de anúncios AdGuard", "Bloqueio de anúncios AdGuard", "Bloqueur AdGuard", "AdGuard विज्ञापन अवरोधक")
    "Trusted Wi-Fi: @0" -> select("Vertrauenswürdiges WLAN · @0", "Zaupanja vreden Wi-Fi · @0", "Wifi de confianza · @0", "受信任的 Wi-Fi · @0", "Wi-Fi de confiança · @0", "Wi-Fi confiável · @0", "Wi-Fi approuvé · @0", "भरोसेमंद वाई-फ़ाई · @0")
    "Note: The 4 quick controls below and Wi-Fi / Bank Shield only take effect when Sieve is connected above." -> select("Die vier Schnellschalter und der WLAN- und Bankschutz wirken erst nach der Verbindung oben.", "Štirje hitri gumbi in zaščita Wi-Fi ter bank delujejo šele po povezavi s Sieve zgoraj.", "Los cuatro controles y la protección wifi y bancaria solo funcionan al conectar Sieve arriba.", "上方连接 Sieve 后，下方四个快捷开关及 Wi-Fi 与银行防护才会生效。", "Os quatro controlos e a proteção Wi-Fi e bancária só funcionam após ligar o Sieve acima.", "Os quatro controles e a proteção Wi-Fi e bancária só funcionam após conectar o Sieve acima.", "Les quatre commandes et la protection Wi-Fi et bancaire nécessitent une connexion à Sieve ci-dessus.", "ऊपर Sieve जोड़ने पर ही नीचे के चार नियंत्रण और वाई-फ़ाई व बैंकिंग सुरक्षा काम करेंगे।")
    "Instant DPI bypass for Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok & Telegram" -> select("Sofortige DPI-Umgehung für Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram", "Takojšen obhod DPI za Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram", "Evasión de DPI inmediata para Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram", "立即为 Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram 绕过 DPI", "Contorno imediato de DPI para Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram", "Contorno imediato de DPI para Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram", "Contournement DPI immédiat pour Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram", "Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok, Telegram के लिए तुरंत DPI बायपास")
    "Routes games through Sieve to bypass campus FortiGate DPI & DNS blocks. If your university blocks UDP ports at L4, connect a port-443 VLESS/SOCKS5 tunnel in Settings (TCP+UDP)." -> select("Spiele über Sieve leiten, um FortiGate-DPI und DNS-Sperren zu umgehen. Bei UDP-Sperren auf L4 unter Einstellungen einen VLESS/SOCKS5-Tunnel auf Port 443 (TCP+UDP) verbinden.", "Usmeri igre skozi Sieve mimo omejitev FortiGate DPI in DNS. Če je UDP blokiran na L4, v nastavitvah poveži tunel VLESS/SOCKS5 na vratih 443 (TCP+UDP).", "Enruta juegos por Sieve para evitar bloqueos DPI y DNS de FortiGate. Si se bloquea UDP en L4, configura un túnel VLESS/SOCKS5 en el puerto 443 (TCP+UDP).", "通过 Sieve 转发游戏流量以绕过校园 FortiGate DPI 和 DNS 限制。若校园网在 L4 屏蔽 UDP，请在设置中连接端口 443 的 VLESS/SOCKS5 隧道 (TCP+UDP)。", "Encaminha jogos pelo Sieve para contornar bloqueios DPI e DNS do FortiGate. Se o UDP estiver bloqueado em L4, configure um túnel VLESS/SOCKS5 na porta 443 (TCP+UDP).", "Roteia jogos pelo Sieve para contornar bloqueios DPI e DNS do FortiGate. Se o UDP estiver bloqueado em L4, configure um túnel VLESS/SOCKS5 na porta 443 (TCP+UDP).", "Achemine les jeux via Sieve pour contourner les blocages DPI et DNS de FortiGate. Si UDP est bloqué en L4, configurez un tunnel VLESS/SOCKS5 sur le port 443 (TCP+UDP).", "कैंपस के FortiGate DPI और DNS प्रतिबंधों से बचने के लिए गेम Sieve से जाते हैं। L4 पर UDP बंद हो तो सेटिंग में पोर्ट 443 पर VLESS/SOCKS5 टनल (TCP+UDP) जोड़ें।")
    "Domains (newline or comma separated)" -> select("Domains (Zeilenumbruch oder Komma)", "Domene (nova vrstica ali vejica)", "Dominios (línea nueva o coma)", "域名（换行或逗号分隔）", "Domínios (linha nova ou vírgula)", "Domínios (nova linha ou vírgula)", "Domaines (ligne ou virgule)", "डोमेन (नई लाइन या अल्पविराम)")
    "Always Route via Tunnel (always_relay)" -> select("Immer über Tunnel (always_relay)", "Vedno skozi tunel (always_relay)", "Siempre por túnel (always_relay)", "始终通过隧道 (always_relay)", "Sempre pelo túnel (always_relay)", "Sempre pelo túnel (always_relay)", "Toujours par tunnel (always_relay)", "हमेशा टनल से (always_relay)")
    "Routes this group through your BYO Tunnel when enabled" -> select("Leitet diese Gruppe über deinen aktivierten Tunnel", "Skupino usmeri skozi vklopljeni lastni tunel", "Envía el grupo por tu túnel si está activo", "启用后将此组流量转发至自备隧道", "Encaminha o grupo pelo túnel próprio quando ativo", "Roteia o grupo pelo túnel próprio quando ativo", "Utilise votre tunnel actif pour ce groupe", "चालू होने पर समूह आपकी निजी टनल से जाता है")
    "Add custom DPI domain (e.g. discord.com)" -> select("DPI-Domain hinzufügen (z. B. discord.com)", "Dodaj domeno DPI (npr. discord.com)", "Añadir dominio DPI (p. ej., discord.com)", "添加自定义 DPI 域名（例如 discord.com）", "Adicionar domínio DPI (ex. discord.com)", "Adicionar domínio DPI (ex. discord.com)", "Ajouter un domaine DPI (ex. discord.com)", "DPI डोमेन जोड़ें (जैसे discord.com)")
    "Custom DPI Sites (@0)" -> select("Eigene DPI-Websites (@0)", "Spletna mesta DPI po meri (@0)", "Sitios DPI personalizados (@0)", "自定义 DPI 网站 (@0)", "Sites DPI personalizados (@0)", "Sites DPI personalizados (@0)", "Sites DPI personnalisés (@0)", "कस्टम DPI साइटें (@0)")
    "Custom Domain Groups (@0)" -> select("Eigene Domaingruppen (@0)", "Skupine domen po meri (@0)", "Grupos de dominios personalizados (@0)", "自定义域名组 (@0)", "Grupos de domínios personalizados (@0)", "Grupos de domínios personalizados (@0)", "Groupes de domaines personnalisés (@0)", "कस्टम डोमेन समूह (@0)")
    "Per-group toggle and BYO Tunnel (always_relay) routing" -> select("Gruppen einzeln aktivieren und über eigenen Tunnel leiten (always_relay)", "Preklop po skupinah in lasten tunel (always_relay)", "Activación y túnel propio por grupo (always_relay)", "按组开关并通过自备隧道转发 (always_relay)", "Ativação e túnel próprio por grupo (always_relay)", "Ativação e túnel próprio por grupo (always_relay)", "Activation et tunnel privé par groupe (always_relay)", "हर समूह के लिए स्विच और निजी टनल (always_relay)")
    "RELAY" -> select("RELAIS", "POSREDOVANJE", "RETRANSMISIÓN", "中继", "RETRANSMISSÃO", "RETRANSMISSÃO", "RELAIS", "रिले")
    "Ad Blocker Allowlist & Custom Blocklist" -> select("Werbung erlauben oder blockieren", "Seznam dovoljenih in blokiranih oglasov", "Listas de anuncios permitidos y bloqueados", "广告白名单和自定义黑名单", "Listas de anúncios permitidos e bloqueados", "Listas de anúncios permitidos e bloqueados", "Listes de publicités autorisées et bloquées", "विज्ञापन अनुमति और अवरोध सूची")
    "Allow (@0)" -> select("Erlauben (@0)", "Dovoli (@0)", "Permitir (@0)", "允许 (@0)", "Permitir (@0)", "Permitir (@0)", "Autoriser (@0)", "अनुमति (@0)")
    "Block (@0)" -> select("Blockieren (@0)", "Blokiraj (@0)", "Bloquear (@0)", "拦截 (@0)", "Bloquear (@0)", "Bloquear (@0)", "Bloquer (@0)", "रोकें (@0)")
    "Exempt from AdBlock (e.g. ads.example.com)" -> select("Werbung erlauben (z. B. ads.example.com)", "Dovoli oglase (npr. ads.example.com)", "Permitir anuncios (p. ej., ads.example.com)", "允许广告（例如 ads.example.com）", "Permitir anúncios (ex. ads.example.com)", "Permitir anúncios (ex. ads.example.com)", "Autoriser les pubs (ex. ads.example.com)", "विज्ञापन की अनुमति (जैसे ads.example.com)")
    "Block custom ad/tracker (e.g. tracker.site.com)" -> select("Werbung/Tracker blockieren (z. B. tracker.site.com)", "Blokiraj oglase/sledilnike (npr. tracker.site.com)", "Bloquear anuncios/rastreadores (p. ej., tracker.site.com)", "拦截广告或跟踪器（例如 tracker.site.com）", "Bloquear anúncios/rastreadores (ex. tracker.site.com)", "Bloquear anúncios/rastreadores (ex. tracker.site.com)", "Bloquer pubs/traqueurs (ex. tracker.site.com)", "विज्ञापन/ट्रैकर रोकें (जैसे tracker.site.com)")
    "Include-Only Mode: Only selected apps (e.g. Discord, Roblox, Chrome) go through Sieve; all other apps remain untouched." -> select("Nur ausgewählte Apps wie Discord, Roblox und Chrome nutzen Sieve. Alle anderen bleiben unverändert.", "Samo izbrane aplikacije (Discord, Roblox, Chrome) uporabljajo Sieve. Druge ostanejo nespremenjene.", "Solo las apps seleccionadas (Discord, Roblox, Chrome) usan Sieve. Las demás no cambian.", "仅选中的应用（如 Discord、Roblox、Chrome）使用 Sieve，其他应用不受影响。", "Só as aplicações selecionadas (Discord, Roblox, Chrome) usam o Sieve. As outras não são afetadas.", "Só os aplicativos selecionados (Discord, Roblox, Chrome) usam o Sieve. Os demais não mudam.", "Seules les applis choisies (Discord, Roblox, Chrome) utilisent Sieve. Les autres restent inchangées.", "केवल चुने ऐप (Discord, Roblox, Chrome) Sieve से जाते हैं। बाकी पर असर नहीं होता।")
    "Exclude Mode: Selected apps (banks, e-Gov, games) bypass the Sieve tunnel with zero latency." -> select("Ausgeschlossene Apps (Banken, e-Gov, Spiele) umgehen Sieve ohne zusätzliche Latenz.", "Izbrane aplikacije (banke, e-Gov, igre) obidejo Sieve brez dodatne zakasnitve.", "Las apps excluidas (bancos, e-Gov, juegos) evitan Sieve sin latencia adicional.", "排除的应用（银行、e-Gov、游戏）绕过 Sieve 隧道，不增加延迟。", "As aplicações excluídas (bancos, e-Gov, jogos) evitam o Sieve sem latência adicional.", "Os aplicativos excluídos (bancos, e-Gov, jogos) evitam o Sieve sem latência adicional.", "Les applis exclues (banques, e-Gov, jeux) évitent Sieve sans latence supplémentaire.", "चुने ऐप (बैंक, e-Gov, गेम) बिना अतिरिक्त देरी सीधे जुड़ते हैं।")
    "No app selected yet. Until you select one, all apps go through Sieve." -> select("Noch keine App ausgewählt. Bis dahin laufen alle Apps über Sieve.", "Nobena aplikacija še ni izbrana. Do izbire gredo vse aplikacije skozi Sieve.", "Aún no has elegido ninguna app. Hasta entonces, todas pasan por Sieve.", "尚未选择应用。选择之前，所有应用都会经过 Sieve。", "Nenhuma app selecionada. Até escolheres uma, todas passam pelo Sieve.", "Nenhum app selecionado. Até você escolher um, todos passam pelo Sieve.", "Aucune application sélectionnée. En attendant, toutes passent par Sieve.", "अभी कोई ऐप नहीं चुना गया। चुनने तक सभी ऐप Sieve से होकर जाते हैं।")
    "Included in Sieve: @0 apps" -> select("In Sieve enthalten · @0 Apps", "V Sieve vključenih aplikacij · @0", "Aplicaciones en Sieve · @0", "已纳入 Sieve 的应用 · @0", "Aplicações no Sieve · @0", "Aplicativos no Sieve · @0", "Applis dans Sieve · @0", "Sieve में शामिल ऐप · @0")
    "Excluded: @0 apps" -> select("Ausgeschlossene Apps · @0", "Izključene aplikacije · @0", "Aplicaciones excluidas · @0", "已排除应用 · @0", "Aplicações excluídas · @0", "Aplicativos excluídos · @0", "Applis exclues · @0", "बाहर रखे ऐप · @0")
    "Learned Strategies (@0)" -> select("Erlernte Strategien (@0)", "Naučene strategije (@0)", "Estrategias aprendidas (@0)", "已学习的策略 (@0)", "Estratégias aprendidas (@0)", "Estratégias aprendidas (@0)", "Stratégies apprises (@0)", "सीखी गई रणनीतियाँ (@0)")
    "No learned domain strategies yet. Working strategies appear here after opening restricted sites." -> select("Noch keine Strategien. Erfolgreiche Strategien erscheinen nach dem Öffnen gesperrter Seiten.", "Še ni strategij. Uspešne se prikažejo po obisku omejenih strani.", "Sin estrategias. Las que funcionen aparecerán tras abrir sitios restringidos.", "暂无策略。打开受限网站后会显示有效策略。", "Sem estratégias. As eficazes aparecem após abrir sites restritos.", "Sem estratégias. As eficazes aparecem após abrir sites restritos.", "Aucune stratégie. Les stratégies efficaces apparaîtront après ouverture de sites restreints.", "अभी रणनीतियाँ नहीं हैं। प्रतिबंधित साइट खोलने पर सफल रणनीतियाँ दिखेंगी।")
    "Last action: @0 (@1)" -> select("Letzte Aktion · @0 (@1)", "Zadnje dejanje · @0 (@1)", "Última acción · @0 (@1)", "上次操作 · @0 (@1)", "Última ação · @0 (@1)", "Última ação · @0 (@1)", "Dernière action · @0 (@1)", "अंतिम कार्रवाई · @0 (@1)")
    "Scans recent DNS queries for blocked sub-domains" -> select("Sucht gesperrte Subdomains in aktuellen DNS-Anfragen", "Išče blokirane poddomene v zadnjih poizvedbah DNS", "Busca subdominios bloqueados en consultas DNS recientes", "在最近的 DNS 查询中检查被封锁的子域名", "Procura subdomínios bloqueados nas consultas DNS recentes", "Busca subdomínios bloqueados nas consultas DNS recentes", "Repère les sous-domaines bloqués dans les requêtes DNS récentes", "हाल की DNS क्वेरी में बंद उपडोमेन खोजता है")
    "No blocked CDN candidates found in the last 30s. Open the target site first, then scan again." -> select("Keine gesperrten CDNs in den letzten 30 s. Website öffnen und erneut prüfen.", "V zadnjih 30 s ni blokiranih CDN-jev. Odpri stran in ponovi pregled.", "Sin CDN bloqueadas en 30 s. Abre el sitio y repite el análisis.", "最近 30 秒未发现被阻止的 CDN。请打开目标网站后重新检测。", "Sem CDN bloqueadas nos últimos 30 s. Abra o site e repita a análise.", "Nenhuma CDN bloqueada nos últimos 30 s. Abra o site e repita a análise.", "Aucun CDN bloqué depuis 30 s. Ouvrez le site et relancez l’analyse.", "पिछले 30 सेकंड में बंद CDN नहीं मिले। साइट खोलकर फिर जाँचें।")
    "DPI BLOCK" -> select("DPI-SPERRE", "BLOKADA DPI", "BLOQUEO DPI", "DPI 拦截", "BLOQUEIO DPI", "BLOQUEIO DPI", "BLOCAGE DPI", "DPI अवरोध")
    "RESET" -> select("ZURÜCKGESETZT", "PONASTAVLJENO", "REINICIO", "重置", "REPOSIÇÃO", "REDEFINIÇÃO", "RÉINITIALISATION", "रीसेट")
    "OPEN" -> select("OFFEN", "ODPRTO", "ABIERTO", "开放", "ABERTO", "ABERTO", "OUVERT", "खुला")
    "+ Add" -> select("+ Hinzufügen", "+ Dodaj", "+ Añadir", "+ 添加", "+ Adicionar", "+ Adicionar", "+ Ajouter", "+ जोड़ें")
    "View or reset cached DPI strategies per domain" -> select("Gespeicherte DPI-Strategien je Domain anzeigen oder zurücksetzen", "Ogled ali ponastavitev shranjenih strategij DPI po domenah", "Ver o restablecer estrategias DPI por dominio", "查看或重置各域名的缓存 DPI 策略", "Ver ou repor estratégias DPI por domínio", "Ver ou redefinir estratégias DPI por domínio", "Afficher ou réinitialiser les stratégies DPI par domaine", "डोमेन की सहेजी हुई DPI रणनीतियाँ देखें या रीसेट करें")
    "BANK" -> select("BANK", "BANKA", "BANCO", "银行", "BANCO", "BANCO", "BANQUE", "बैंक")
    "TUNNEL" -> select("TUNNEL", "TUNEL", "TÚNEL", "隧道", "TÚNEL", "TÚNEL", "TUNNEL", "टनल")
    "SHIELD" -> select("SCHUTZ", "ZAŠČITA", "PROTECCIÓN", "防护", "PROTEÇÃO", "PROTEÇÃO", "PROTECTION", "सुरक्षा")
    "ERR" -> select("FEHLER", "NAPAKA", "ERROR", "错误", "ERRO", "ERRO", "ERREUR", "त्रुटि")
    "DIRECT" -> select("DIREKT", "NEPOSREDNO", "DIRECTO", "直连", "DIRETO", "DIRETO", "DIRECT", "सीधा")
    "Always route via tunnel (always_relay)" -> select("Immer über Tunnel (always_relay)", "Vedno skozi tunel (always_relay)", "Siempre por túnel (always_relay)", "始终通过隧道 (always_relay)", "Sempre pelo túnel (always_relay)", "Sempre pelo túnel (always_relay)", "Toujours par tunnel (always_relay)", "हमेशा टनल से (always_relay)")
    "Secrets-redacted backup QR code. Scan this QR or share JSON to transfer your settings to another phone or Windows Sieve." -> select("QR-Sicherung ohne Geheimnisse. QR scannen oder JSON teilen, um Einstellungen auf ein anderes Telefon oder Sieve für Windows zu übertragen.", "Kopija QR brez skrivnosti. Skeniraj kodo ali deli JSON za prenos nastavitev na drug telefon ali Sieve za Windows.", "Copia QR sin secretos. Escanea el código o comparte el JSON para transferir los ajustes a otro teléfono o a Sieve para Windows.", "备份二维码已隐藏敏感信息。扫码或分享 JSON 可将设置转移到其他手机或 Windows 版 Sieve。", "Cópia QR sem segredos. Leia o código ou partilhe o JSON para transferir as definições para outro telemóvel ou Sieve para Windows.", "Backup QR sem segredos. Leia o código ou compartilhe o JSON para transferir as configurações para outro celular ou Sieve para Windows.", "Sauvegarde QR sans secrets. Scannez le code ou partagez le JSON pour transférer les paramètres vers un autre téléphone ou Sieve pour Windows.", "गोपनीय जानकारी रहित QR बैकअप। दूसरे फ़ोन या Windows Sieve पर सेटिंग भेजने के लिए स्कैन करें या JSON शेयर करें।")
    "Bank Security Mode automatically activates on any Wi-Fi network not in your trusted list. e-Gov apps connect directly." -> select("In nicht vertrauenswürdigen WLANs wird der Bankschutz automatisch aktiviert. e-Gov-Apps verbinden sich direkt.", "Na neznanih omrežjih Wi-Fi se bančna zaščita vklopi samodejno. Aplikacije e-Gov se povežejo neposredno.", "La protección bancaria se activa en redes wifi que no sean de confianza. Las apps e-Gov se conectan directamente.", "未列入信任列表的 Wi-Fi 会自动开启银行防护。e-Gov 应用始终直连。", "A proteção bancária ativa-se em redes Wi-Fi não fidedignas. As aplicações e-Gov ligam-se diretamente.", "A proteção bancária é ativada em redes Wi-Fi não confiáveis. Aplicativos e-Gov se conectam diretamente.", "La protection bancaire s’active sur les réseaux Wi-Fi non approuvés. Les applis e-Gov se connectent directement.", "भरोसे की सूची से बाहर वाई-फ़ाई पर बैंक सुरक्षा अपने आप चालू होती है। e-Gov ऐप सीधे जुड़ते हैं।")
    "Trusted Wi-Fi Networks (@0)" -> select("Vertrauenswürdige WLANs (@0)", "Zaupanja vredna omrežja Wi-Fi (@0)", "Redes wifi de confianza (@0)", "受信任的 Wi-Fi (@0)", "Redes Wi-Fi de confiança (@0)", "Redes Wi-Fi confiáveis (@0)", "Wi-Fi approuvés (@0)", "भरोसेमंद वाई-फ़ाई (@0)")
    "Add current network: @0" -> select("Aktuelles Netz hinzufügen · @0", "Dodaj trenutno omrežje · @0", "Añadir red actual · @0", "添加当前网络 · @0", "Adicionar rede atual · @0", "Adicionar rede atual · @0", "Ajouter le réseau actuel · @0", "वर्तमान नेटवर्क जोड़ें · @0")
    "No trusted Wi-Fi added yet. Bank Security Mode stays active on all Wi-Fi networks." -> select("Keine vertrauenswürdigen WLANs. Bankschutz bleibt in allen WLANs aktiv.", "Ni zaupanja vrednih omrežij. Bančna zaščita ostaja aktivna povsod.", "No hay redes de confianza. La protección bancaria sigue activa en todas las wifi.", "暂无受信任的 Wi-Fi。所有 Wi-Fi 均启用银行防护。", "Sem redes de confiança. A proteção bancária mantém-se em todas as redes Wi-Fi.", "Sem redes confiáveis. A proteção bancária continua ativa em todas as redes Wi-Fi.", "Aucun Wi-Fi approuvé. La protection bancaire reste active sur tous les Wi-Fi.", "कोई भरोसेमंद वाई-फ़ाई नहीं। सभी वाई-फ़ाई पर बैंक सुरक्षा चालू है।")
    "Checks DNS integrity and TLS certificates" -> select("Prüft DNS-Integrität und TLS-Zertifikate", "Preveri celovitost DNS in potrdila TLS", "Comprueba la integridad DNS y los certificados TLS", "检查 DNS 完整性及 TLS 证书", "Verifica a integridade DNS e certificados TLS", "Verifica a integridade do DNS e certificados TLS", "Vérifie l’intégrité DNS et les certificats TLS", "DNS अखंडता और TLS प्रमाणपत्र जाँचता है")
    "No DPI mutation on banking traffic, encrypted DNS only" -> select("Bankverkehr unverändert, nur verschlüsseltes DNS", "Bančni promet brez sprememb DPI, samo šifrirani DNS", "Tráfico bancario sin cambios DPI, solo DNS cifrado", "银行流量不进行 DPI 修改，仅使用加密 DNS", "Tráfego bancário sem alterações DPI, apenas DNS cifrado", "Tráfego bancário sem alterações DPI, só DNS criptografado", "Trafic bancaire sans modification DPI, DNS chiffré uniquement", "बैंक ट्रैफ़िक में DPI बदलाव नहीं, केवल एन्क्रिप्टेड DNS")
    "Blocks plaintext HTTP on untrusted public Wi-Fi" -> select("Blockiert unverschlüsseltes HTTP in unsicheren öffentlichen WLANs", "Blokira nešifrirani HTTP na nezaupanja vrednih javnih omrežjih", "Bloquea HTTP sin cifrar en wifi pública no fiable", "在不受信任的公共 Wi-Fi 上拦截明文 HTTP", "Bloqueia HTTP não cifrado em Wi-Fi público não fiável", "Bloqueia HTTP sem criptografia em Wi-Fi público não confiável", "Bloque HTTP non chiffré sur les Wi-Fi publics non approuvés", "अविश्वसनीय सार्वजनिक वाई-फ़ाई पर असुरक्षित HTTP रोकता है")
    "Connect your own vless://, https://, http:// or socks5:// server. vless:// and socks5:// support full TCP+UDP (ideal for Eduroam gaming). e-Gov apps always bypass directly." -> select("Eigenen VLESS-, HTTPS-, HTTP- oder SOCKS5-Server verbinden. VLESS und SOCKS5 unterstützen TCP+UDP für Eduroam-Spiele. e-Gov bleibt direkt.", "Poveži svoj strežnik VLESS, HTTPS, HTTP ali SOCKS5. VLESS in SOCKS5 podpirata TCP+UDP za igre na Eduroamu. e-Gov ostane neposreden.", "Conecta tu servidor VLESS, HTTPS, HTTP o SOCKS5. VLESS y SOCKS5 admiten TCP+UDP para juegos en Eduroam. e-Gov siempre va directo.", "连接自己的 VLESS、HTTPS、HTTP 或 SOCKS5 服务器。VLESS 和 SOCKS5 支持 TCP+UDP，适合 Eduroam 游戏。e-Gov 始终直连。", "Ligue o seu servidor VLESS, HTTPS, HTTP ou SOCKS5. VLESS e SOCKS5 suportam TCP+UDP para jogos no Eduroam. e-Gov mantém ligação direta.", "Conecte seu servidor VLESS, HTTPS, HTTP ou SOCKS5. VLESS e SOCKS5 aceitam TCP+UDP para jogos no Eduroam. e-Gov usa conexão direta.", "Connectez votre serveur VLESS, HTTPS, HTTP ou SOCKS5. VLESS et SOCKS5 gèrent TCP+UDP pour les jeux sur Eduroam. e-Gov reste en direct.", "अपना VLESS, HTTPS, HTTP या SOCKS5 सर्वर जोड़ें। VLESS और SOCKS5 Eduroam गेम के लिए TCP+UDP चलाते हैं। e-Gov सीधे जुड़ता है।")
    "Active · Encrypted tunnel (e-Gov excluded)" -> select("Verschlüsselter Tunnel aktiv (außer e-Gov)", "Šifriran tunel deluje (razen e-Gov)", "Túnel cifrado activo (excepto e-Gov)", "加密隧道已启用（e-Gov 除外）", "Túnel cifrado ativo (exceto e-Gov)", "Túnel criptografado ativo (exceto e-Gov)", "Tunnel chiffré actif (sauf e-Gov)", "एन्क्रिप्टेड टनल चालू (e-Gov छोड़कर)")
    "Starts Sieve automatically after device restart" -> select("Startet Sieve nach einem Neustart automatisch", "Po ponovnem zagonu samodejno zažene Sieve", "Inicia Sieve al reiniciar el dispositivo", "设备重启后自动启动 Sieve", "Inicia o Sieve após reiniciar o dispositivo", "Inicia o Sieve após reiniciar o dispositivo", "Lance Sieve après redémarrage", "फ़ोन रीस्टार्ट होने पर Sieve शुरू करता है")
    "Auto KYK / Captive Portal Detection" -> select("KYK und Anmeldeportal erkennen", "Samodejno zaznaj KYK in prijavne portale", "Detección de KYK y portal cautivo", "自动检测 KYK 和认证门户", "Deteção de KYK e portal cativo", "Detecção de KYK e portal cativo", "Détection KYK et portail captif", "KYK और लॉगिन पोर्टल की पहचान")
    "Automatically enables dorm mode on campus/dorm Wi-Fi" -> select("Aktiviert den Wohnheimmodus im Campus- und Wohnheim-WLAN", "Samodejno vklopi način za domove v kampusu ali domu", "Activa el modo residencia en la wifi del campus o residencia", "校园和宿舍 Wi-Fi 自动开启宿舍模式", "Ativa o modo residência no Wi-Fi do campus ou residência", "Ativa o modo alojamento no Wi-Fi do campus ou alojamento", "Active le mode résidence sur le Wi-Fi du campus ou de la résidence", "कैंपस या छात्रावास के वाई-फ़ाई पर छात्रावास मोड चालू करता है")
    "Full IPv4 + IPv6 tunnel (prevents carrier IPv6 leaks)" -> select("Vollständiger IPv4- und IPv6-Tunnel gegen IPv6-Lecks", "Poln tunel IPv4 + IPv6 prepreči uhajanje IPv6", "Túnel IPv4 + IPv6 completo para evitar fugas IPv6", "完整 IPv4 + IPv6 隧道，防止运营商 IPv6 泄漏", "Túnel IPv4 + IPv6 completo evita fugas IPv6", "Túnel IPv4 + IPv6 completo evita vazamentos IPv6", "Tunnel IPv4 + IPv6 complet pour éviter les fuites IPv6", "पूरा IPv4 + IPv6 टनल, IPv6 लीक रोकता है")
    "Show Sieve card in notification bar while active (uses silent foreground service when off so internet never freezes)" -> select("Zeigt Sieve in der Statusleiste. Bei deaktivierter Anzeige hält ein stiller Vordergrunddienst die Verbindung aktiv.", "Prikaže Sieve v obvestilih. Ko je skrit, tiha storitev v ospredju ohranja povezavo.", "Muestra Sieve en notificaciones. Al ocultarlo, un servicio silencioso en primer plano mantiene la conexión.", "在通知栏显示 Sieve 卡片。关闭后由静默前台服务保持网络连接。", "Mostra o Sieve nas notificações. Quando oculto, um serviço silencioso em primeiro plano mantém a ligação.", "Mostra o Sieve nas notificações. Quando oculto, um serviço silencioso em primeiro plano mantém a conexão.", "Affiche Sieve dans les notifications. Une fois masqué, un service silencieux au premier plan maintient la connexion.", "सूचना पट्टी में Sieve दिखाएँ। छिपाने पर मौन अग्रभूमि सेवा कनेक्शन चालू रखती है।")
    "Live Speed & Counters in Notification" -> select("Live-Tempo und Zähler in der Benachrichtigung", "Hitrost in števci v obvestilu", "Velocidad y contadores en el aviso", "通知中显示实时速度和计数", "Velocidade e contadores na notificação", "Velocidade e contadores na notificação", "Débit et compteurs dans la notification", "सूचना में लाइव गति और गिनती")
    "Show ↓↑ KB/s speed, bypassed TLS and ad count in notification" -> select("Zeigt ↓↑ KB/s, TLS-Umgehungen und Werbezähler", "Prikaže ↓↑ KB/s, obhode TLS in število oglasov", "Muestra ↓↑ KB/s, conexiones TLS desbloqueadas y anuncios", "显示 ↓↑ KB/s、TLS 绕过数和广告数", "Mostra ↓↑ KB/s, ligações TLS desbloqueadas e anúncios", "Mostra ↓↑ KB/s, conexões TLS desbloqueadas e anúncios", "Affiche ↓↑ Ko/s, connexions TLS débloquées et publicités", "↓↑ KB/s, TLS बायपास और विज्ञापन गिनती दिखाएँ")
    "Hotspot Sharing (Cellular & Wi-Fi → Hotspot)" -> select("Hotspot-Freigabe (Mobilfunk und WLAN)", "Deljenje dostopne točke (mobilno in Wi-Fi)", "Compartir datos móviles y wifi por punto de acceso", "热点共享（移动数据和 Wi-Fi）", "Partilha por hotspot (dados móveis e Wi-Fi)", "Compartilhamento via roteador (dados móveis e Wi-Fi)", "Partage de connexion mobile et Wi-Fi", "हॉटस्पॉट शेयरिंग (मोबाइल और वाई-फ़ाई)")
    "Share Uncensored Sieve Over Hotspot" -> select("Freien Zugang über Sieve-Hotspot teilen", "Deli neomejen dostop Sieve prek dostopne točke", "Compartir acceso sin censura de Sieve", "通过热点共享 Sieve 畅通网络", "Partilhar acesso sem censura do Sieve", "Compartilhar acesso sem censura do Sieve", "Partager l’accès sans censure de Sieve", "हॉटस्पॉट से Sieve का खुला इंटरनेट शेयर करें")
    "Works for both Cellular → Hotspot and Wi-Fi → Hotspot. Automatically binds to your active Hotspot interface only (never public Wi-Fi)." -> select("Für Mobilfunk und WLAN. Bindet nur an den aktiven Hotspot, nie an öffentliches WLAN.", "Za mobilna omrežja in Wi-Fi. Uporabi le aktivno dostopno točko, nikoli javnega omrežja Wi-Fi.", "Para datos móviles y wifi. Solo usa el punto de acceso activo, nunca la wifi pública.", "支持移动数据及 Wi-Fi 共享。只绑定活跃热点，不绑定公共 Wi-Fi。", "Para dados móveis e Wi-Fi. Usa apenas o hotspot ativo, nunca o Wi-Fi público.", "Para dados móveis e Wi-Fi. Usa só o roteador ativo, nunca o Wi-Fi público.", "Pour réseau mobile et Wi-Fi. Utilise uniquement le point d’accès actif, jamais le Wi-Fi public.", "मोबाइल और वाई-फ़ाई दोनों पर चलता है। केवल सक्रिय हॉटस्पॉट से जुड़ता है, सार्वजनिक वाई-फ़ाई से नहीं।")
    "Hotspot Proxy Active · @0" -> select("Hotspot-Proxy aktiv · @0", "Posrednik dostopne točke deluje · @0", "Proxy del punto de acceso activo · @0", "热点代理已开启 · @0", "Proxy do hotspot ativo · @0", "Proxy do roteador ativo · @0", "Proxy du point d’accès actif · @0", "हॉटस्पॉट प्रॉक्सी चालू · @0")
    "Activates when Sieve connects · @0" -> select("Aktiv bei Sieve-Verbindung · @0", "Vklop ob povezavi Sieve · @0", "Se activa al conectar Sieve · @0", "连接 Sieve 后启用 · @0", "Ativa-se ao ligar o Sieve · @0", "Ativa ao conectar o Sieve · @0", "S’active à la connexion de Sieve · @0", "Sieve जुड़ने पर चालू · @0")
    "On the connected device, set Wi-Fi Proxy to @0:@1 (or Auto-Proxy PAC URL above) to route through Sieve." -> select("Am verbundenen Gerät den WLAN-Proxy auf @0:@1 oder die obige PAC-URL setzen, um Sieve zu nutzen.", "Za Sieve na povezani napravi nastavi posrednik Wi-Fi na @0:@1 ali zgornji URL PAC.", "En el dispositivo conectado, configura el proxy wifi en @0:@1 o usa la URL PAC anterior para pasar por Sieve.", "在已连接设备上将 Wi-Fi 代理设为 @0:@1 或上面的 PAC 地址，即可使用 Sieve。", "No dispositivo ligado, defina o proxy Wi-Fi para @0:@1 ou use o URL PAC acima para passar pelo Sieve.", "No dispositivo conectado, defina o proxy Wi-Fi como @0:@1 ou use a URL PAC acima para usar o Sieve.", "Sur l’appareil connecté, réglez le proxy Wi-Fi sur @0:@1 ou utilisez l’URL PAC ci-dessus pour passer par Sieve.", "जुड़े डिवाइस में Sieve चलाने के लिए वाई-फ़ाई प्रॉक्सी @0:@1 या ऊपर का PAC URL सेट करें।")
    "Enter a valid public https://, tls:// or dot:// URL." -> select("Gültige öffentliche https://-, tls://- oder dot://-URL eingeben.", "Vnesi veljaven javni URL https://, tls:// ali dot://.", "Introduce una URL pública válida https://, tls:// o dot://.", "请输入有效的公共 https://、tls:// 或 dot:// 地址。", "Introduza um URL público https://, tls:// ou dot:// válido.", "Digite uma URL pública https://, tls:// ou dot:// válida.", "Saisissez une URL publique https://, tls:// ou dot:// valide.", "मान्य सार्वजनिक https://, tls:// या dot:// URL लिखें।")
    "Local or corporate domains ending with these suffixes are resolved via your local network DNS instead of DoH." -> select("Lokale oder interne Domains mit diesen Endungen verwenden das lokale DNS statt DoH.", "Lokalne ali službene domene s temi končnicami uporablja lokalni DNS namesto DoH.", "Los dominios locales o corporativos con estos sufijos usan DNS local en vez de DoH.", "这些后缀的本地或公司域名使用本地 DNS 解析，不使用 DoH。", "Domínios locais ou empresariais com estes sufixos usam DNS local em vez de DoH.", "Domínios locais ou corporativos com esses sufixos usam DNS local em vez de DoH.", "Ces suffixes utilisent le DNS local plutôt que DoH pour les domaines locaux ou d’entreprise.", "इन प्रत्ययों वाले स्थानीय या कंपनी डोमेन DoH की जगह स्थानीय DNS इस्तेमाल करते हैं।")
    "e.g. corp, office.lan" -> select("z. B. corp, office.lan", "npr. corp, office.lan", "p. ej., corp, office.lan", "例如 corp、office.lan", "Ex. corp, office.lan", "Ex. corp, office.lan", "Ex. corp, office.lan", "जैसे corp, office.lan")
    "Transfer your custom sites, groups, packs, ad rules and DoH settings to another phone or Windows Sieve via JSON file or QR code." -> select("Websites, Gruppen, Pakete, Werberegeln und DoH per JSON oder QR an ein anderes Telefon oder Sieve für Windows übertragen.", "Prenesi strani, skupine, pakete, pravila oglasov in DoH na drug telefon ali Sieve za Windows z JSON ali QR.", "Transfiere sitios, grupos, paquetes, reglas y DoH a otro teléfono o a Sieve para Windows mediante JSON o QR.", "通过 JSON 或二维码将网站、分组、规则包、广告规则及 DoH 设置转移至其他手机或 Windows 版 Sieve。", "Transfira sites, grupos, pacotes, regras de anúncios e DoH para outro telemóvel ou Sieve para Windows via JSON ou QR.", "Transfira sites, grupos, pacotes, regras de anúncios e DoH para outro celular ou Sieve para Windows via JSON ou QR.", "Transférez sites, groupes, packs, règles publicitaires et DoH vers un autre téléphone ou Sieve pour Windows par JSON ou QR.", "JSON या QR से साइटें, समूह, पैक, विज्ञापन नियम और DoH सेटिंग दूसरे फ़ोन या Windows Sieve में भेजें।")
    "• Quick Settings tile & Home Screen widget supported.\n• Ad blocker works locally on Eduroam and GSBWiFi." -> select("Schnelleinstellung und Startbildschirm-Widget verfügbar. Werbung wird in Eduroam und GSBWiFi lokal blockiert.", "Na voljo sta hitra ploščica in gradnik. Oglasi se na Eduroamu in GSBWiFi blokirajo lokalno.", "Admite acceso rápido y widget de inicio. Bloqueo local de anuncios en Eduroam y GSBWiFi.", "支持快捷设置磁贴和桌面小组件。Eduroam 和 GSBWiFi 下可本地拦截广告。", "Atalho rápido e widget disponíveis. Bloqueio local de anúncios no Eduroam e GSBWiFi.", "Atalho rápido e widget disponíveis. Bloqueio local de anúncios no Eduroam e GSBWiFi.", "Tuile rapide et widget d’accueil disponibles. Blocage local des pubs sur Eduroam et GSBWiFi.", "त्वरित सेटिंग टाइल और होम विजेट उपलब्ध। Eduroam और GSBWiFi पर विज्ञापन स्थानीय रूप से रुकते हैं।")
    "Privacy Guarantee: Domain names, URLs, IP addresses, Wi-Fi names, and secrets are never recorded / auto-masked. Saved daily in Download/SieveLog (max 30 days); never leaves your device unless you share it." -> select("Domains, URLs, IPs, WLAN-Namen und Geheimnisse werden ausgelassen oder maskiert. Täglich unter Download/SieveLog, höchstens 30 Tage. Nur du kannst sie teilen.", "Domene, URL-ji, IP-ji, imena Wi-Fi in skrivnosti se izpustijo ali zakrijejo. Dnevno v Download/SieveLog do 30 dni. Napravo zapustijo le ob deljenju.", "Se omiten u ocultan dominios, URL, IP, nombres wifi y secretos. Guardado diario en Download/SieveLog hasta 30 días. Solo salen si los compartes.", "域名、网址、IP、Wi-Fi 名称和密钥不会记录或将自动隐藏。每日保存在 Download/SieveLog，最多 30 天。只有主动分享才会离开设备。", "Domínios, URL, IP, nomes Wi-Fi e segredos são omitidos ou ocultados. Registo diário em Download/SieveLog até 30 dias. Só sai se o partilhar.", "Domínios, URLs, IPs, nomes Wi-Fi e segredos são omitidos ou ocultados. Registro diário em Download/SieveLog por até 30 dias. Só sai se você compartilhar.", "Domaines, URL, IP, noms Wi-Fi et secrets sont omis ou masqués. Enregistrement quotidien dans Download/SieveLog pendant 30 jours maximum. Aucun envoi sans partage.", "डोमेन, URL, IP, वाई-फ़ाई नाम और गोपनीय डेटा दर्ज नहीं होते या छिप जाते हैं। रोज़ Download/SieveLog में 30 दिन तक रहते हैं। केवल शेयर करने पर बाहर जाते हैं।")
    "Anonymously records VPN lifecycle, network switches, DPI strategy counters, power/memory health, and crash traces." -> select("Erfasst anonym VPN-Vorgänge, Netzwechsel, DPI-Zähler, Strom- und Speicherwerte sowie Abstürze.", "Anonimno beleži delovanje VPN, menjave omrežja, števce DPI, porabo energije, pomnilnik in sesutja.", "Registra de forma anónima actividad VPN, cambios de red, contadores DPI, energía, memoria y fallos.", "匿名记录 VPN 生命周期、网络切换、DPI 策略计数、电源与内存状态和崩溃信息。", "Regista anonimamente o ciclo da VPN, mudanças de rede, contadores DPI, energia, memória e falhas.", "Registra anonimamente o ciclo da VPN, trocas de rede, contadores DPI, energia, memória e falhas.", "Enregistre anonymement l’activité VPN, les changements réseau, les compteurs DPI, l’énergie, la mémoire et les plantages.", "VPN गतिविधि, नेटवर्क बदलाव, DPI गिनती, बिजली, मेमोरी और क्रैश की जानकारी गुमनाम रूप से दर्ज करता है।")
    "Storage: @0 KB · @1 days" -> select("Speicher · @0 KB · @1 Tage", "Prostor · @0 KB · @1 dni", "Espacio · @0 KB · @1 días", "存储 · @0 KB · @1 天", "Espaço · @0 KB · @1 dias", "Espaço · @0 KB · @1 dias", "Stockage · @0 Ko · @1 jours", "स्टोरेज · @0 KB · @1 दिन")
    "Folder: @0 (saved daily)" -> select("Ordner · @0 (täglich)", "Mapa · @0 (dnevno)", "Carpeta · @0 (diario)", "文件夹 · @0（每日保存）", "Pasta · @0 (diariamente)", "Pasta · @0 (diariamente)", "Dossier · @0 (quotidien)", "फ़ोल्डर · @0 (रोज़ाना)")
    "Drops a timestamped diagnostic marker with live memory, power, network, and engine counters. Any URL/domain/IP in your note is auto-masked." -> select("Markiert Uhrzeit, Speicher, Strom, Netzwerk und Motorzähler. URLs, Domains und IPs in Notizen werden maskiert.", "Označi čas, pomnilnik, energijo, omrežje in števce pogona. URL-ji, domene in IP-ji v opombi se zakrijejo.", "Marca hora, memoria, energía, red y contadores del motor. Oculta URL, dominios e IP de la nota.", "标记时间、内存、电源、网络和引擎计数。备注中的网址、域名和 IP 会自动隐藏。", "Marca hora, memória, energia, rede e contadores do motor. Oculta URL, domínios e IP na nota.", "Marca hora, memória, energia, rede e contadores do motor. Oculta URLs, domínios e IPs na nota.", "Marque l’heure, la mémoire, l’énergie, le réseau et les compteurs du moteur. Masque URL, domaines et IP de la note.", "समय, मेमोरी, बिजली, नेटवर्क और इंजन गिनती दर्ज करता है। नोट के URL, डोमेन और IP छिप जाते हैं।")
    "All locally stored daily diagnostic logs will be permanently cleared." -> select("Alle lokalen Diagnoseprotokolle werden dauerhaft gelöscht.", "Vsi lokalni dnevniki bodo trajno izbrisani.", "Se borrarán definitivamente los registros locales.", "所有本地每日诊断日志将永久清除。", "Os registos locais serão apagados definitivamente.", "Os registros locais serão apagados permanentemente.", "Tous les journaux locaux seront définitivement effacés.", "सभी स्थानीय जाँच लॉग स्थायी रूप से हटेंगे।")
    "Write failed. Check device storage space." -> select("Schreibfehler. Speicherplatz prüfen.", "Zapis ni uspel. Preveri prostor.", "Error al escribir. Comprueba el espacio.", "写入失败，请检查存储空间。", "Erro de escrita. Verifique o espaço.", "Erro de gravação. Verifique o espaço.", "Échec d’écriture. Vérifiez l’espace libre.", "लिखना विफल। स्टोरेज जाँचें।")
    "Daily logs are automatically saved in @0. Pick any day below to inspect." -> select("Täglich unter @0 gespeichert. Tag auswählen.", "Dnevniki se shranijo v @0. Izberi dan.", "Guardado diario en @0. Elige un día.", "每日日志自动保存在 @0。请选择日期。", "Registos diários em @0. Escolha um dia.", "Registros diários em @0. Escolha um dia.", "Journaux quotidiens dans @0. Choisissez un jour.", "लॉग रोज़ @0 में सेव होते हैं। दिन चुनें।")
    "Connect Sieve above to activate shield" -> select("Oben verbinden, um den Schutz zu aktivieren", "Za zaščito zgoraj poveži Sieve", "Conecta Sieve arriba para activar la protección", "请在上方连接 Sieve 以启用防护", "Ligue o Sieve acima para ativar a proteção", "Conecte o Sieve acima para ativar a proteção", "Connectez Sieve ci-dessus pour activer la protection", "सुरक्षा के लिए ऊपर Sieve जोड़ें")
    "Unknown Wi-Fi · Bank mode auto-enabled" -> select("Unbekanntes WLAN · Bankschutz automatisch aktiv", "Neznan Wi-Fi · samodejna bančna zaščita", "Wifi desconocida · protección bancaria automática", "未知 Wi-Fi · 银行防护已自动开启", "Wi-Fi desconhecido · proteção bancária automática", "Wi-Fi desconhecido · proteção bancária automática", "Wi-Fi inconnu · protection bancaire automatique", "अनजान वाई-फ़ाई · बैंक सुरक्षा अपने आप चालू")
    "Untrusted Wi-Fi · Bank mode auto-enabled" -> select("Nicht vertrauenswürdiges WLAN · Bankschutz aktiv", "Nezaupanja vreden Wi-Fi · bančna zaščita deluje", "Wifi no fiable · protección bancaria activa", "不受信任的 Wi-Fi · 银行防护已自动开启", "Wi-Fi não fiável · proteção bancária ativa", "Wi-Fi não confiável · proteção bancária ativa", "Wi-Fi non approuvé · protection bancaire active", "अविश्वसनीय वाई-फ़ाई · बैंक सुरक्षा चालू")
    "Trusted Wi-Fi (@0) · e-Gov direct" -> select("Vertrauenswürdiges WLAN (@0) · e-Gov direkt", "Zaupanja vreden Wi-Fi (@0) · e-Gov neposredno", "Wifi de confianza (@0) · e-Gov directo", "受信任的 Wi-Fi (@0) · e-Gov 直连", "Wi-Fi de confiança (@0) · e-Gov direto", "Wi-Fi confiável (@0) · e-Gov direto", "Wi-Fi approuvé (@0) · e-Gov direct", "भरोसेमंद वाई-फ़ाई (@0) · e-Gov सीधा")
    "e-Gov direct · Custom tunnel on" -> select("e-Gov direkt · Eigener Tunnel aktiv", "e-Gov neposredno · lasten tunel deluje", "e-Gov directo · Túnel propio activo", "e-Gov 直连 · 自定义隧道已开启", "e-Gov direto · Túnel próprio ativo", "e-Gov direto · Túnel próprio ativo", "e-Gov direct · Tunnel personnalisé actif", "e-Gov सीधा · निजी टनल चालू")
    "e-Gov direct · Encrypted DNS for banks" -> select("e-Gov direkt · Verschlüsseltes DNS für Banken", "e-Gov neposredno · šifrirani DNS za banke", "e-Gov directo · DNS cifrado para bancos", "e-Gov 直连 · 银行加密 DNS", "e-Gov direto · DNS cifrado para bancos", "e-Gov direto · DNS criptografado para bancos", "e-Gov direct · DNS chiffré pour les banques", "e-Gov सीधा · बैंकों का एन्क्रिप्टेड DNS")
    " • @0 blocked" -> select(" • @0 blockiert", " • blokirano @0", " • @0 bloqueados", " • 已拦截 @0", " • @0 bloqueados", " • @0 bloqueados", " • @0 bloqués", " • @0 रोके")
    "THREAT DETECTED (@0 ms)" -> select("BEDROHUNG ERKANNT (@0 ms)", "ZAZNANA GROŽNJA (@0 ms)", "AMENAZA DETECTADA (@0 ms)", "检测到威胁 (@0 ms)", "AMEAÇA DETETADA (@0 ms)", "AMEAÇA DETECTADA (@0 ms)", "MENACE DÉTECTÉE (@0 ms)", "खतरा मिला (@0 ms)")
    "CAUTION · PROTECTED BY SIEVE (@0 ms)" -> select("ACHTUNG · SIEVE SCHÜTZT DICH (@0 ms)", "POZOR · SIEVE TE VARUJE (@0 ms)", "PRECAUCIÓN · SIEVE TE PROTEGE (@0 ms)", "注意 · SIEVE 正在保护你 (@0 ms)", "ATENÇÃO · PROTEÇÃO SIEVE (@0 ms)", "ATENÇÃO · PROTEÇÃO SIEVE (@0 ms)", "ATTENTION · PROTECTION SIEVE (@0 ms)", "सावधान · SIEVE सुरक्षा चालू (@0 ms)")
    "WI-FI NETWORK CLEAN (@0 ms)" -> select("WLAN UNAUFFÄLLIG (@0 ms)", "WI-FI BREZ TEŽAV (@0 ms)", "WIFI SIN AMENAZAS (@0 ms)", "Wi-Fi 未发现威胁 (@0 ms)", "WI-FI SEM AMEAÇAS (@0 ms)", "WI-FI SEM AMEAÇAS (@0 ms)", "WI-FI SANS MENACE (@0 ms)", "वाई-फ़ाई में खतरा नहीं मिला (@0 ms)")
    "Network" -> select("Netzwerk", "Omrežje", "Red", "网络", "Rede", "Rede", "Réseau", "नेटवर्क")
    "Ads" -> select("Werbung", "Oglasi", "Anuncios", "广告", "Anúncios", "Anúncios", "Publicités", "विज्ञापन")
    "Sieve Wi-Fi Security Alert" -> select("Sieve-WLAN-Sicherheitswarnung", "Varnostno opozorilo Wi-Fi Sieve", "Alerta wifi de Sieve", "Sieve Wi-Fi 安全警告", "Alerta de segurança Wi-Fi do Sieve", "Alerta de segurança Wi-Fi do Sieve", "Alerte de sécurité Wi-Fi Sieve", "Sieve वाई-फ़ाई सुरक्षा चेतावनी")
    "Sieve Protection Status" -> select("Sieve-Schutzstatus", "Stanje zaščite Sieve", "Estado de protección de Sieve", "Sieve 防护状态", "Estado da proteção Sieve", "Status da proteção Sieve", "État de la protection Sieve", "Sieve सुरक्षा स्थिति")
    "Shown while the local DPI & encrypted DNS gateway is active." -> select("Sichtbar bei aktivem lokalem DPI- und DNS-Verschlüsselungs-Gateway.", "Prikazano med delovanjem lokalnega prehoda DPI in šifriranega DNS.", "Visible cuando está activa la puerta de enlace local DPI y DNS cifrado.", "本地 DPI 和加密 DNS 网关运行时显示。", "Visível com o gateway local de DPI e DNS cifrado ativo.", "Visível com o gateway local de DPI e DNS criptografado ativo.", "Visible lorsque la passerelle locale DPI et DNS chiffré est active.", "स्थानीय DPI और एन्क्रिप्टेड DNS गेटवे चालू होने पर दिखता है।")
    "Sieve Background Service" -> select("Sieve-Hintergrunddienst", "Storitev Sieve v ozadju", "Servicio de Sieve en segundo plano", "Sieve 后台服务", "Serviço Sieve em segundo plano", "Serviço Sieve em segundo plano", "Service Sieve en arrière-plan", "Sieve बैकग्राउंड सेवा")
    "Minimal silent channel keeping VPN sockets alive when status notification is hidden." -> select("Hält VPN-Verbindungen bei ausgeblendeter Statusmeldung lautlos aktiv.", "Tiho ohranja povezave VPN ob skritem stanju.", "Mantiene la VPN activa en silencio al ocultar el estado.", "隐藏状态通知时，通过静默通道保持 VPN 连接。", "Mantém a VPN ativa em silêncio quando o estado está oculto.", "Mantém a VPN ativa em silêncio quando o status está oculto.", "Maintient le VPN actif en silence si l’état est masqué.", "स्थिति सूचना छिपने पर VPN चुपचाप चालू रखता है।")
    "Wi-Fi Security Alerts" -> select("WLAN-Sicherheitswarnungen", "Varnostna opozorila Wi-Fi", "Alertas de seguridad wifi", "Wi-Fi 安全警告", "Alertas de segurança Wi-Fi", "Alertas de segurança Wi-Fi", "Alertes de sécurité Wi-Fi", "वाई-फ़ाई सुरक्षा चेतावनियाँ")
    "Alerts when MITM or certificate spoofing is detected on public Wi-Fi." -> select("Warnt vor MITM und gefälschten Zertifikaten in öffentlichen WLANs.", "Opozori na MITM ali ponarejena potrdila na javnem Wi-Fi.", "Avisa de MITM o certificados falsos en wifi pública.", "在公共 Wi-Fi 检测到中间人攻击或伪造证书时警告。", "Avisa sobre MITM ou certificados falsos em Wi-Fi público.", "Alerta sobre MITM ou certificados falsos em Wi-Fi público.", "Signale les attaques MITM ou les faux certificats sur Wi-Fi public.", "सार्वजनिक वाई-फ़ाई पर MITM या जाली प्रमाणपत्र की चेतावनी देता है।")
    "Sieve Active" -> select("Sieve aktiv", "Sieve deluje", "Sieve activo", "Sieve 已开启", "Sieve ativo", "Sieve ativo", "Sieve actif", "Sieve चालू")
    "Bank Shield" -> select("Bankschutz", "Bančna zaščita", "Protección bancaria", "银行防护", "Proteção bancária", "Proteção bancária", "Protection bancaire", "बैंक सुरक्षा")
    "Sieve Ready" -> select("Sieve bereit", "Sieve je pripravljen", "Sieve listo", "Sieve 已就绪", "Sieve pronto", "Sieve pronto", "Sieve prêt", "Sieve तैयार")
    "Ad" -> select("Werbung", "Oglas", "Anuncio", "广告", "Anúncio", "Anúncio", "Publicité", "विज्ञापन")
    "Tap to connect" -> select("Zum Verbinden tippen", "Tapni za povezavo", "Toca para conectar", "点按连接", "Toque para ligar", "Toque para conectar", "Touchez pour connecter", "जुड़ने के लिए टैप करें")
    "Stop" -> select("STOPPEN", "USTAVI", "DETENER", "停止", "PARAR", "PARAR", "ARRÊTER", "रोकें")
    "Scan" -> select("Prüfen", "Preglej", "Analizar", "检测", "Analisar", "Analisar", "Analyser", "स्कैन करें")
    "Filter the noise, free the internet." -> select("Störungen filtern, frei surfen.", "Odstrani motnje in brskaj svobodno.", "Filtra el ruido y navega en libertad.", "过滤干扰，自由上网。", "Filtre o ruído e navegue em liberdade.", "Filtre o ruído e navegue em liberdade.", "Filtrez le bruit, naviguez librement.", "रुकावटें हटाएँ, खुलकर इंटरनेट चलाएँ।")
    "Protection On" -> select("Schutz aktiv", "Zaščita deluje", "Protección activa", "保护已开启", "Proteção ativa", "Proteção ativa", "Protection active", "सुरक्षा चालू है")
    "Off" -> select("Aus", "Izklopljeno", "Desactivado", "已关闭", "Desativado", "Desativado", "Désactivé", "बंद")
    "AdBlock" -> select("Werbeblocker", "Blokiranje oglasov", "Bloqueador de anuncios", "广告拦截", "Bloqueador de anúncios", "Bloqueador de anúncios", "Bloqueur de publicités", "विज्ञापन अवरोधक")
    "STOP" -> select("STOPPEN", "USTAVI", "DETENER", "停止", "PARAR", "PARAR", "ARRÊTER", "रोकें")
    "CONNECT" -> select("VERBINDEN", "POVEŽI", "CONECTAR", "连接", "LIGAR", "CONECTAR", "CONNECTER", "कनेक्ट करें")
    "Sieve Active · @0" -> select("Sieve aktiv · @0", "Sieve deluje · @0", "Sieve activo · @0", "Sieve 已开启 · @0", "Sieve ativo · @0", "Sieve ativo · @0", "Sieve actif · @0", "Sieve चालू · @0")
    "Connection dropped" -> select("Verbindung abgebrochen", "Povezava prekinjena", "Conexión interrumpida", "连接中断", "Ligação interrompida", "Conexão perdida", "Connexion interrompue", "कनेक्शन टूटा")
    "Site won't load" -> select("Website lädt nicht", "Stran se ne naloži", "El sitio no carga", "网站无法加载", "O site não carrega", "O site não carrega", "Site inaccessible", "साइट लोड नहीं होती")
    "Slow / 0 byte" -> select("Langsam / 0 Byte", "Počasi / 0 bajtov", "Lento / 0 bytes", "缓慢 / 0 字节", "Lento / 0 bytes", "Lento / 0 bytes", "Lent / 0 octet", "धीमा / 0 बाइट")
    "Wi-Fi ↔ Cellular switch" -> select("WLAN ↔ Mobilfunk", "Wi-Fi ↔ mobilno omrežje", "Cambio wifi ↔ datos móviles", "Wi-Fi 与移动数据切换", "Wi-Fi ↔ dados móveis", "Wi-Fi ↔ dados móveis", "Wi-Fi ↔ réseau mobile", "वाई-फ़ाई ↔ मोबाइल बदलाव")
    "Battery / Background freeze" -> select("Akku / Hintergrund hängt", "Baterija / zastoj v ozadju", "Batería / bloqueo en segundo plano", "电池 / 后台冻结", "Bateria / bloqueio em segundo plano", "Bateria / travamento em segundo plano", "Batterie / blocage en arrière-plan", "बैटरी / बैकग्राउंड रुकना")
    "AdBlock false positive" -> select("Fälschlich als Werbung blockiert", "Napačno blokiran oglas", "Falso positivo del bloqueador", "广告拦截误判", "Falso positivo do bloqueador", "Falso positivo do bloqueador", "Faux positif du bloqueur", "गलत विज्ञापन अवरोध")
    "Hotspot issue" -> select("Hotspot-Problem", "Težava dostopne točke", "Problema del punto de acceso", "热点问题", "Problema de hotspot", "Problema do roteador", "Problème de point d’accès", "हॉटस्पॉट समस्या")
    "Other" -> select("Sonstiges", "Drugo", "Otro", "其他", "Outro", "Outro", "Autre", "अन्य")
    "Fast & Serverless" -> select("Schnell und ohne Server", "Hitro in brez strežnika", "Rápido y sin servidor", "高速且无需服务器", "Rápido e sem servidor", "Rápido e sem servidor", "Rapide et sans serveur", "तेज़ और सर्वर रहित")
    "No remote VPN server. Your traffic stays on your phone; encrypted DNS and DPI bypass only run for restricted sites." -> select("Kein externer VPN-Server. Der Datenverkehr bleibt auf deinem Gerät. Verschlüsseltes DNS und DPI-Umgehung greifen nur bei gesperrten Seiten.", "Brez oddaljenega strežnika VPN. Promet ostane na telefonu. Šifrirani DNS in obhod DPI delujeta le za omejene strani.", "Sin servidor VPN remoto. El tráfico queda en tu teléfono. El DNS cifrado y la evasión de DPI solo se usan en sitios restringidos.", "无需远程 VPN 服务器。流量留在手机上，仅受限网站使用加密 DNS 和 DPI 绕过。", "Sem servidor VPN remoto. O tráfego fica no telemóvel. DNS cifrado e contorno de DPI só em sites restritos.", "Sem servidor VPN remoto. O tráfego fica no celular. DNS criptografado e contorno de DPI só em sites restritos.", "Sans serveur VPN distant, le trafic reste sur le téléphone. DNS chiffré et contournement DPI réservés aux sites restreints.", "रिमोट VPN सर्वर नहीं। ट्रैफ़िक फ़ोन पर रहता है। केवल प्रतिबंधित साइटों पर एन्क्रिप्टेड DNS और DPI बायपास चलते हैं।")
    "Games and normal sites stay at full speed." -> select("Spiele und normale Seiten behalten ihr Tempo.", "Igre in običajne strani ostanejo hitre.", "Los juegos y sitios normales mantienen toda la velocidad.", "游戏和普通网站保持全速。", "Jogos e sites normais mantêm a velocidade.", "Jogos e sites normais mantêm a velocidade.", "Jeux et sites ordinaires gardent leur débit.", "गेम और सामान्य साइटें पूरी गति से चलती हैं।")
    "Eduroam & GSBWiFi Ready" -> select("Bereit für Eduroam und GSBWiFi", "Pripravljeno za Eduroam in GSBWiFi", "Compatible con Eduroam y GSBWiFi", "支持 Eduroam 和 GSBWiFi", "Compatível com Eduroam e GSBWiFi", "Compatível com Eduroam e GSBWiFi", "Compatible Eduroam et GSBWiFi", "Eduroam और GSBWiFi के लिए तैयार")
    "Blocks ads locally on-device. Works smoothly on campus Eduroam and dorm GSBWiFi without breaking internet." -> select("Blockiert Werbung auf dem Gerät. Funktioniert im Eduroam am Campus und im GSBWiFi im Wohnheim ohne Verbindungsabbruch.", "Oglase blokira na napravi brez prekinitve povezave z Eduroamom v kampusu ali GSBWiFi v domu.", "Bloquea anuncios en el dispositivo sin interrumpir Eduroam en el campus ni GSBWiFi en la residencia.", "在设备上拦截广告，保持校园 Eduroam 和宿舍 GSBWiFi 正常联网。", "Bloqueia anúncios no dispositivo sem interromper o Eduroam do campus ou o GSBWiFi da residência.", "Bloqueia anúncios no dispositivo sem interromper o Eduroam do campus ou o GSBWiFi do alojamento.", "Bloque les publicités sur l’appareil sans interrompre Eduroam sur le campus ni GSBWiFi en résidence.", "डिवाइस पर ही विज्ञापन रोकता है। कैंपस Eduroam और छात्रावास GSBWiFi पर कनेक्शन बना रहता है।")
    "Captive portal login pages always remain accessible." -> select("Anmeldeportale bleiben erreichbar.", "Prijavne strani so vedno dostopne.", "Las páginas de inicio de sesión siguen accesibles.", "网络登录页面始终可访问。", "As páginas de acesso continuam disponíveis.", "As páginas de login continuam acessíveis.", "Les portails de connexion restent accessibles.", "नेटवर्क लॉगिन पेज हमेशा खुलते हैं।")
    "Trusted Wi-Fi & Bank Shield" -> select("Vertrauenswürdige WLANs und Bankschutz", "Zaupanja vreden Wi-Fi in bančna zaščita", "Wifi de confianza y protección bancaria", "受信任的 Wi-Fi 和银行防护", "Wi-Fi de confiança e proteção bancária", "Wi-Fi confiável e proteção bancária", "Wi-Fi approuvé et protection bancaire", "भरोसेमंद वाई-फ़ाई और बैंक सुरक्षा")
    "Add your home or work Wi-Fi as trusted in Settings. Bank Security Mode turns on automatically on unknown Wi-Fi." -> select("Markiere dein privates oder berufliches WLAN in den Einstellungen als vertrauenswürdig. In unbekannten WLANs startet der Bankschutz automatisch.", "V nastavitvah označi domače ali službeno omrežje kot zaupanja vredno. V neznanih omrežjih se bančna zaščita vklopi samodejno.", "Marca la wifi de casa o del trabajo como fiable en Ajustes. La protección bancaria se activa en redes desconocidas.", "在设置中将家中或公司的 Wi-Fi 加入信任列表。连接未知 Wi-Fi 时自动开启银行防护。", "Adicione a rede de casa ou do trabalho às redes de confiança nas definições. Em redes desconhecidas, a proteção bancária ativa-se automaticamente.", "Adicione o Wi-Fi de casa ou do trabalho às redes confiáveis nas configurações. A proteção bancária é ativada em redes desconhecidas.", "Approuvez votre Wi-Fi personnel ou professionnel dans les paramètres. La protection bancaire s’active sur les réseaux inconnus.", "सेटिंग में घर या दफ़्तर का वाई-फ़ाई भरोसेमंद बनाएँ। अनजान नेटवर्क पर बैंक सुरक्षा अपने आप चालू होती है।")
    "e-Gov apps always connect directly without interference." -> select("e-Gov-Apps verbinden sich immer direkt.", "Aplikacije e-Gov se vedno povežejo neposredno.", "Las apps e-Gov siempre se conectan directamente.", "e-Gov 应用始终直接连接。", "As aplicações e-Gov ligam-se sempre diretamente.", "Os aplicativos e-Gov sempre se conectam diretamente.", "Les applis e-Gov se connectent toujours directement.", "e-Gov ऐप हमेशा सीधे जुड़ते हैं।")
    "You're in Control" -> select("Du hast die Kontrolle", "Ti odločaš", "Tú tienes el control", "由你掌控", "O controlo é seu", "Você tem o controle", "Vous gardez la main", "नियंत्रण आपके हाथ में")
    "Add sites in Packs, exclude apps in Apps, test your line in Live. Don't forget to disable battery restriction." -> select("Unter Pakete Websites hinzufügen, unter Apps Ausnahmen wählen und unter Live die Verbindung testen. Akkubeschränkung ausschalten.", "V Paketih dodaj strani, v Aplikacijah izberi izjeme in v razdelku V živo preveri povezavo. Izklopi omejitev baterije.", "Añade sitios en Paquetes, excluye apps en Aplicaciones y prueba la conexión en En vivo. Desactiva la restricción de batería.", "在规则包中添加网站，在应用中排除应用，在实时中测试连接。记得取消电池限制。", "Adicione sites em Pacotes, exclua aplicações em Aplicações e teste a ligação em Em direto. Desative a restrição de bateria.", "Adicione sites em Pacotes, exclua aplicativos em Aplicativos e teste a conexão em Ao vivo. Desative a restrição de bateria.", "Ajoutez des sites dans Packs, excluez des applis dans Applis et testez la connexion dans En direct. Désactivez la restriction de batterie.", "पैक में साइटें जोड़ें, ऐप में अपवाद चुनें और लाइव में कनेक्शन जाँचें। बैटरी पाबंदी हटाना न भूलें।")
    "GitHub / Direct APK" -> select("GitHub / Direkte APK", "GitHub / Neposredni APK", "GitHub / APK directo", "GitHub / 直接安装 APK", "GitHub / APK direto", "GitHub / APK direto", "GitHub / APK direct", "GitHub / सीधी APK")
    else -> en
}
