use chrono::Local;
use serde::{Deserialize, Serialize};
use sieve_core::adblock::AdBlocker;
use sieve_core::config::{
    default_profiles, validate_custom_dns_target, validate_relay_target, BypassMode, DohProvider,
    DomainGroup, IspPreset, OperationMode, ServiceProfile, SieveConfig,
};
use sieve_core::connect_proxy::ConnectProxy;
use sieve_core::diagnostics::{
    query_udp_dns_single, run_health_scan_with_sys_dns, scan_missing_cdns_from_domains,
    CdnCandidateResult, HealthScanResult,
};
use sieve_core::doh::{
    build_dns_query, is_public_routable_ipv4, parse_a_records_unfiltered, DohClient,
};
use sieve_core::log_bus::{log_line, LogBus};
use sieve_core::matcher::{
    is_captive_portal_domain, matches_domain_or_subdomain, DomainMatcher, ExclusionShield,
};
use sieve_core::sni_proxy::{connect_with_timeout, DiagnoseResult, IpSubnet, SniProxy};
use sieve_core::strategies::StrategyStore;
use sieve_core::upstream_tunnel::{test_relay_connection, RelayTestResult};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::watch;

const GOV_ONLY_DOMAINS: &[&str] = &[
    "gov.tr",
    "bel.tr",
    "edu.tr",
    "pol.tr",
    "tsk.tr",
    "turkiye.gov.tr",
    "e-devlet.gov.tr",
    "turksat.com.tr",
];

const BANK_ONLY_DOMAINS: &[&str] = &[
    "garantibbva.com.tr",
    "garanti.com.tr",
    "isbank.com.tr",
    "yapikredi.com.tr",
    "akbank.com",
    "ziraatbank.com.tr",
    "vakifbank.com.tr",
    "halkbank.com.tr",
    "qnbfinansbank.com",
    "qnb.com.tr",
    "denizbank.com",
    "teb.com.tr",
    "ing.com.tr",
    "kuveytturk.com.tr",
    "enpara.com",
    "papara.com",
    "iyzico.com",
    "bkm.com.tr",
    "troyodeme.com",
    "paycell.com.tr",
    "nkolay.com.tr",
    "getirfinans.com",
    "getirfinans.com.tr",
];

/// Core X / Twitter domains protected against unnecessary TLS mutation & adblock false-positives
/// so anti-bot / account ID verification loops are never triggered.
const TWITTER_X_CORE_DOMAINS: &[&str] = &[
    "x.com",
    "twitter.com",
    "twimg.com",
    "t.co",
];

const DIRECT_CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const MAX_DIRECT_CACHE: usize = 4096;
const MAX_TRAFFIC_FEED: usize = 120;

fn default_tunnel_mode() -> String {
    "all_except_gov".to_string()
}

fn default_true() -> bool {
    true
}

fn default_hotspot_port() -> u16 {
    8080
}

