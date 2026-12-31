use serde::{Deserialize, Serialize};
use std::fs;
use std::net::IpAddr;
use std::path::Path;

use crate::log_bus::log_line;
use crate::paths::{atomic_write_string, AppPaths};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IspPreset {
    #[default]
    Auto,
    Superonline,
    TurkTelecom,
    TurkNet,
    Vodafone,
    Kablonet,
    Millenicom,
    GsbWifi,
}

impl IspPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Otomatik",
            Self::Superonline => "Turkcell Superonline",
            Self::TurkTelecom => "Türk Telekom",
            Self::TurkNet => "TurkNet",
            Self::Vodafone => "Vodafone",
            Self::Kablonet => "Kablonet",
            Self::Millenicom => "Millenicom",
            Self::GsbWifi => "GSBWIFI (KYK Yurt Ağı)",
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BypassMode {
    Turbo,
    #[default]
    Balanced,
    Strong,
}

impl BypassMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Turbo => "Turbo (Hızlı)",
            Self::Balanced => "Dengeli (Önerilen)",
            Self::Strong => "Güçlü (Eski Hat / OOB)",
        }
    }

    pub fn allows_oob(self) -> bool {
        matches!(self, Self::Strong)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationMode {
    #[default]
    SmartAuto,
    WhitelistOnly,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DohProvider {
    #[default]
    Auto,
    Cloudflare,
    Google,
    AdGuard,
    AdGuardAdBlock,
    OpenDns,
    Custom,
}

impl DohProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Otomatik (En Hızlı)",
            Self::Cloudflare => "Cloudflare (1.1.1.1)",
            Self::Google => "Google (8.8.8.8)",
            Self::AdGuard => "AdGuard (Standart)",
            Self::AdGuardAdBlock => "AdGuard (Reklam Engel)",
            Self::OpenDns => "OpenDNS",
            Self::Custom => "Özel DoH / DoT",
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotspotMode {
    #[default]
    DnsAndProxy,
    ProxyOnly,
}

fn default_true() -> bool {
    true
}

/// Built-in, always-on anti-cheat & game client executables (lowercase basenames).
/// Active whenever `eduroam_gaming_mode` is false; cannot be disabled in normal settings.
pub const BUILTIN_ANTICHEAT_APPS: &[&str] = &[
    // Riot Vanguard & Riot Games
    "vgc.exe",
    "vgtray.exe",
    "vgm.exe",
    "valorant-win64-shipping.exe",
    "league of legends.exe",
    "leagueclient.exe",
    "leagueclientux.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    // Easy Anti-Cheat (EAC)
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "easyanticheat_setup.exe",
    // BattlEye (plus `*_be.exe` suffix check in ProcessTracker)
    "beservice.exe",
    "beservice_x64.exe",
    // FACEIT Anti-Cheat
    "faceitclient.exe",
    "faceitservice.exe",
    // Valve VAC / Steam
    "steam.exe",
    "steamservice.exe",
    "steamwebhelper.exe",
    "cs2.exe",
    "csgo.exe",
    "dota2.exe",
    // EA Javelin (EA AntiCheat)
    "eaanticheat.gameservice.exe",
    "eaanticheat.gameservicelauncher.exe",
    "eaanticheat.installer.exe",
];

/// Custom user-excluded apps start empty; built-in anti-cheat executables live exclusively in
/// `BUILTIN_ANTICHEAT_APPS` so Eduroam Gaming Mode can cleanly toggle them without colliding.
fn default_excluded_apps() -> Vec<String> {
    Vec::new()
}

fn default_split_dns_suffixes() -> Vec<String> {
    vec![
        "local".into(),
        "lan".into(),
        "internal".into(),
        "home.arpa".into(),
        "corp".into(),
    ]
}

pub const TR_SOCIAL_CRISIS_DOMAINS: &[&str] = &[
    // Instagram / Meta
    "instagram.com",
    "cdninstagram.com",
    "ig.me",
    "fbcdn.net",
    "fbsbx.com",
    "facebook.com",
    "messenger.com",
    "meta.com",
    // YouTube
    "youtube.com",
    "youtu.be",
    "googlevideo.com",
    "ytimg.com",
    "ggpht.com",
    "youtubei.googleapis.com",
    "youtube-nocookie.com",
    // WhatsApp
    "whatsapp.com",
    "whatsapp.net",
    "wa.me",
    // Ekşi Sözlük
    "eksisozluk.com",
    "ekstat.com",
    "eksiseyler.com",
    // X / TikTok / Telegram
    "x.com",
    "twitter.com",
    "twimg.com",
    "t.co",
    "tiktok.com",
    "tiktokcdn.com",
    "tiktokv.com",
    "telegram.org",
    "t.me",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefsConfig {
    pub theme: String,
    pub density: String,
    pub language: String,
    pub onboarding_completed: bool,
}

impl Default for UiPrefsConfig {
    fn default() -> Self {
        Self {
            theme: "bykyo".into(),
            density: "comfortable".into(),
            language: "tr".into(),
            onboarding_completed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HotspotConfig {
    pub enabled: bool,
    pub mode: HotspotMode,
    pub allow_lan_sharing: bool,
    pub proxy_port: u16,
    #[serde(default = "default_true")]
    pub block_icloud_private_relay: bool,
}

impl Default for HotspotConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: HotspotMode::DnsAndProxy,
            allow_lan_sharing: false,
            proxy_port: 8080,
            block_icloud_private_relay: true,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelayRoutingMode {
    #[default]
    BlockedOnly,
    AllWebExceptShield,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FallbackRelayConfig {
    pub enabled: bool,
    /// e.g. "socks5://127.0.0.1:40000" or "http://127.0.0.1:8118"
    pub url: String,
    #[serde(default)]
    pub routing_mode: RelayRoutingMode,
}

impl Default for FallbackRelayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: String::new(),
            routing_mode: RelayRoutingMode::BlockedOnly,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExclusionShieldConfig {
    pub protect_anticheat_games: bool,
    pub protect_banks_gov: bool,
    pub custom_exclusions: Vec<String>,
    #[serde(default = "default_excluded_apps")]
    pub excluded_apps: Vec<String>,
}

impl Default for ExclusionShieldConfig {
    fn default() -> Self {
        Self {
            protect_anticheat_games: true,
            protect_banks_gov: true,
            custom_exclusions: Vec::new(),
            excluded_apps: default_excluded_apps(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceProfile {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub enabled: bool,
    #[serde(default)]
    pub always_relay: bool,
    pub domains: Vec<String>,
}

impl Default for ServiceProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            category: "Genel".to_string(),
            description: String::new(),
            enabled: true,
            always_relay: false,
            domains: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DomainGroup {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub always_relay: bool,
    pub domains: Vec<String>,
    pub note: String,
}

impl Default for DomainGroup {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name: String::new(),
            enabled: true,
            always_relay: false,
            domains: Vec::new(),
            note: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EduroamRestore {
    isp: IspPreset,
    dot: bool,
    strip_quic: bool,
    protect_anticheat: bool,
}

fn default_discord_bridge_port() -> u16 {
    crate::discord_bridge::DEFAULT_DISCORD_BRIDGE_PORT
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SieveConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gsb_restore: Option<crate::gsb::GsbRestore>,
    pub gsb_auto_enabled: bool,
    pub gsb_dns_preference: Option<crate::gsb::DnsChoice>,
    pub isp_preset: IspPreset,
    pub bypass_mode: BypassMode,
    pub operation_mode: OperationMode,
    pub social_media_crisis_mode: bool,
    #[serde(default)]
    pub eduroam_gaming_mode: bool,
    /// Values the campus gaming mode replaced, so switching it off restores them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eduroam_restore: Option<EduroamRestore>,
    #[serde(default)]
    pub ad_block_enabled: bool,
    #[serde(default)]
    pub adblock_whitelist: Vec<String>,
    #[serde(default)]
    pub adblock_custom_block: Vec<String>,
    #[serde(default)]
    pub trusted_wifi_ssids: Vec<String>,
    #[serde(default = "default_true")]
    pub public_wifi_shield_enabled: bool,
    pub doh_provider: DohProvider,
    #[serde(default = "default_true")]
    pub enable_dot_fallback: bool,
    pub custom_dns_url: String,
    #[serde(default = "default_split_dns_suffixes")]
    pub split_dns_suffixes: Vec<String>,
    pub encrypt_all_dns: bool,
    pub auto_detect_dns_poisoning: bool,
    pub auto_start_protection: bool,
    /// Persisted user decision: when true, user explicitly clicked Stop.
    /// Reboot, logon, crash recovery, or installer upgrade must NEVER auto-start Sieve.
    #[serde(default)]
    pub user_stopped: bool,
    pub strip_quic_https_records: bool,
    pub enable_ipv6_dns: bool,
    pub enable_http_port_80: bool,
    pub enable_connect_pac_proxy: bool,
    pub configure_system_pac: bool,
    /// GSBWIFI safe mode: leave Windows system DNS untouched and use PAC/Proxy + internal DoH only.
    #[serde(default)]
    pub skip_system_dns: bool,
    pub hotspot_sharing: HotspotConfig,
    pub fallback_relay: Option<FallbackRelayConfig>,
    #[serde(default)]
    pub discord_update_bridge: bool,
    #[serde(default = "default_discord_bridge_port")]
    pub discord_bridge_port: u16,
    pub minimize_to_tray_on_close: bool,
    pub ui_prefs: UiPrefsConfig,
    pub profiles: Vec<ServiceProfile>,
    pub custom_groups: Vec<DomainGroup>,
    pub exclusion_shield: ExclusionShieldConfig,
}

impl Default for SieveConfig {
    fn default() -> Self {
        Self {
            gsb_restore: None,
            gsb_auto_enabled: false,
            gsb_dns_preference: None,
            isp_preset: IspPreset::Auto,
            bypass_mode: BypassMode::Balanced,
            operation_mode: OperationMode::SmartAuto,
            social_media_crisis_mode: false,
            eduroam_gaming_mode: false,
            eduroam_restore: None,
            ad_block_enabled: false,
            adblock_whitelist: Vec::new(),
            adblock_custom_block: Vec::new(),
            trusted_wifi_ssids: Vec::new(),
            public_wifi_shield_enabled: true,
            doh_provider: DohProvider::Auto,
            enable_dot_fallback: true,
            custom_dns_url: String::new(),
            split_dns_suffixes: default_split_dns_suffixes(),
            encrypt_all_dns: true,
            auto_detect_dns_poisoning: true,
            auto_start_protection: true,
            user_stopped: false,
            strip_quic_https_records: true,
            enable_ipv6_dns: true,
            enable_http_port_80: true,
            enable_connect_pac_proxy: true,
            configure_system_pac: true,
            skip_system_dns: false,
            hotspot_sharing: HotspotConfig::default(),
            fallback_relay: None,
            discord_update_bridge: false,
            discord_bridge_port: default_discord_bridge_port(),
            minimize_to_tray_on_close: true,
            ui_prefs: UiPrefsConfig::default(),
            profiles: default_profiles(),
            custom_groups: Vec::new(),
            exclusion_shield: ExclusionShieldConfig::default(),
        }
    }
}

pub fn default_profiles() -> Vec<ServiceProfile> {
    vec![
        ServiceProfile {
            id: "discord".into(),
            name: "Discord".into(),
            category: "İletişim & Oyun".into(),
            description: "Uygulama, web, CDN, medya ve ağ geçidi (*.discord.com vb.)".into(),
            enabled: true,
            always_relay: false,
            domains: vec![
                "discord.com".into(),
                "discord.gg".into(),
                "discordapp.com".into(),
                "discordapp.net".into(),
                "discordcdn.com".into(),
                "discord.co".into(),
                "discord.new".into(),
                "discord.gift".into(),
                "discord.dev".into(),
                "discordstatus.com".into(),
            ],
        },
        ServiceProfile {
            id: "roblox".into(),
            name: "Roblox".into(),
            category: "İletişim & Oyun".into(),
            description: "Web, istemci, API ve kimlik doğrulama (*.roblox.com)".into(),
            enabled: true,
            always_relay: false,
            domains: vec!["roblox.com".into(), "blox.com".into(), "rbxcdn.com".into()],
        },
        ServiceProfile {
            id: "mediafire".into(),
            name: "MediaFire".into(),
            category: "Dosya Paylaşım".into(),
            description: "Ana site ve dinamik indirme sunucuları (*.mediafire.com)".into(),
            enabled: true,
            always_relay: false,
            domains: vec!["mediafire.com".into()],
        },
        ServiceProfile {
            id: "gofile".into(),
            name: "GoFile".into(),
            category: "Dosya Paylaşım".into(),
            description: "Ana site, API ve depolama sunucuları (*.gofile.io)".into(),
            enabled: true,
            always_relay: false,
            domains: vec!["gofile.io".into()],
        },
        ServiceProfile {
            id: "file_share".into(),
            name: "Dosya & Metin Paylaşım".into(),
            category: "Topluluk Paketi".into(),
            description: "Pastebin, Imgur, Pixeldrain, MEGA vb. sık engellenen servisler".into(),
            enabled: false,
            always_relay: false,
            domains: vec![
                "pastebin.com".into(),
                "imgur.com".into(),
                "pixeldrain.com".into(),
                "mega.nz".into(),
                "catbox.moe".into(),
                "anonfiles.com".into(),
            ],
        },
        ServiceProfile {
            id: "social_media".into(),
            name: "Sosyal & Medya".into(),
            category: "Topluluk Paketi".into(),
            description: "Wattpad, SoundCloud, Reddit, Telegram Web".into(),
            enabled: false,
            always_relay: false,
            domains: vec![
                "wattpad.com".into(),
                "soundcloud.com".into(),
                "reddit.com".into(),
                "redd.it".into(),
                "redditstatic.com".into(),
                "redditmedia.com".into(),
                "telegram.org".into(),
                "t.me".into(),
                "web.telegram.org".into(),
            ],
        },
        ServiceProfile {
            id: "dev_archive".into(),
            name: "Geliştirici & Arşiv".into(),
            category: "Topluluk Paketi".into(),
            description: "Archive.org, Wikipedia, Medium, Wikimedia".into(),
            enabled: false,
            always_relay: false,
            domains: vec![
                "archive.org".into(),
                "wikipedia.org".into(),
                "wikimedia.org".into(),
                "medium.com".into(),
            ],
        },
        tr_social_crisis_profile(),
    ]
}

fn tr_social_crisis_profile() -> ServiceProfile {
    ServiceProfile {
        id: "tr_social_crisis".into(),
        name: "Sosyal Medya Kriz Paketi".into(),
        category: "Kriz & Sosyal Medya".into(),
        description: "Instagram, YouTube, WhatsApp, Ekşi Sözlük, X, TikTok ve Telegram erişim/bant daraltma koruması".into(),
        enabled: false,
        always_relay: false,
        domains: TR_SOCIAL_CRISIS_DOMAINS.iter().map(|s| (*s).to_string()).collect(),
    }
}

impl SieveConfig {
    pub fn load() -> Self {
        Self::load_from(&AppPaths::get().config_path())
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<SieveConfig>(&text) {
                Ok(mut cfg) => {
                    if cfg.profiles.is_empty() {
                        cfg.profiles = default_profiles();
                    } else if let Some(p) = cfg.profiles.iter_mut().find(|p| p.id == "tr_social_crisis") {
                        if p.name == "Sosyal Medya Kriz Paketi (TR)" {
                            p.name = "Sosyal Medya Kriz Paketi".into();
                        }
                    } else {
                        cfg.profiles.push(tr_social_crisis_profile());
                    }
                    if cfg.hotspot_sharing.proxy_port < 1024 {
                        cfg.hotspot_sharing.proxy_port = 8080;
                    }
                    cfg.enforce_anticheat_policy();
                    cfg
                }
                Err(e) => {
                    let bak = path.with_extension("json.corrupt.bak");
                    let _ = fs::copy(path, &bak);
                    log_line(format!(
                        "Ayar dosyası okunamadı ({}), yedek alındı ve varsayılan yüklendi.",
                        e
                    ));
                    let cfg = SieveConfig::default();
                    let _ = cfg.save_to(path);
                    cfg
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let cfg = SieveConfig::default();
                let _ = cfg.save_to(path);
                cfg
            }
            Err(_) => {
                // Permission/sharing errors must never wipe an existing config on disk!
                SieveConfig::default()
            }
        }
    }

    /// Built-in game/anti-cheat protection is always enabled unless Eduroam Gaming Mode is active.
    /// Also migrates older configs that copied built-in anti-cheat EXEs into `excluded_apps`.
    pub fn enforce_anticheat_policy(&mut self) {
        if !self.eduroam_gaming_mode {
            self.exclusion_shield.protect_anticheat_games = true;
        }
        self.exclusion_shield.excluded_apps.retain(|a| {
            let norm = crate::process_tracker::normalize_exe_name(a);
            !BUILTIN_ANTICHEAT_APPS.iter().any(|&b| b == norm)
        });
    }

    /// Switches the campus gaming mode and keeps / restores the settings it overrides.
    pub fn set_eduroam_gaming(&mut self, enabled: bool) {
        if enabled {
            if self.eduroam_restore.is_none() {
                self.eduroam_restore = Some(EduroamRestore {
                    isp: self.isp_preset,
                    dot: self.enable_dot_fallback,
                    strip_quic: self.strip_quic_https_records,
                    protect_anticheat: true,
                });
            }
            self.strip_quic_https_records = true;
            self.enable_dot_fallback = true;
            if self.isp_preset == IspPreset::Auto {
                self.isp_preset = IspPreset::GsbWifi;
            }
            self.exclusion_shield.protect_anticheat_games = false;
        } else if let Some(prev) = self.eduroam_restore.take() {
            self.isp_preset = prev.isp;
            self.enable_dot_fallback = prev.dot;
            self.strip_quic_https_records = prev.strip_quic;
            self.exclusion_shield.protect_anticheat_games = true;
        } else {
            // Mode was enabled by an older version that did not record anything.
            self.exclusion_shield.protect_anticheat_games = true;
        }
        self.eduroam_gaming_mode = enabled;
    }

    pub fn redacted_clone(&self) -> Self {
        let mut copy = self.clone();
        copy.custom_dns_url = redact_custom_dns(&copy.custom_dns_url);
        if let Some(ref mut relay) = copy.fallback_relay {
            relay.url = redact_relay_credentials(&relay.url);
        }
        copy
    }

    /// Returns true if moving from `old` to `new` performs a security-sensitive change
    /// that requires Administrator verification on the Named Pipe.
    pub fn requires_admin_change(old: &SieveConfig, new: &SieveConfig) -> bool {
        if new.doh_provider == DohProvider::Custom && old.doh_provider != DohProvider::Custom {
            return true;
        }
        if old.custom_dns_url.trim() != new.custom_dns_url.trim()
            && (new.doh_provider == DohProvider::Custom || !new.custom_dns_url.trim().is_empty())
        {
            return true;
        }
        if old.fallback_relay != new.fallback_relay {
            return true;
        }
        if (old.exclusion_shield.protect_banks_gov && !new.exclusion_shield.protect_banks_gov)
            || (old.exclusion_shield.protect_anticheat_games
                && !new.exclusion_shield.protect_anticheat_games)
        {
            return true;
        }
        let defaults = default_excluded_apps();
        let new_apps_lower: Vec<String> = new
            .exclusion_shield
            .excluded_apps
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .collect();
        for app in &old.exclusion_shield.excluded_apps {
            let low = app.trim().to_ascii_lowercase();
            if defaults.iter().any(|d| d == &low) && !new_apps_lower.contains(&low) {
                return true;
            }
        }
        !old.hotspot_sharing.allow_lan_sharing && new.hotspot_sharing.allow_lan_sharing
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&AppPaths::get().config_path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write_string(path, &json)
    }

    pub fn validate(&self) -> Result<(), String> {
        let port = self.hotspot_sharing.proxy_port;
        if port < 1024 || port == 53 || port == 80 || port == 443 {
            return Err("Proxy portu 1024–65535 aralığında olmalıdır (53, 80, 443 hariç).".into());
        }
        let dport = self.discord_bridge_port;
        if dport < 1024 || dport == 53 || dport == 80 || dport == 443 || dport == port {
            return Err(
                "Discord köprü portu 1024–65535 aralığında ve proxy portundan farklı olmalıdır."
                    .into(),
            );
        }
        if self.profiles.len() > 64 {
            return Err("Profil sayısı 64 sınırını aşamaz.".into());
        }
        if self.custom_groups.len() > 500 {
            return Err("Özel site grubu sayısı 500 sınırını aşamaz.".into());
        }
        if self.exclusion_shield.custom_exclusions.len() > 500 {
            return Err("Özel hariç tutma sayısı 500 sınırını aşamaz.".into());
        }
        if self.exclusion_shield.excluded_apps.len() > 200 {
            return Err("Hariç tutulan uygulama sayısı 200 sınırını aşamaz.".into());
        }
        if self.split_dns_suffixes.len() > 100 {
            return Err("Split-DNS uzantı sayısı 100 sınırını aşamaz.".into());
        }
        let mut total_domains = 0usize;
        for p in &self.profiles {
            if p.id.len() > 128 || p.name.len() > 128 || p.category.len() > 128 || p.description.len() > 512 {
                return Err("Profil metin alanları izin verilen uzunluğu aşıyor.".into());
            }
            total_domains = total_domains.saturating_add(p.domains.len());
            if p.domains.iter().any(|d| d.len() > 253) {
                return Err("Alan adı uzunluğu 253 karakteri aşamaz.".into());
            }
        }
        for g in &self.custom_groups {
            if g.id.len() > 128 || g.name.len() > 128 || g.note.len() > 512 {
                return Err("Özel grup metin alanları izin verilen uzunluğu aşıyor.".into());
            }
            total_domains = total_domains.saturating_add(g.domains.len());
            if g.domains.iter().any(|d| d.len() > 253) {
                return Err("Alan adı uzunluğu 253 karakteri aşamaz.".into());
            }
        }
        if total_domains > 2500 {
            return Err("Toplam alan adı sayısı 2500 sınırını aşamaz.".into());
        }
        if self.exclusion_shield.custom_exclusions.iter().any(|d| d.len() > 253)
            || self.exclusion_shield.excluded_apps.iter().any(|a| a.len() > 253)
        {
            return Err("Hariç tutma kayıtları 253 karakteri aşamaz.".into());
        }
        for sfx in &self.split_dns_suffixes {
            let s = sfx.trim().trim_matches('.').to_ascii_lowercase();
            if s.is_empty()
                || s.len() > 128
                || s.split('.').any(|lbl| {
                    lbl.is_empty()
                        || !lbl
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                })
            {
                return Err("Split-DNS uzantıları yalnızca harf, rakam, tire ve nokta içerebilir.".into());
            }
        }
        if self.skip_system_dns && !self.enable_connect_pac_proxy {
            return Err(
                "GSBWIFI Güvenli DNS Modu (sistem DNS'e dokunma) açıkken PAC/Proxy kapalı olamaz."
                    .into(),
            );
        }
        if self.doh_provider == DohProvider::Custom {
            let cu = self.custom_dns_url.trim();
            if cu.is_empty()
                || cu.len() > 512
                || cu.chars().any(|c| c.is_whitespace() || c.is_control())
                || (!cu.starts_with("https://")
                    && !cu.starts_with("tls://")
                    && !cu.starts_with("dot://"))
            {
                return Err(
                    "Özel DoH/DoT adresi 'https://', 'tls://' veya 'dot://' ile başlamalıdır."
                        .into(),
                );
            }
            validate_custom_dns_target(cu)?;
        }
        if let Some(relay) = &self.fallback_relay {
            let u = relay.url.trim();
            if relay.enabled && !u.is_empty() {
                if u.len() > 1024 || u.chars().any(|c| c.is_whitespace() || c.is_control()) {
                    return Err("Tünel / relay URL'si geçersiz karakter içeriyor.".into());
                }
                if !u.starts_with("socks5://")
                    && !u.starts_with("http://")
                    && !u.starts_with("https://")
                    && !u.starts_with("vless://")
                {
                    return Err(
                        "Tünel / relay URL'si 'vless://', 'https://', 'socks5://' veya 'http://' ile başlamalıdır."
                            .into(),
                    );
                }
                validate_relay_target(u, port)?;
            }
        }
        Ok(())
    }

    pub fn all_enabled_domains(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.social_media_crisis_mode {
            for d in TR_SOCIAL_CRISIS_DOMAINS {
                out.push((*d).to_string());
            }
        }
        for p in &self.profiles {
            if p.enabled {
                for d in &p.domains {
                    if let Some(norm) = normalize_domain(d) {
                        out.push(norm);
                    }
                }
            }
        }
        for g in &self.custom_groups {
            if g.enabled {
                for d in &g.domains {
                    if let Some(norm) = normalize_domain(d) {
                        out.push(norm);
                    }
                }
            }
        }
        out
    }

    pub fn all_always_relay_domains(&self) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.profiles {
            if p.enabled && p.always_relay {
                for d in &p.domains {
                    if let Some(norm) = normalize_domain(d) {
                        out.push(norm);
                    }
                }
            }
        }
        for g in &self.custom_groups {
            if g.enabled && g.always_relay {
                for d in &g.domains {
                    if let Some(norm) = normalize_domain(d) {
                        out.push(norm);
                    }
                }
            }
        }
        out
    }

    pub fn ensure_custom_domain(&mut self, raw_domain: &str, group_name: Option<&str>) -> Option<String> {
        let norm = normalize_domain(raw_domain)?;
        // Check if already in any custom group
        for g in &mut self.custom_groups {
            if let Some(target_name) = group_name {
                if g.name.eq_ignore_ascii_case(target_name) {
                    if !g.domains.iter().any(|d| d.eq_ignore_ascii_case(&norm)) {
                        g.domains.push(norm.clone());
                    }
                    g.enabled = true;
                    return Some(norm);
                }
            } else if g.domains.len() == 1 && g.domains[0].eq_ignore_ascii_case(&norm) {
                g.enabled = true;
                return Some(norm);
            }
        }

        let name = group_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| norm.clone());
        self.custom_groups.push(DomainGroup {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name,
            enabled: true,
            domains: vec![norm.clone()],
            always_relay: false,
            note: String::new(),
        });
        Some(norm)
    }
}

/// Normalizes a domain or URL into a clean lowercase hostname suitable for wildcard matching.
/// Only strips leading `*.` and `www.` — preserves subdomains like `cdn.ornek.com` unless user accepts `suggest_root_domain()`.
pub fn normalize_domain(input: &str) -> Option<String> {
    let mut s = input.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }

    if let Some(rest) = s.strip_prefix("https://") {
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix("http://") {
        s = rest.to_string();
    }

    for delim in ['/', '?', '#'] {
        if let Some(idx) = s.find(delim) {
            s.truncate(idx);
        }
    }

    // Handle bracketed IPv6 rejection cleanly
    if s.starts_with('[') {
        return None;
    }
    if let Some(idx) = s.find(':') {
        s.truncate(idx);
    }

    s = s.trim().trim_end_matches('.').to_string();
    while let Some(rest) = s.strip_prefix("*.") {
        s = rest.to_string();
    }
    if let Some(rest) = s.strip_prefix("www.") {
        s = rest.to_string();
    }
    s = s.trim().trim_matches('.').to_string();

    if s.is_empty() || s.len() > 253 {
        return None;
    }

    if s.parse::<IpAddr>().is_ok() {
        return None;
    }

    if !is_valid_domain_syntax(&s) {
        return None;
    }

    Some(s)
}

/// Normalizes a hostname for diagnostics (`--test`) WITHOUT stripping `www.`,
/// so testing `www.mediafire.com` actually tests `www.mediafire.com`.
pub fn normalize_test_host(input: &str) -> Option<String> {
    let mut s = input.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix("https://") {
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix("http://") {
        s = rest.to_string();
    }
    for delim in ['/', '?', '#'] {
        if let Some(idx) = s.find(delim) {
            s.truncate(idx);
        }
    }
    if s.starts_with('[') {
        return None;
    }
    if let Some(idx) = s.find(':') {
        s.truncate(idx);
    }
    s = s.trim().trim_end_matches('.').to_string();
    while let Some(rest) = s.strip_prefix("*.") {
        s = rest.to_string();
    }
    s = s.trim().trim_matches('.').to_string();
    if s.is_empty() || s.len() > 253 || s.parse::<IpAddr>().is_ok() || !is_valid_domain_syntax(&s) {
        return None;
    }
    Some(s)
}

pub fn normalize_host_for_match(input: &str) -> Option<String> {
    let s = input.trim().to_ascii_lowercase().trim_end_matches('.').to_string();
    if s.is_empty() || s.len() > 253 {
        return None;
    }
    Some(s)
}

/// Suggests a registrable root domain when a user enters a subdomain such as `cdn.ornek.com` or `api.site.com.tr`.
/// Returns `None` if `domain` is already at the root level.
pub fn suggest_root_domain(domain: &str) -> Option<String> {
    let norm = normalize_domain(domain)?;
    let labels: Vec<&str> = norm.split('.').collect();
    if labels.len() <= 2 {
        return None;
    }

    let two_part_tlds = [
        "com.tr", "org.tr", "net.tr", "gov.tr", "edu.tr", "bel.tr", "gen.tr", "web.tr",
        "co.uk", "org.uk", "ac.uk", "com.au", "net.au", "co.jp", "com.br", "co.in",
    ];
    let tail2 = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    let root_label_count = if two_part_tlds.contains(&tail2.as_str()) {
        3
    } else {
        2
    };

    if labels.len() <= root_label_count {
        return None;
    }
    Some(labels[labels.len() - root_label_count..].join("."))
}

pub fn redact_relay_credentials(url: &str) -> String {
    let trimmed = url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return trimmed.to_string();
    };
    if scheme.eq_ignore_ascii_case("vless") {
        let Some((_uuid, after)) = rest.split_once('@') else {
            return trimmed.to_string();
        };
        return format!("{scheme}://***@{after}");
    }
    let Some((creds, host)) = rest.rsplit_once('@') else {
        return trimmed.to_string();
    };
    let user = creds.split_once(':').map(|(u, _)| u).unwrap_or(creds);
    format!("{scheme}://{user}:***@{host}")
}

/// Personal resolvers (NextDNS, ControlD, ...) carry the account id in the path or query.
/// Everything except the well-known public path is masked.
pub fn redact_custom_dns(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return trimmed.to_string();
    };
    let Some(cut) = rest.find(['/', '?', '#']) else {
        return trimmed.to_string();
    };
    if matches!(&rest[cut..], "/" | "/dns-query") {
        return trimmed.to_string();
    }
    format!("{scheme}://{}/***", &rest[..cut])
}

pub fn preserve_redacted_relay_secret(old: &SieveConfig, new: &mut SieveConfig) {
    if new.custom_dns_url.trim().ends_with("/***")
        && redact_custom_dns(&old.custom_dns_url) == new.custom_dns_url.trim()
    {
        new.custom_dns_url = old.custom_dns_url.clone();
    }
    if let (Some(old_r), Some(new_r)) = (&old.fallback_relay, &mut new.fallback_relay) {
        if (new_r.url.contains(":***@") || new_r.url.starts_with("vless://***@"))
            && redact_relay_credentials(&old_r.url) == new_r.url.trim()
        {
            new_r.url = old_r.url.clone();
        }
    }
}

pub fn validate_custom_dns_target(raw: &str) -> Result<(), String> {
    let normalized = if raw.starts_with("tls://") || raw.starts_with("dot://") {
        let stripped = raw
            .strip_prefix("tls://")
            .or_else(|| raw.strip_prefix("dot://"))
            .unwrap_or(raw);
        format!("https://{}", stripped.split('#').next().unwrap_or(stripped))
    } else {
        raw.to_string()
    };
    let url = reqwest::Url::parse(&normalized)
        .map_err(|_| "Özel DoH/DoT adresi geçerli bir URL değil.".to_string())?;
    let host = url
        .host_str()
        .ok_or("Özel DoH/DoT adresinde sunucu adı eksik.")?
        .trim_matches(|c| c == '[' || c == ']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".lan")
        || host.ends_with(".internal")
        || host.ends_with(".home.arpa")
    {
        return Err("Özel DoH/DoT adresi yerel veya özel ağ hedefleyemez.".into());
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        if !crate::doh::is_public_routable_ip(ip) {
            return Err("Özel DoH/DoT IP adresi herkese açık olmalıdır.".into());
        }
    }
    Ok(())
}

pub fn validate_relay_target(raw: &str, sieve_proxy_port: u16) -> Result<(), String> {
    if raw.starts_with("vless://") {
        let parsed = crate::upstream_tunnel::parse_vless_uri(raw)?;
        let host = parsed.host.to_ascii_lowercase();
        let is_local = host == "localhost"
            || host.ends_with(".localhost")
            || host
                .parse::<std::net::IpAddr>()
                .map(|ip| ip.is_loopback() || ip.is_unspecified())
                .unwrap_or(false);
        if is_local && (parsed.port == sieve_proxy_port || matches!(parsed.port, 53 | 80 | 443)) {
            return Err("Tünel adresi Sieve'in kendi portuna yönlendirilemez (sonsuz döngü).".into());
        }
        return Ok(());
    }
    let url = reqwest::Url::parse(raw)
        .map_err(|_| "Tünel / relay adresi geçerli bir URL değil.".to_string())?;
    let host = url
        .host_str()
        .ok_or("Tünel / relay adresinde sunucu adı eksik.")?
        .trim_matches(|c| c == '[' || c == ']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let default_port = match url.scheme() {
        "socks5" => 1080,
        "https" => 443,
        _ => 8080,
    };
    let port = url.port().unwrap_or(default_port);
    let is_local = host == "localhost"
        || host.ends_with(".localhost")
        || host
            .parse::<std::net::IpAddr>()
            .map(|ip| ip.is_loopback() || ip.is_unspecified())
            .unwrap_or(false);
    if is_local && (port == sieve_proxy_port || matches!(port, 53 | 80 | 443)) {
        return Err("Tünel / relay Sieve'in kendi portuna yönlendirilemez (sonsuz döngü).".into());
    }
    Ok(())
}

fn is_valid_domain_syntax(s: &str) -> bool {
    let labels: Vec<&str> = s.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for label in &labels {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        let bytes = label.as_bytes();
        if bytes[0] == b'-' || bytes[bytes.len() - 1] == b'-' {
            return false;
        }
        if !bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
        {
            return false;
        }
    }
    let tld = labels[labels.len() - 1];
    tld.len() >= 2
        && tld.len() <= 63
        && (tld.bytes().all(|b| b.is_ascii_lowercase())
            || (tld.starts_with("xn--")
                && tld.len() > 4
                && tld
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_domain_handles_urls_and_wildcards() {
        assert_eq!(normalize_domain("https://www.GoFile.io/d/123"), Some("gofile.io".into()));
        assert_eq!(normalize_domain("*.mediafire.com:443"), Some("mediafire.com".into()));
        assert_eq!(normalize_domain("https://cdn.ornek.com"), Some("cdn.ornek.com".into()));
        assert_eq!(normalize_domain("192.168.1.1"), None);
        assert_eq!(normalize_domain("localhost"), None);
        assert_eq!(normalize_domain(""), None);
        assert_eq!(normalize_domain("site.xn--p1ai"), Some("site.xn--p1ai".into()));
    }

    #[test]
    fn suggest_root_domain_handles_standard_and_tr_tlds() {
        assert_eq!(suggest_root_domain("cdn.ornek.com"), Some("ornek.com".into()));
        assert_eq!(suggest_root_domain("store99.gofile.io"), Some("gofile.io".into()));
        assert_eq!(suggest_root_domain("api.sub.site.com.tr"), Some("site.com.tr".into()));
        assert_eq!(suggest_root_domain("site.com.tr"), None);
        assert_eq!(suggest_root_domain("gofile.io"), None);
    }

    #[test]
    fn default_config_roundtrips_json() {
        let cfg = SieveConfig::default();
        let json = serde_json::to_string_pretty(&cfg).unwrap();
        let back: SieveConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.profiles.len(), cfg.profiles.len());
        assert_eq!(back.operation_mode, OperationMode::SmartAuto);
        assert!(back.encrypt_all_dns);
        assert!(back.enable_ipv6_dns);
        assert!(back.enable_dot_fallback);
        assert!(back.hotspot_sharing.block_icloud_private_relay);
    }

    #[test]
    fn social_crisis_mode_and_always_relay_domains_work() {
        let mut cfg = SieveConfig::default();
        assert!(!cfg.social_media_crisis_mode);
        cfg.social_media_crisis_mode = true;
        let doms = cfg.all_enabled_domains();
        assert!(doms.contains(&"instagram.com".to_string()));
        assert!(doms.contains(&"eksisozluk.com".to_string()));
        assert!(doms.contains(&"whatsapp.com".to_string()));
        assert!(doms.contains(&"youtube.com".to_string()));

        cfg.custom_groups.push(DomainGroup {
            id: "g1".into(),
            name: "geo-test".into(),
            enabled: true,
            always_relay: true,
            domains: vec!["geo.example.com".into()],
            note: String::new(),
        });
        assert_eq!(cfg.all_always_relay_domains(), vec!["geo.example.com".to_string()]);
    }

    #[test]
    fn custom_dns_url_validation_works() {
        let mut cfg = SieveConfig {
            doh_provider: DohProvider::Custom,
            custom_dns_url: "http://bad.example".into(),
            ..Default::default()
        };
        assert!(cfg.validate().is_err());
        cfg.custom_dns_url = "tls://1.1.1.1:853".into();
        assert!(cfg.validate().is_ok());
        cfg.custom_dns_url = "https://dns.quad9.net/dns-query".into();
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn relay_routing_mode_skip_dns_and_cs2_exclusion_work() {
        let mut cfg = SieveConfig::default();
        assert!(!cfg.skip_system_dns);
        assert!(BUILTIN_ANTICHEAT_APPS.contains(&"cs2.exe"));
        assert!(BUILTIN_ANTICHEAT_APPS.contains(&"csgo.exe"));

        cfg.skip_system_dns = true;
        cfg.enable_connect_pac_proxy = false;
        assert!(cfg.validate().is_err());
        cfg.enable_connect_pac_proxy = true;
        assert!(cfg.validate().is_ok());

        let relay = FallbackRelayConfig {
            enabled: true,
            url: "socks5://127.0.0.1:40000".into(),
            routing_mode: RelayRoutingMode::AllWebExceptShield,
        };
        let json = serde_json::to_string(&relay).unwrap();
        assert!(json.contains("all_web_except_shield"));
        let back: FallbackRelayConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.routing_mode, RelayRoutingMode::AllWebExceptShield);
        let old_back: FallbackRelayConfig =
            serde_json::from_str(r#"{"enabled":false,"url":""}"#).unwrap();
        assert_eq!(old_back.routing_mode, RelayRoutingMode::BlockedOnly);
    }

    #[test]
    fn admin_change_detection_and_relay_redaction_work() {
        let base = SieveConfig::default();
        let mut next = base.clone();
        assert!(!SieveConfig::requires_admin_change(&base, &next));

        next.hotspot_sharing.allow_lan_sharing = true;
        assert!(SieveConfig::requires_admin_change(&base, &next));

        next = base.clone();
        next.exclusion_shield.protect_banks_gov = false;
        assert!(SieveConfig::requires_admin_change(&base, &next));

        next = base.clone();
        next.exclusion_shield.protect_anticheat_games = false;
        assert!(SieveConfig::requires_admin_change(&base, &next));

        next = base.clone();
        next.doh_provider = DohProvider::Custom;
        next.custom_dns_url = "https://dns.quad9.net/dns-query".into();
        assert!(SieveConfig::requires_admin_change(&base, &next));

        assert_eq!(
            redact_relay_credentials("socks5://user:supersecret@127.0.0.1:40000"),
            "socks5://user:***@127.0.0.1:40000"
        );
        let mut old_cfg = base.clone();
        old_cfg.fallback_relay = Some(FallbackRelayConfig {
            enabled: true,
            url: "socks5://user:supersecret@127.0.0.1:40000".into(),
            routing_mode: RelayRoutingMode::BlockedOnly,
        });
        let mut redacted = old_cfg.redacted_clone();
        assert_eq!(
            redacted.fallback_relay.as_ref().unwrap().url,
            "socks5://user:***@127.0.0.1:40000"
        );
        preserve_redacted_relay_secret(&old_cfg, &mut redacted);
        assert_eq!(
            redacted.fallback_relay.as_ref().unwrap().url,
            "socks5://user:supersecret@127.0.0.1:40000"
        );
    }

    #[test]
    fn self_proxy_relay_and_private_custom_dns_rejected() {
        let mut cfg = SieveConfig::default();
        cfg.hotspot_sharing.proxy_port = 8080;
        cfg.fallback_relay = Some(FallbackRelayConfig {
            enabled: true,
            url: "socks5://127.0.0.1:8080".into(),
            routing_mode: RelayRoutingMode::BlockedOnly,
        });
        assert!(cfg.validate().is_err());

        let cfg2 = SieveConfig {
            doh_provider: DohProvider::Custom,
            custom_dns_url: "https://127.0.0.1/dns-query".into(),
            ..Default::default()
        };
        assert!(cfg2.validate().is_err());
    }

    #[test]
    fn eduroam_mode_restores_what_it_replaced() {
        let mut cfg = SieveConfig {
            enable_dot_fallback: false,
            strip_quic_https_records: false,
            ..Default::default()
        };
        cfg.isp_preset = IspPreset::Auto;
        cfg.exclusion_shield.protect_anticheat_games = true;
        let before = cfg.clone();
        cfg.set_eduroam_gaming(true);
        cfg.set_eduroam_gaming(true);
        assert!(cfg.enable_dot_fallback && cfg.strip_quic_https_records);
        assert!(!cfg.exclusion_shield.protect_anticheat_games);
        assert!(SieveConfig::requires_admin_change(&before, &cfg));
        cfg.set_eduroam_gaming(false);
        assert!(!cfg.eduroam_gaming_mode && cfg.eduroam_restore.is_none());
        assert_eq!(cfg.isp_preset, IspPreset::Auto);
        assert!(!cfg.enable_dot_fallback && !cfg.strip_quic_https_records);
        assert!(cfg.exclusion_shield.protect_anticheat_games);
    }

    #[test]
    fn personal_dns_ids_are_masked_and_survive_a_round_trip() {
        let old = SieveConfig {
            custom_dns_url: "https://dns.nextdns.io/abc123".into(),
            ..Default::default()
        };
        let mut back = old.redacted_clone();
        assert_eq!(back.custom_dns_url, "https://dns.nextdns.io/***");
        preserve_redacted_relay_secret(&old, &mut back);
        assert_eq!(back.custom_dns_url, old.custom_dns_url);
        for public in ["https://dns.quad9.net/dns-query", "tls://1.1.1.1:853", ""] {
            assert_eq!(redact_custom_dns(public), public);
        }
    }
}