fn default_hotspot_prefix() -> u8 {
    24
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

pub type WakeCallback = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AndroidConfig {
    pub operation_mode: OperationMode,
    pub isp_preset: IspPreset,
    pub bypass_mode: BypassMode,
    pub doh_provider: DohProvider,
    pub custom_doh_url: String,
    #[serde(default = "default_true")]
    pub ad_block_enabled: bool,
    pub kyk_mode: bool,
    #[serde(default)]
    pub campus_eduroam_mode: bool,
    #[serde(default)]
    pub eduroam_gaming_mode: bool,
    #[serde(default = "default_true")]
    pub block_quic: bool,
    #[serde(default = "default_true")]
    pub ipv6_enabled: bool,
    pub enabled_pack_ids: Vec<String>,
    pub custom_domains: Vec<String>,
    #[serde(default)]
    pub social_media_crisis_mode: bool,
    #[serde(default)]
    pub custom_groups: Vec<DomainGroup>,
    #[serde(default = "default_split_dns_suffixes")]
    pub split_dns_suffixes: Vec<String>,
    pub adblock_whitelist: Vec<String>,
    pub adblock_custom_block: Vec<String>,
    pub hotspot_proxy_enabled: bool,
    #[serde(default = "default_hotspot_port")]
    pub hotspot_proxy_port: u16,
    pub hotspot_bind_ip: String,
    #[serde(default = "default_hotspot_prefix")]
    pub hotspot_prefix_len: u8,
    #[serde(default)]
    pub hotspot_bind_subnets: Vec<String>,
    #[serde(default)]
    pub local_dns_servers: Vec<String>,
    // Layer 1: Public Wi-Fi & Bank Shield
    #[serde(default = "default_true")]
    pub public_wifi_shield_enabled: bool,
    #[serde(default = "default_true")]
    pub bank_safe_dns_enabled: bool,
    #[serde(default = "default_true")]
    pub strict_https_public_wifi: bool,
    pub is_public_wifi_active: bool,
    // Layer 2: BYO Privacy Tunnel (VLESS / HTTPS / HTTP / SOCKS5)
    pub upstream_tunnel_enabled: bool,
    pub upstream_tunnel_url: String,
    #[serde(default = "default_tunnel_mode")]
    pub upstream_tunnel_mode: String, // "all_except_gov" | "banks_only" | "fallback_only"
}

impl Default for AndroidConfig {
    fn default() -> Self {
        let default_packs = default_profiles()
            .into_iter()
            .filter(|p| p.enabled)
            .map(|p| p.id)
            .collect();
        Self {
            operation_mode: OperationMode::SmartAuto,
            isp_preset: IspPreset::Auto,
            bypass_mode: BypassMode::Balanced,
            doh_provider: DohProvider::Auto,
            custom_doh_url: String::new(),
            ad_block_enabled: true,
            kyk_mode: false,
            campus_eduroam_mode: false,
            eduroam_gaming_mode: false,
            block_quic: true,
            ipv6_enabled: true,
            enabled_pack_ids: default_packs,
            custom_domains: Vec::new(),
            social_media_crisis_mode: false,
            custom_groups: Vec::new(),
            split_dns_suffixes: default_split_dns_suffixes(),
            adblock_whitelist: Vec::new(),
            adblock_custom_block: Vec::new(),
            hotspot_proxy_enabled: false,
            hotspot_proxy_port: 8080,
            hotspot_bind_ip: String::new(),
            hotspot_prefix_len: 24,
            hotspot_bind_subnets: Vec::new(),
            local_dns_servers: Vec::new(),
            public_wifi_shield_enabled: true,
            bank_safe_dns_enabled: true,
            strict_https_public_wifi: true,
            is_public_wifi_active: false,
            upstream_tunnel_enabled: false,
            upstream_tunnel_url: String::new(),
            upstream_tunnel_mode: default_tunnel_mode(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiSecurityAuditResult {
    pub risk_level: String, // "safe" | "caution" | "danger"
    pub dns_hijack_detected: bool,
    pub dns_detail: String,
    pub tls_mitm_detected: bool,
    pub tls_detail: String,
    pub summary: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveTrafficItem {
    pub seq: u64,
    pub time: String,
    pub domain: String,
    pub action: String, // "bypass" | "direct" | "adblock" | "bank_safe" | "tunnel" | "shield_http" | "fail"
    pub strategy: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactStats {
    pub running: bool,
    pub bypassed_count: u64,
    pub ads_blocked: u64,
    pub threats_blocked: u64,
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    pub avg_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub running: bool,
    pub bypassed_count: u64,
    pub ads_blocked: u64,
    pub threats_blocked: u64,
    pub dns_queries: u64,
    pub active_connections: usize,
    pub learned_strategies: usize,
    pub avg_latency_ms: u64,
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    pub hotspot_proxy_running: bool,
    pub hotspot_proxy_port: u16,
    pub public_wifi_shield_active: bool,
    pub upstream_tunnel_active: bool,
    pub kyk_mode: bool,
    pub ad_block_enabled: bool,
    pub doh_provider: String,
    pub operation_mode: String,
    pub recent_traffic: Vec<LiveTrafficItem>,
    pub recent_logs: Vec<String>,
}

pub struct AndroidEngine {
    pub vlan: sieve_core::virtual_lan::VirtualLanManager,
    pub doh: Arc<DohClient>,
    pub matcher: Arc<DomainMatcher>,
    pub shield: Arc<ExclusionShield>,
    pub ad_blocker: Arc<AdBlocker>,
    pub strategies: Arc<StrategyStore>,
    pub sni_proxy: Arc<SniProxy>,
    pub connect_proxy: Arc<ConnectProxy>,
    pub config: RwLock<AndroidConfig>,

    pub running: AtomicBool,
    pub tun_generation: AtomicU64,
    pub bypassed_count: AtomicU64,
    pub threats_blocked: AtomicU64,
    pub dns_queries: AtomicU64,
    pub active_connections: AtomicUsize,
    recent_latencies: Mutex<VecDeque<u64>>,
    pub tx_bytes: AtomicU64,
    pub rx_bytes: AtomicU64,

    direct_cache: RwLock<HashMap<String, Instant>>,
    hotspot_bound_key: Mutex<Option<(Vec<(String, u8)>, u16)>>,
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
    tun_wake: Mutex<Option<WakeCallback>>,
    traffic_feed: Mutex<VecDeque<LiveTrafficItem>>,
    traffic_seq: AtomicU64,
    recent_dns: Mutex<VecDeque<(String, Instant)>>,
    always_relay: Arc<DomainMatcher>,
}

impl AndroidEngine {
    pub fn new(data_dir: Option<PathBuf>) -> Arc<Self> {
        let cfg = AndroidConfig::default();
        let doh = Arc::new(DohClient::new(cfg.doh_provider));
        let matcher = Arc::new(DomainMatcher::new());
        let shield = Arc::new(ExclusionShield::default());
        let ad_blocker = Arc::new(AdBlocker::new(cfg.ad_block_enabled));
        let strategies = match data_dir {
            Some(dir) => Arc::new(StrategyStore::with_path(true, dir.join("strategies.json"))),
            None => Arc::new(StrategyStore::new(false)),
        };
        let sni_proxy = Arc::new(SniProxy::new(
            Arc::clone(&matcher),
            Arc::clone(&shield),
            Arc::clone(&doh),
            Arc::clone(&strategies),
            0,
            0,
            false,
        ));
        let connect_proxy = Arc::new(ConnectProxy::new(
            Arc::clone(&matcher),
            Arc::clone(&shield),
            Arc::clone(&doh),
            Arc::clone(&sni_proxy),
            cfg.hotspot_proxy_port,
        ));
        connect_proxy.attach_ad_blocker(Arc::clone(&ad_blocker));

        let engine = Arc::new(Self {
            vlan: sieve_core::virtual_lan::VirtualLanManager::new(doh.clone()),
            doh,
            matcher,
            shield,
            ad_blocker,
            strategies,
            sni_proxy,
            connect_proxy,
            config: RwLock::new(cfg.clone()),
            running: AtomicBool::new(false),
            tun_generation: AtomicU64::new(0),
            bypassed_count: AtomicU64::new(0),
            threats_blocked: AtomicU64::new(0),
            dns_queries: AtomicU64::new(0),
            active_connections: AtomicUsize::new(0),
            recent_latencies: Mutex::new(VecDeque::with_capacity(20)),
            tx_bytes: AtomicU64::new(0),
            rx_bytes: AtomicU64::new(0),
            direct_cache: RwLock::new(HashMap::new()),
            hotspot_bound_key: Mutex::new(None),
            stop_tx: Mutex::new(None),
            tun_wake: Mutex::new(None),
            traffic_feed: Mutex::new(VecDeque::with_capacity(MAX_TRAFFIC_FEED)),
            traffic_seq: AtomicU64::new(1),
            recent_dns: Mutex::new(VecDeque::with_capacity(128)),
            always_relay: Arc::new(DomainMatcher::new()),
        });
        engine.apply_config(cfg);
        engine
    }

    pub fn apply_config(&self, mut cfg: AndroidConfig) {
        let campus_or_dorm = cfg.kyk_mode || cfg.campus_eduroam_mode;
        let effective_isp = if cfg.kyk_mode
            || ((cfg.campus_eduroam_mode || cfg.eduroam_gaming_mode)
                && cfg.isp_preset == IspPreset::Auto)
        {
            IspPreset::GsbWifi
        } else {
            cfg.isp_preset
        };

        // On GSBWiFi & Eduroam, AdGuard DNS endpoints are often blocked/throttled without fallback.
        // Switch upstream DoH to Auto (8.8.8.8/1.1.1.1 + DoT :853) while keeping local AdBlocker enabled!
        let mut effective_doh = if campus_or_dorm
            && matches!(
                cfg.doh_provider,
                DohProvider::AdGuardAdBlock | DohProvider::AdGuard
            )
        {
            if cfg.doh_provider == DohProvider::AdGuardAdBlock {
                cfg.ad_block_enabled = true;
            }
            DohProvider::Auto
        } else if cfg.kyk_mode && cfg.doh_provider == DohProvider::Auto {
            DohProvider::Cloudflare
        } else {
            cfg.doh_provider
        };

        // Validate custom DoH/DoT URL (prevent SSRF and empty custom URL breaking DNS)
        if effective_doh == DohProvider::Custom {
            let trimmed = cfg.custom_doh_url.trim();
            let valid = !trimmed.is_empty()
                && (trimmed.starts_with("https://")
                    || trimmed.starts_with("tls://")
                    || trimmed.starts_with("dot://"))
                && validate_custom_dns_target(trimmed).is_ok();
            if valid {
                self.doh.set_custom_url(trimmed);
            } else {
                log_line("[ANDROID] Özel DoH/DoT URL geçersiz veya boş; Otomatik DoH kullanılıyor.");
                effective_doh = DohProvider::Auto;
                cfg.doh_provider = DohProvider::Auto;
            }
        }

        // Validate BYO upstream tunnel URL
        if cfg.upstream_tunnel_enabled {
            let trimmed = cfg.upstream_tunnel_url.trim();
            let scheme_ok = trimmed.starts_with("vless://")
                || trimmed.starts_with("https://")
                || trimmed.starts_with("http://")
                || trimmed.starts_with("socks5://");
            if trimmed.is_empty()
                || !scheme_ok
                || validate_relay_target(trimmed, cfg.hotspot_proxy_port.max(1024)).is_err()
            {
                log_line("[ANDROID] BYO tünel URL geçersiz; tünel güvenlik nedeniyle kapatıldı.");
                cfg.upstream_tunnel_enabled = false;
            }
        }

        if cfg.hotspot_proxy_port < 1024 {
            cfg.hotspot_proxy_port = 8080;
        }
        cfg.hotspot_prefix_len = cfg.hotspot_prefix_len.clamp(8, 30);

        self.doh.set_provider(effective_doh);
        self.doh.set_gsb_mode(campus_or_dorm);
        self.doh.set_dot_fallback(true);
        self.ad_blocker.set_enabled(cfg.ad_block_enabled);
        self.ad_blocker
            .set_custom_rules(cfg.adblock_whitelist.clone(), cfg.adblock_custom_block.clone());
        self.sni_proxy
            .update_settings(effective_isp, cfg.bypass_mode, true, None, None);
        self.connect_proxy.set_operation_mode(cfg.operation_mode);
        self.connect_proxy.set_port(cfg.hotspot_proxy_port);

        // Build SieveConfig rule set from enabled community packs + custom domains + crisis mode + custom groups
        let mut sieve_cfg = SieveConfig::default();
        sieve_cfg.social_media_crisis_mode = cfg.social_media_crisis_mode;
        sieve_cfg.custom_groups = cfg.custom_groups.clone();
        // On Eduroam / Campus Gaming Mode, allow DPI bypass for game domains (Riot, Steam, Epic, EA, etc.)
        // while keeping Turkish banks, e-Devlet, and captive portals strictly protected.
        sieve_cfg.exclusion_shield.protect_anticheat_games = !cfg.eduroam_gaming_mode;
        sieve_cfg.exclusion_shield.protect_banks_gov = true;
        self.shield.update_from_config(&sieve_cfg.exclusion_shield);
        for p in &mut sieve_cfg.profiles {
            p.enabled = cfg.enabled_pack_ids.iter().any(|id| id == &p.id);
        }
        for d in &cfg.custom_domains {
            sieve_cfg.ensure_custom_domain(d, None);
        }
        self.matcher.update_from_config(&sieve_cfg);
        self.always_relay.update(sieve_cfg.all_always_relay_domains());

        *self.config.write().unwrap_or_else(|e| e.into_inner()) = cfg;
        log_line("[ANDROID] Yapılandırma güncellendi.");
    }

    pub fn sync_hotspot_proxy(self: &Arc<Self>, rt: &tokio::runtime::Handle) {
        let cfg = self.current_config();
        let mut subnets: Vec<IpSubnet> = Vec::new();
        for raw in &cfg.hotspot_bind_subnets {
            let mut parts = raw.trim().split('/');
            let ip_part = parts.next().unwrap_or("").trim();
            let prefix = parts
                .next()
                .and_then(|p| p.trim().parse::<u8>().ok())
                .unwrap_or(24)
                .clamp(8, 30);
            if let Ok(ip) = ip_part.parse::<Ipv4Addr>() {
                if !ip.is_loopback() && !ip.is_unspecified() && !subnets.iter().any(|s| s.addr == ip) {
                    subnets.push(IpSubnet {
                        addr: ip,
                        prefix_len: prefix,
                    });
                }
            }
        }
        if subnets.is_empty() {
            if let Ok(ip) = cfg.hotspot_bind_ip.trim().parse::<Ipv4Addr>() {
                if !ip.is_loopback() && !ip.is_unspecified() {
                    subnets.push(IpSubnet {
                        addr: ip,
                        prefix_len: cfg.hotspot_prefix_len.clamp(8, 30),
                    });
                }
            }
        }

        if !cfg.hotspot_proxy_enabled || !self.running.load(Ordering::SeqCst) || subnets.is_empty() {
            if self.connect_proxy.is_running() {
                self.connect_proxy.stop();
            }
            *self.hotspot_bound_key.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if cfg.hotspot_proxy_enabled && self.running.load(Ordering::SeqCst) && subnets.is_empty()
            {
                log_line("[ANDROID] Hotspot arayüzü bulunamadı; güvenlik nedeniyle açık LAN proxy başlatılmadı.");
            }
            return;
        }

        let port = cfg.hotspot_proxy_port.max(1024);
        let key_subnets: Vec<(String, u8)> = subnets
            .iter()
            .map(|s| (s.addr.to_string(), s.prefix_len))
            .collect();
        let desired_key = (key_subnets, port);

        let mut bound_guard = self.hotspot_bound_key.lock().unwrap_or_else(|e| e.into_inner());
        let needs_rebind = *bound_guard != Some(desired_key.clone());
        let was_running = self.connect_proxy.is_running();

        if was_running && !needs_rebind {
            return;
        }
        if was_running {
            self.connect_proxy.stop();
        }
        *bound_guard = Some(desired_key.clone());
        drop(bound_guard);

        self.connect_proxy.set_share_subnets(subnets);
        self.connect_proxy.set_port(port);

        let me = Arc::clone(self);
        rt.spawn(async move {
            if was_running {
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
            // The VPN may have stopped or switched networks during the wait.
            let still_wanted = || {
                me.running.load(Ordering::SeqCst)
                    && *me.hotspot_bound_key.lock().unwrap_or_else(|e| e.into_inner())
                        == Some(desired_key.clone())
            };
            if !still_wanted() {
                return;
            }
            if let Err(e) = me.connect_proxy.start().await {
                log_line(format!("[ANDROID] Hotspot LAN Proxy başlatılamadı: {e}"));
                // Forget the key so the next sync tries again.
                let mut key = me.hotspot_bound_key.lock().unwrap_or_else(|e| e.into_inner());
                if *key == Some(desired_key.clone()) {
                    *key = None;
                }
            } else if !me.running.load(Ordering::SeqCst) {
                me.connect_proxy.stop();
            }
        });
    }

    pub fn current_config(&self) -> AndroidConfig {
        self.config.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn local_dns_ipv4s(&self) -> Vec<Ipv4Addr> {
        self.current_config()
            .local_dns_servers
            .iter()
            .filter_map(|s| s.trim().parse::<Ipv4Addr>().ok())
            .filter(|ip| {
                !ip.is_loopback()
                    && !ip.is_unspecified()
                    && *ip != Ipv4Addr::new(10, 10, 0, 1)
            })
            .collect()
    }

    pub fn local_dns_ips(&self) -> Vec<IpAddr> {
        self.current_config()
            .local_dns_servers
            .iter()
            .filter_map(|s| s.trim().parse::<IpAddr>().ok())
            .filter(|ip| {
                if ip.is_loopback() || ip.is_unspecified() {
                    return false;
                }
                match ip {
                    IpAddr::V4(v4) => *v4 != Ipv4Addr::new(10, 10, 0, 1),
                    IpAddr::V6(v6) => {
                        let seg = v6.segments();
                        !(seg[0] == 0xfd00 && seg[1] == 0x51e7 && seg[7] == 1)
                    }
                }
            })
            .collect()
    }

    pub fn is_ad_blocked_with_rules(&self, domain: &str) -> bool {
        // Never accidentally break Turkish e-Devlet/government or core X / Twitter endpoints
        let lower = domain.trim().to_ascii_lowercase();
        if Self::is_gov_domain(&lower) {
            return false;
        }
        if matches!(
            lower.as_str(),
            "x.com" | "www.x.com" | "api.x.com" | "twitter.com" | "www.twitter.com" | "api.twitter.com" | "t.co"
        ) {
            return false;
        }
        self.ad_blocker.check_and_count(domain)
    }

    pub fn is_twitter_x_domain(host: &str) -> bool {
        let lower = host.trim().to_ascii_lowercase();
        TWITTER_X_CORE_DOMAINS
            .iter()
            .any(|rule| matches_domain_or_subdomain(&lower, rule))
    }

    pub fn is_gov_domain(host: &str) -> bool {
        let lower = host.trim().to_ascii_lowercase();
        GOV_ONLY_DOMAINS
            .iter()
            .any(|rule| matches_domain_or_subdomain(&lower, rule))
    }

    pub fn is_bank_domain(host: &str) -> bool {
        let lower = host.trim().to_ascii_lowercase();
        BANK_ONLY_DOMAINS
            .iter()
            .any(|rule| matches_domain_or_subdomain(&lower, rule))
    }

    pub fn should_block_plain_http(&self, host: &str) -> bool {
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        if !cfg.public_wifi_shield_enabled || !cfg.strict_https_public_wifi || !cfg.is_public_wifi_active
        {
            return false;
        }
        // Fail closed when Host header is missing on untrusted public Wi-Fi
        if host.is_empty() {
            return true;
        }
        if is_captive_portal_domain(host) || Self::is_gov_domain(host) {
            return false;
        }
        true
    }

    #[cfg(test)]
    pub fn is_campus_or_dorm_active(&self) -> bool {
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.kyk_mode || cfg.campus_eduroam_mode
    }

    pub fn should_use_local_dns_first(&self, domain: &str) -> bool {
        if is_captive_portal_domain(domain) {
            return true;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        for suffix in &cfg.split_dns_suffixes {
            let s = suffix.trim().trim_start_matches('.').trim_end_matches('.').to_ascii_lowercase();
            if !s.is_empty() && (d == s || d.ends_with(&format!(".{s}"))) {
                return true;
            }
        }
        if cfg.campus_eduroam_mode && matches_domain_or_subdomain(domain, "edu.tr") {
            return true;
        }
        // Resolve Turkish e-Devlet/government domains via local Turkish ISP DNS first when not on untrusted public Wi-Fi
        // (falls back immediately to DoH if local DNS fails).
        if Self::is_gov_domain(domain) && !(cfg.public_wifi_shield_enabled && cfg.is_public_wifi_active) {
            return true;
        }
        false
    }

    pub fn should_allow_local_campus_dns_fallback(&self, domain: &str) -> bool {
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        if !(cfg.kyk_mode || cfg.campus_eduroam_mode) {
            return false;
        }
        if Self::is_bank_domain(domain) {
            return false;
        }
        if cfg.doh_provider == DohProvider::Custom {
            return false;
        }
        if cfg.upstream_tunnel_enabled && !cfg.upstream_tunnel_url.trim().is_empty() {
            return false;
        }
        true
    }

    pub fn should_allow_plain_udp_dns_fallback(&self, domain: &str) -> bool {
        if is_captive_portal_domain(domain) {
            return true;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        if cfg.doh_provider == DohProvider::Custom {
            return false;
        }
        if cfg.public_wifi_shield_enabled && cfg.is_public_wifi_active {
            return false;
        }
        if cfg.bank_safe_dns_enabled && Self::is_bank_domain(domain) {
            return false;
        }
        if cfg.upstream_tunnel_enabled && !cfg.upstream_tunnel_url.trim().is_empty() {
            return false;
        }
        true
    }

    /// Last-resort carrier/ISP local DNS fallback (with strict private/poisoned IP filtering)
    /// when DoH + DoT + 1.1.1.1:53 + 8.8.8.8:53 all fail on cellular or trusted Wi-Fi.
    /// Strictly blocked on untrusted public Wi-Fi, banks, custom DoH, or BYO tunnel.
    pub fn should_allow_carrier_dns_fallback(&self, domain: &str) -> bool {
        self.should_allow_plain_udp_dns_fallback(domain)
    }

    pub fn should_tunnel_udp_via_upstream(&self, dst_ip: IpAddr, dst_port: u16) -> Option<String> {
        if dst_port == 53 {
            return None;
        }
        let is_private_or_local = match dst_ip {
            IpAddr::V4(v4) => {
                v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_multicast()
            }
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
        if is_private_or_local {
            return None;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        let url = cfg.upstream_tunnel_url.trim();
        if cfg.upstream_tunnel_enabled
            && !url.is_empty()
            && cfg.upstream_tunnel_mode == "all_except_gov"
            && sieve_core::upstream_tunnel::supports_udp_tunnel(url)
        {
            Some(url.to_string())
        } else {
            None
        }
    }

    pub fn should_drop_udp_for_tunnel_leak(&self, dst_ip: IpAddr, dst_port: u16) -> bool {
        if dst_port == 53 {
            return false;
        }
        let is_private_or_local = match dst_ip {
            IpAddr::V4(v4) => {
                v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_multicast()
            }
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
        if is_private_or_local {
            return false;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        let url = cfg.upstream_tunnel_url.trim();
        cfg.public_wifi_shield_enabled
            && cfg.upstream_tunnel_enabled
            && !url.is_empty()
            && cfg.upstream_tunnel_mode == "all_except_gov"
            && !sieve_core::upstream_tunnel::supports_udp_tunnel(url)
    }

    pub fn should_use_upstream_tunnel(&self, host: &str) -> Option<String> {
        if host.is_empty() || Self::is_gov_domain(host) || is_captive_portal_domain(host) {
            return None;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        let url = cfg.upstream_tunnel_url.trim();
        if !cfg.upstream_tunnel_enabled || url.is_empty() {
            return None;
        }
        // Per-group always_relay override (when BYO tunnel is enabled)
        if self.always_relay.is_matched(host) {
            return Some(url.to_string());
        }
        match cfg.upstream_tunnel_mode.as_str() {
            "all_except_gov" => Some(url.to_string()),
            "banks_only" => {
                if Self::is_bank_domain(host) {
                    Some(url.to_string())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn should_use_upstream_tunnel_for_ip_tcp(&self) -> Option<String> {
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        let url = cfg.upstream_tunnel_url.trim();
        if cfg.upstream_tunnel_enabled && !url.is_empty() && cfg.upstream_tunnel_mode == "all_except_gov"
        {
            Some(url.to_string())
        } else {
            None
        }
    }

    pub fn should_fallback_to_upstream_tunnel(&self, host: &str) -> Option<String> {
        if host.is_empty() || Self::is_gov_domain(host) || is_captive_portal_domain(host) {
            return None;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        let url = cfg.upstream_tunnel_url.trim();
        if !cfg.upstream_tunnel_enabled || url.is_empty() {
            return None;
        }
        if cfg.upstream_tunnel_mode == "fallback_only" {
            Some(url.to_string())
        } else {
            None
        }
    }

    pub fn is_known_blocked_domain(&self, host: &str) -> bool {
        !self.shield.is_excluded(host) && self.matcher.is_matched(host)
    }

    pub fn should_use_smart_auto(&self, host: &str) -> bool {
        if self.shield.is_excluded(host) {
            return false;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.operation_mode == OperationMode::SmartAuto
    }

    pub fn is_direct_cached(&self, host: &str) -> bool {
        let key = host.trim().to_ascii_lowercase();
        let guard = self.direct_cache.read().unwrap_or_else(|e| e.into_inner());
        guard.get(&key).map(|exp| Instant::now() < *exp).unwrap_or(false)
    }

    pub fn mark_direct_cached(&self, host: &str) {
        let key = host.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let mut guard = self.direct_cache.write().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_DIRECT_CACHE {
            guard.clear();
        }
        guard.insert(key, Instant::now() + DIRECT_CACHE_TTL);
    }

    pub fn evict_direct_cached(&self, host: &str) {
        let key = host.trim().to_ascii_lowercase();
        self.direct_cache
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key);
    }

    pub fn record_traffic(&self, domain: &str, action: &str, strategy: &str, latency_ms: u64) {
        if action == "bypass" {
            self.bypassed_count.fetch_add(1, Ordering::Relaxed);
            if latency_ms > 0 {
                let mut lat = self
                    .recent_latencies
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if lat.len() >= 20 {
                    lat.pop_front();
                }
                lat.push_back(latency_ms);
            }
        }
        let seq = self.traffic_seq.fetch_add(1, Ordering::Relaxed);
        crate::field_events::traffic(seq, action, strategy, latency_ms);
        let item = LiveTrafficItem {
            seq,
            time: Local::now().format("%H:%M:%S").to_string(),
            domain: domain.to_string(),
            action: action.to_string(),
            strategy: strategy.to_string(),
            latency_ms,
        };
        let mut guard = self.traffic_feed.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_TRAFFIC_FEED {
            guard.pop_front();
        }
        guard.push_back(item);
    }

    pub fn set_tun_handles(&self, tx: Option<watch::Sender<bool>>, wake: Option<WakeCallback>) {
        let prev_wake = {
            let mut wg = self.tun_wake.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *wg, wake)
        };
        let prev_tx = {
            let mut guard = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *guard, tx)
        };
        if let Some(prev) = prev_tx {
            let _ = prev.send(true);
        }
        if let Some(w) = prev_wake {
            w();
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if self.connect_proxy.is_running() {
            self.connect_proxy.stop();
        }
        *self.hotspot_bound_key.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let prev_tx = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(tx) = prev_tx {
            let _ = tx.send(true);
        }
        let prev_wake = self.tun_wake.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(w) = prev_wake {
            w();
        }
        log_line("[ANDROID] VPN motoru durduruldu.");
    }

    pub fn on_network_changed(&self) {
        self.doh.clear_cache();
        self.sni_proxy.clear_blackhole_cache();
        self.strategies.clear();
        self.direct_cache
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        log_line("[ANDROID] Ağ değişimi algılandı: DNS, direkt ve DPI strateji önbelleği tazelendi.");
    }

    pub fn clear_logs(&self) {
        LogBus::global().clear();
        self.traffic_feed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn compact_stats(&self) -> CompactStats {
        let avg_latency_ms = {
            let lat = self
                .recent_latencies
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if lat.is_empty() {
                0
            } else {
                let sum: u64 = lat.iter().copied().sum();
                sum / (lat.len() as u64)
            }
        };
        CompactStats {
            running: self.running.load(Ordering::SeqCst),
            bypassed_count: self.bypassed_count.load(Ordering::Relaxed),
            ads_blocked: self.ad_blocker.blocked_count(),
            threats_blocked: self.threats_blocked.load(Ordering::Relaxed),
            tx_bytes: self.tx_bytes.load(Ordering::Relaxed),
            rx_bytes: self.rx_bytes.load(Ordering::Relaxed),
            avg_latency_ms,
        }
    }

    pub fn status(&self) -> EngineStatus {
        let cfg = self.current_config();
        let compact = self.compact_stats();
        let recent_traffic = self
            .traffic_feed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .rev()
            .take(50)
            .cloned()
            .collect();
        let recent_logs = LogBus::global()
            .snapshot()
            .into_iter()
            .rev()
            .take(60)
            .collect();

        EngineStatus {
            running: compact.running,
            bypassed_count: compact.bypassed_count,
            ads_blocked: compact.ads_blocked,
            threats_blocked: compact.threats_blocked,
            dns_queries: self.dns_queries.load(Ordering::Relaxed),
            active_connections: self.active_connections.load(Ordering::Relaxed),
            learned_strategies: self.strategies.snapshot().len(),
            avg_latency_ms: compact.avg_latency_ms,
            tx_bytes: compact.tx_bytes,
            rx_bytes: compact.rx_bytes,
            hotspot_proxy_running: self.connect_proxy.is_running(),
            hotspot_proxy_port: self.connect_proxy.port(),
            public_wifi_shield_active: cfg.public_wifi_shield_enabled && cfg.is_public_wifi_active,
            upstream_tunnel_active: cfg.upstream_tunnel_enabled
                && !cfg.upstream_tunnel_url.trim().is_empty(),
            kyk_mode: cfg.kyk_mode,
            ad_block_enabled: cfg.ad_block_enabled,
            doh_provider: cfg.doh_provider.label().to_string(),
            operation_mode: match cfg.operation_mode {
                OperationMode::SmartAuto => "Akıllı Otomatik".into(),
                OperationMode::WhitelistOnly => "Sadece Liste".into(),
            },
            recent_traffic,
            recent_logs,
        }
    }

    pub async fn run_health_scan(&self) -> HealthScanResult {
        run_health_scan_with_sys_dns(&self.doh, self.local_dns_ipv4s()).await
    }

    pub async fn audit_wifi_security(&self) -> WifiSecurityAuditResult {
        let sw = Instant::now();
        let local_dns = self.local_dns_ipv4s();

        let (health, tls_cf_doh, tls_bank_doh) = tokio::join!(
            run_health_scan_with_sys_dns(&self.doh, local_dns.clone()),
            probe_tls_certificate(&self.doh, "cloudflare.com"),
            probe_tls_certificate(&self.doh, "www.garantibbva.com.tr"),
        );

        let mut dns_hijack = health.isp_dns_poisoned;
        let mut tls_mitm = false;
        let mut mitm_notes: Vec<String> = Vec::new();
        let mut dns_detail = if local_dns.is_empty() {
            "Yerel Wi-Fi DNS sunucusu okunamadı (aktif ağ bağlantısı eksik olabilir); Sieve sorguları şifreli DoH ile koruyor.".to_string()
        } else {
            format!(
                "Yerel ağ DNS ({}) kontrol edildi; Sieve tüm sorguları şifreli DoH ile koruyor.",
                local_dns[0]
            )
        };

        if let Some(&dns_ip) = local_dns.first() {
            for target in ["cloudflare.com", "www.garantibbva.com.tr"] {
                let q = build_dns_query(target, 1);
                let (udp_res, doh_ips) = tokio::join!(
                    query_udp_dns_single(dns_ip, 53, &q, Duration::from_millis(1200)),
                    self.doh.resolve_a(target, true),
                );
                if let Some(resp) = udp_res {
                    let rcode = resp.get(3).map(|b| b & 0x0F).unwrap_or(0);
                    let udp_ips = parse_a_records_unfiltered(&resp);
                    let poisoned_addr = udp_ips.iter().any(|ip| !is_public_routable_ipv4(*ip));
                    if poisoned_addr || (rcode == 3 && !doh_ips.is_empty()) {
                        dns_hijack = true;
                        dns_detail = format!(
                            "Yerel ağ DNS ({}) {} için müdahaleli/sahte yanıt döndü! Sieve şifreli DoH ile koruyor.",
                            dns_ip, target
                        );
                    } else if !doh_ips.is_empty() {
                        // Also probe TLS certificate directly on any divergent IP returned by local Wi-Fi DNS
                        for ip in udp_ips.into_iter().filter(|i| !doh_ips.contains(i)).take(1) {
                            if let TlsProbeOutcome::Mitm(msg) =
                                probe_tls_certificate_ip(IpAddr::V4(ip), target).await
                            {
                                tls_mitm = true;
                                mitm_notes.push(format!("{target} ({ip}): {msg}"));
                            }
                        }
                    }
                }
            }
        }

        if health.isp_dns_poisoned && !local_dns.is_empty() {
            dns_detail = format!(
                "Yerel ağ DNS trafiğine müdahale ediyor ({}). Sieve şifreli DoH ile koruyor.",
                health.isp_dns_detail
            );
        }

        let tls_detail = match (&tls_cf_doh, &tls_bank_doh) {
            (TlsProbeOutcome::Mitm(msg), _) => {
                tls_mitm = true;
                format!("TEHLİKE: Sahte TLS sertifikası (MITM) algılandı! ({msg})")
            }
            (_, TlsProbeOutcome::Mitm(msg)) => {
                tls_mitm = true;
                format!("TEHLİKE: Banka TLS sertifikasında MITM algılandı! ({msg})")
            }
            _ if tls_mitm => {
                format!(
                    "TEHLİKE: Yerel DNS yönlendirmesi sahte TLS sertifikasına çıktı! ({})",
                    mitm_notes.join("; ")
                )
            }
            (TlsProbeOutcome::Valid, TlsProbeOutcome::Valid) => {
                "Cloudflare ve Türk bankası TLS sertifika zincirleri doğrulandı (MITM yok).".into()
            }
            (TlsProbeOutcome::Valid, TlsProbeOutcome::Unreachable)
            | (TlsProbeOutcome::Unreachable, TlsProbeOutcome::Valid) => {
                "TLS sertifika zinciri doğrulandı (MITM bulgusu yok).".into()
            }
            (TlsProbeOutcome::Unreachable, TlsProbeOutcome::Unreachable) => {
                "TLS doğrulama uç noktalarına ulaşılamadı (captive portal veya internet kesintisi olabilir).".into()
            }
        };

        let (risk_level, summary) = if tls_mitm {
            self.threats_blocked.fetch_add(1, Ordering::Relaxed);
            (
                "danger".to_string(),
                "Bu Wi-Fi ağında HTTPS araya girme (MITM) şüphesi var! Bankacılık için BYO Tünel veya mobil veri kullanın.".to_string(),
            )
        } else if dns_hijack {
            (
                "caution".to_string(),
                "Ağ DNS müdahalesi yapıyor ancak Sieve Şifreli DoH + Banka Kalkanı aktif; güvenle devam edebilirsiniz.".to_string(),
            )
        } else if local_dns.is_empty() {
            (
                "caution".to_string(),
                "Yerel DNS sunucusu okunamadı (tam DNS denetimi yapılamadı). Sieve şifreli DoH aktif.".to_string(),
            )
        } else {
            (
                "safe".to_string(),
                "Wi-Fi ağı temiz görünüyor. Şifreli DoH + HTTPS-Only + Banka Kalkanı aktif.".to_string(),
            )
        };

        WifiSecurityAuditResult {
            risk_level,
            dns_hijack_detected: dns_hijack,
            dns_detail,
            tls_mitm_detected: tls_mitm,
            tls_detail,
            summary,
            elapsed_ms: sw.elapsed().as_millis() as u64,
        }
    }

    pub async fn test_upstream_tunnel(&self, url: &str) -> RelayTestResult {
        test_relay_connection(url, &self.doh, 0).await
    }

    pub async fn test_domain(&self, domain: &str) -> DiagnoseResult {
        self.sni_proxy.test_domain(domain).await
    }

    pub fn record_dns_query(&self, domain: &str) {
        let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        if d.is_empty() || !d.contains('.') || is_captive_portal_domain(&d) {
            return;
        }
        let mut guard = self.recent_dns.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        while let Some((_, at)) = guard.front() {
            if now.saturating_duration_since(*at) > Duration::from_secs(90) || guard.len() >= 120 {
                guard.pop_front();
            } else {
                break;
            }
        }
        guard.push_back((d, now));
    }

    pub async fn scan_missing_cdns(&self, window_secs: u64) -> Vec<CdnCandidateResult> {
        let cutoff = Duration::from_secs(window_secs.clamp(10, 120));
        let now = Instant::now();
        let mut candidates = Vec::new();
        {
            let guard = self.recent_dns.lock().unwrap_or_else(|e| e.into_inner());
            for (d, at) in guard.iter().rev() {
                if now.saturating_duration_since(*at) <= cutoff
                    && !self.matcher.is_matched(d)
                    && !self.shield.is_excluded(d)
                    && !self.is_ad_blocked_with_rules(d)
                    && !candidates.contains(d)
                {
                    candidates.push(d.clone());
                    if candidates.len() >= 15 {
                        break;
                    }
                }
            }
        }
        scan_missing_cdns_from_domains(candidates, &self.doh).await
    }

    pub fn get_learned_strategies(&self) -> HashMap<String, String> {
        self.strategies.snapshot()
    }

    pub fn reset_strategy(&self, domain: &str) -> bool {
        self.strategies.remove(domain)
    }

    pub fn reset_all_strategies(&self) {
        self.strategies.clear();
        self.matcher.clear_session_domains();
        self.direct_cache.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn default_packs() -> Vec<ServiceProfile> {
        default_profiles()
    }
}

enum TlsProbeOutcome {
    Valid,
    Mitm(String),
    Unreachable,
}

async fn probe_tls_certificate(doh: &DohClient, host: &str) -> TlsProbeOutcome {
    let ip = match doh.resolve_a(host, false).await.into_iter().next() {
        Some(v4) => IpAddr::V4(v4),
        None => return TlsProbeOutcome::Unreachable,
    };
    probe_tls_certificate_ip(ip, host).await
}

async fn probe_tls_certificate_ip(ip: IpAddr, host: &str) -> TlsProbeOutcome {
    let Ok(tcp) = connect_with_timeout(ip, 443, Duration::from_secs(3)).await else {
        return TlsProbeOutcome::Unreachable;
    };
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("rustls versions")
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(Arc::new(cfg));
    let Ok(server_name) = rustls_pki_types::ServerName::try_from(host.to_string()) else {
        return TlsProbeOutcome::Unreachable;
    };

    match tokio::time::timeout(Duration::from_secs(4), connector.connect(server_name, tcp)).await {
        Ok(Ok(_tls)) => TlsProbeOutcome::Valid,
        Ok(Err(e)) => {
            let msg = e.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("invalid")
                || lower.contains("certificate")
                || lower.contains("unknownissuer")
                || lower.contains("signature")
                || lower.contains("notvalidforname")
            {
                TlsProbeOutcome::Mitm(msg)
            } else {
                TlsProbeOutcome::Unreachable
            }
        }
        Err(_) => TlsProbeOutcome::Unreachable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_config_rejects_private_custom_doh_and_invalid_tunnel() {
        let eng = AndroidEngine::new(None);
        let cfg = AndroidConfig {
            doh_provider: DohProvider::Custom,
            custom_doh_url: "https://127.0.0.1/dns-query".into(),
            upstream_tunnel_enabled: true,
            upstream_tunnel_url: "vless://invalid@1.2.3.4:443".into(),
            ..Default::default()
        };
        eng.apply_config(cfg);
        let saved = eng.current_config();
        assert_eq!(saved.doh_provider, DohProvider::Auto);
        assert!(!saved.upstream_tunnel_enabled);
    }

    #[test]
    fn plain_udp_dns_fallback_blocked_on_public_wifi_banks_custom_and_tunnel() {
        let eng = AndroidEngine::new(None);
        // Safe home network, ordinary domain -> allowed
        assert!(eng.should_allow_plain_udp_dns_fallback("example.com"));
        // Captive portal always allowed
        assert!(eng.should_allow_plain_udp_dns_fallback("connectivitycheck.gstatic.com"));

        // Public Wi-Fi active -> disallowed
        let mut cfg = AndroidConfig::default();
        cfg.public_wifi_shield_enabled = true;
        cfg.is_public_wifi_active = true;
        eng.apply_config(cfg.clone());
        assert!(!eng.should_allow_plain_udp_dns_fallback("example.com"));

        // Home Wi-Fi, bank domain with bank_safe_dns -> disallowed
        cfg.is_public_wifi_active = false;
        cfg.bank_safe_dns_enabled = true;
        eng.apply_config(cfg.clone());
        assert!(!eng.should_allow_plain_udp_dns_fallback("www.garantibbva.com.tr"));
        assert!(eng.should_allow_plain_udp_dns_fallback("example.com"));

        // Custom DoH -> disallowed
        cfg.doh_provider = DohProvider::Custom;
        cfg.custom_doh_url = "https://dns.quad9.net/dns-query".into();
        eng.apply_config(cfg.clone());
        assert!(!eng.should_allow_plain_udp_dns_fallback("example.com"));
    }

    #[test]
    fn plain_http_shield_fails_closed_when_host_missing_on_public_wifi() {
        let eng = AndroidEngine::new(None);
        let cfg = AndroidConfig {
            public_wifi_shield_enabled: true,
            strict_https_public_wifi: true,
            is_public_wifi_active: true,
            ..Default::default()
        };
        eng.apply_config(cfg);
        assert!(eng.should_block_plain_http(""));
        assert!(eng.should_block_plain_http("example.com"));
        assert!(!eng.should_block_plain_http("turkiye.gov.tr"));
        assert!(!eng.should_block_plain_http("connectivitycheck.gstatic.com"));
    }

    #[test]
    fn adblock_custom_rules_and_getirfinans_shield_work() {
        let eng = AndroidEngine::new(None);
        eng.apply_config(AndroidConfig {
            ad_block_enabled: true,
            adblock_whitelist: vec!["doubleclick.net".into()],
            adblock_custom_block: vec!["eviltracker.test".into()],
            ..Default::default()
        });
        assert!(!eng.is_ad_blocked_with_rules("ads.doubleclick.net"));
        assert!(eng.is_ad_blocked_with_rules("sub.eviltracker.test"));
        assert!(eng.shield.is_excluded("api.paycell.com.tr"));
        assert!(eng.shield.is_excluded("api.nkolay.com.tr"));
        assert!(eng.shield.is_excluded("api.getirfinans.com"));
        assert!(AndroidEngine::is_bank_domain("api.getirfinans.com.tr"));
    }

    #[test]
    fn direct_cache_and_smart_auto_flags() {
        let eng = AndroidEngine::new(None);
        assert!(!eng.is_direct_cached("example.com"));
        eng.mark_direct_cached("Example.COM");
        assert!(eng.is_direct_cached("example.com"));
        eng.evict_direct_cached("example.com");
        assert!(!eng.is_direct_cached("example.com"));
        assert!(!eng.should_use_smart_auto("www.turkiye.gov.tr"));
        assert!(eng.should_use_smart_auto("discord.com"));
    }

    #[test]
    fn eduroam_and_gsb_keep_local_adblock_and_switch_adguard_upstream() {
        let eng = AndroidEngine::new(None);
        eng.apply_config(AndroidConfig {
            campus_eduroam_mode: true,
            doh_provider: DohProvider::AdGuardAdBlock,
            ad_block_enabled: false,
            ..Default::default()
        });
        assert_eq!(eng.doh.provider(), DohProvider::Auto);
        assert!(eng.ad_blocker.is_enabled());
        assert!(eng.is_campus_or_dorm_active());
        assert!(eng.should_use_local_dns_first("obs.itu.edu.tr"));
        assert!(eng.should_use_local_dns_first("connectivitycheck.gstatic.com"));
        assert!(eng.should_use_local_dns_first("wifi.gsb.gov.tr"));
        assert!(!eng.should_use_local_dns_first("example.com"));
        assert!(eng.should_allow_local_campus_dns_fallback("example.com"));
        // Banks must NEVER fall back to plaintext local campus/dorm DNS
        assert!(!eng.should_allow_local_campus_dns_fallback("www.garantibbva.com.tr"));
    }

    #[test]
    fn eduroam_gaming_edevlet_and_udp_tunnel_policies_work() {
        let eng = AndroidEngine::new(None);
        // e-Devlet is never adblocked and uses local DNS first on cellular/trusted Wi-Fi
        assert!(!eng.is_ad_blocked_with_rules("www.turkiye.gov.tr"));
        assert!(!eng.is_ad_blocked_with_rules("giris.e-devlet.gov.tr"));
        assert!(eng.should_use_local_dns_first("www.turkiye.gov.tr"));
        assert!(eng.should_allow_carrier_dns_fallback("google.com"));

        // Eduroam gaming mode allows DPI bypass for game domains while preserving e-Devlet/bank exclusion
        eng.apply_config(AndroidConfig {
            eduroam_gaming_mode: true,
            campus_eduroam_mode: true,
            upstream_tunnel_enabled: true,
            upstream_tunnel_url: "vless://11111111-2222-3333-4444-555555555555@relay.example.com:443?security=tls".into(),
            upstream_tunnel_mode: "all_except_gov".into(),
            ..Default::default()
        });
        assert!(!eng.shield.is_excluded("auth.riotgames.com"));
        assert!(eng.shield.is_excluded("www.turkiye.gov.tr"));
        assert!(eng.shield.is_excluded("www.garantibbva.com.tr"));
        assert!(eng
            .should_tunnel_udp_via_upstream(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 12000)
            .is_some());
        assert!(!eng.should_drop_udp_for_tunnel_leak(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 12000));
    }
}
