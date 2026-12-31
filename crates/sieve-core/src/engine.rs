use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::adblock::AdBlocker;
use crate::config::{HotspotMode, IspPreset, OperationMode, SieveConfig};
use crate::connect_proxy::ConnectProxy;
use crate::diagnostics::{
    self, CdnCandidateResult, DiscordDiagResult, GsbWifiProbeResult, HealthScanResult,
};
use crate::discord_bridge::DiscordUpdateBridge;
use crate::dns_server::LocalDnsServer;
use crate::doh::{DohClient, DohPingResult};
use crate::ipc::{IpcRequest, IpcResponse};
use crate::gsb_auto::{self, Network};
use crate::log_bus::{log_line, LogBus};
use crate::matcher::{DomainMatcher, ExclusionShield};
use crate::process_tracker::ProcessTracker;
use crate::sni_proxy::{DiagnoseResult, IpSubnet, ProxyMetrics, SniProxy};
use crate::strategies::StrategyStore;
use crate::virtual_lan::VirtualLanManager;
use crate::win_net::{self, HotspotInterfaceInfo};

const LAN_OWNED_BY_OTHER: &str =
    "Bu odayı yalnızca açan kullanıcı veya yönetici değiştirebilir ya da kapatabilir.";
const HOTSPOT_CACHE_TTL: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopReport {
    pub stopped: bool,
    pub dns_restored: bool,
    pub pac_restored: bool,
    pub firewall_cleared: bool,
    pub ports_free: bool,
    pub remaining_steps: Vec<String>,
    pub status: EngineStatus,
}

#[derive(Debug, Clone, Copy)]
struct StopOutcome {
    dns_ok: bool,
    pac_ok: bool,
    firewall_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub running: bool,
    #[serde(default)]
    pub gsb_auto_enabled: bool,
    #[serde(default)]
    pub gsb_installed: bool,
    #[serde(default)]
    pub gsb_auto_status: String,
    #[serde(default)]
    pub gsb_auto_dns_ms: Option<u64>,
    pub operation_mode: OperationMode,
    pub social_media_crisis_mode: bool,
    #[serde(default)]
    pub eduroam_gaming_mode: bool,
    pub isp_preset: IspPreset,
    #[serde(default)]
    pub skip_system_dns: bool,
    #[serde(default)]
    pub doh_fail_open: bool,
    pub active_rules: usize,
    pub session_auto_domains: usize,
    pub pac_url: String,
    pub hotspot_active: bool,
    pub hotspot_sharing_enabled: bool,
    pub hotspot_ip: Option<String>,
    pub hotspot_setup_url: Option<String>,
    pub hotspot_pac_url: Option<String>,
    pub hotspot_clients: usize,
    pub metrics: ProxyMetrics,
    pub service_memory_mb: f64,
    pub doh_provider: String,
    #[serde(default)]
    pub discord_bridge_running: bool,
    #[serde(default)]
    pub discord_bridge_port: u16,
    #[serde(default)]
    pub ad_block_enabled: bool,
    #[serde(default)]
    pub ad_block_count: u64,
    #[serde(default)]
    pub ad_block_rules: usize,
    #[serde(default)]
    pub ui_language: String,
    pub version: String,
}

pub struct SieveEngine {
    pub config: RwLock<SieveConfig>,
    pub matcher: Arc<DomainMatcher>,
    pub always_relay: Arc<DomainMatcher>,
    pub shield: Arc<ExclusionShield>,
    pub process_tracker: Arc<ProcessTracker>,
    pub hotspot_client_hits: Arc<RwLock<HashMap<String, u64>>>,
    pub doh: Arc<DohClient>,
    pub strategies: Arc<StrategyStore>,
    pub dns_server: Arc<LocalDnsServer>,
    pub sni_proxy: Arc<SniProxy>,
    pub connect_proxy: Arc<ConnectProxy>,
    pub discord_bridge: Arc<DiscordUpdateBridge>,
    pub ad_blocker: Arc<AdBlocker>,
    pub virtual_lan: Arc<VirtualLanManager>,
    /// User SID that opened the current Virtual LAN room.
    lan_owner: RwLock<Option<String>>,
    /// Keeps the owner check and the room change it allows in one step.
    lan_gate: tokio::sync::Mutex<()>,
    pub daily_stats: diagnostics::DailyStatsStore,
    running: AtomicBool,
    shutting_down: AtomicBool,
    want_auto_start: AtomicBool,
    gsb_paused: AtomicBool,
    gsb_generation: AtomicU64,
    gsb_status: RwLock<(String, Option<u64>)>,
    hs_refreshing: Arc<AtomicBool>,
    lifecycle_lock: tokio::sync::Mutex<()>,
    diag_sem: Arc<tokio::sync::Semaphore>,
    last_dns_mutation: RwLock<Option<Instant>>,
    hs_cache: Arc<RwLock<(Instant, HotspotInterfaceInfo)>>,
    /// Network signature (Wi-Fi SSID + physical adapter IDs) recorded when Eduroam Gaming Mode was enabled.
    eduroam_network_sig: RwLock<Option<(Option<String>, Vec<String>)>>,
}

impl SieveEngine {
    pub fn new() -> Arc<Self> {
        let cfg = SieveConfig::load();
        let matcher = Arc::new(DomainMatcher::new());
        matcher.update_from_config(&cfg);
        let always_relay = Arc::new(DomainMatcher::new());
        always_relay.update(cfg.all_always_relay_domains());
        let shield = Arc::new(ExclusionShield::default());
        shield.update_from_config(&cfg.exclusion_shield);
        let process_tracker = Arc::new(ProcessTracker::new());
        process_tracker.set_builtin_anticheat_enabled(!cfg.eduroam_gaming_mode);
        process_tracker.update_excluded_apps(&cfg.exclusion_shield.excluded_apps);
        let hotspot_client_hits = Arc::new(RwLock::new(HashMap::new()));

        let doh = Arc::new(DohClient::new(cfg.doh_provider));
        doh.gsb.store(cfg.isp_preset == IspPreset::GsbWifi, Ordering::Relaxed);
        doh.set_gsb_preference(cfg.gsb_dns_preference);
        doh.set_custom_url(&cfg.custom_dns_url);
        doh.set_dot_fallback(cfg.enable_dot_fallback);
        let strategies = Arc::new(StrategyStore::new(true));

        let ad_blocker = Arc::new(AdBlocker::new(cfg.ad_block_enabled));
        ad_blocker.set_custom_rules(cfg.adblock_whitelist.clone(), cfg.adblock_custom_block.clone());
        let virtual_lan = Arc::new(VirtualLanManager::new(Arc::clone(&doh)));
        let daily_stats = diagnostics::DailyStatsStore::load();

        let dns_server = Arc::new(LocalDnsServer::new(
            Arc::clone(&matcher),
            Arc::clone(&shield),
            Arc::clone(&doh),
            53,
        ));
        dns_server.attach_ad_blocker(Arc::clone(&ad_blocker));
        dns_server.set_encrypt_all_dns(cfg.encrypt_all_dns);
        dns_server.set_auto_detect_poisoning(cfg.auto_detect_dns_poisoning);
        dns_server.set_strip_quic_https(
            cfg.strip_quic_https_records
                || cfg.social_media_crisis_mode
                || cfg.isp_preset == IspPreset::GsbWifi,
        );
        dns_server.set_block_icloud_relay(cfg.hotspot_sharing.block_icloud_private_relay);
        dns_server.set_split_suffixes(&cfg.split_dns_suffixes);
        dns_server.set_dhcp_upstreams(&win_net::collect_dhcp_v4_dns());
        dns_server.set_bind_ipv6(cfg.enable_ipv6_dns);

        let sni_proxy = Arc::new(SniProxy::new(
            Arc::clone(&matcher),
            Arc::clone(&shield),
            Arc::clone(&doh),
            Arc::clone(&strategies),
            443,
            80,
            cfg.enable_http_port_80,
        ));
        sni_proxy.attach_extensions(
            Arc::clone(&process_tracker),
            Arc::clone(&always_relay),
            Arc::clone(&hotspot_client_hits),
        );
        sni_proxy.update_settings(
            cfg.isp_preset,
            cfg.bypass_mode,
            cfg.enable_http_port_80,
            None,
            cfg.fallback_relay.clone(),
        );

        let pac_port = if cfg.hotspot_sharing.proxy_port >= 1024 {
            cfg.hotspot_sharing.proxy_port
        } else {
            8080
        };
        let connect_proxy = Arc::new(ConnectProxy::new(
            Arc::clone(&matcher),
            Arc::clone(&shield),
            Arc::clone(&doh),
            Arc::clone(&sni_proxy),
            pac_port,
        ));
        connect_proxy.attach_ad_blocker(Arc::clone(&ad_blocker));
        connect_proxy.set_operation_mode(cfg.operation_mode);
        connect_proxy.set_split_suffixes(&cfg.split_dns_suffixes);

        let discord_bridge = Arc::new(DiscordUpdateBridge::new(
            Arc::clone(&doh),
            cfg.discord_bridge_port,
        ));

        let initial_hs = win_net::detect_hotspot_adapter();
        Arc::new(Self {
            config: RwLock::new(cfg),
            matcher,
            always_relay,
            shield,
            process_tracker,
            hotspot_client_hits,
            doh,
            strategies,
            dns_server,
            sni_proxy,
            connect_proxy,
            discord_bridge,
            ad_blocker,
            virtual_lan,
            lan_owner: RwLock::new(None),
            lan_gate: tokio::sync::Mutex::new(()),
            daily_stats,
            running: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            want_auto_start: AtomicBool::new(false),
            gsb_paused: AtomicBool::new(false),
            gsb_generation: AtomicU64::new(0),
            gsb_status: RwLock::new(("Ağ kontrolü bekleniyor.".into(), None)),
            hs_refreshing: Arc::new(AtomicBool::new(false)),
            lifecycle_lock: tokio::sync::Mutex::new(()),
            diag_sem: Arc::new(tokio::sync::Semaphore::new(4)),
            last_dns_mutation: RwLock::new(None),
            hs_cache: Arc::new(RwLock::new((Instant::now(), initial_hs))),
            eduroam_network_sig: RwLock::new(None),
        })
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn set_want_auto_start(&self, want: bool) {
        self.want_auto_start.store(want, Ordering::Relaxed);
    }

    fn cached_hotspot_info_nonblocking(&self) -> HotspotInterfaceInfo {
        let (ts, info) = {
            let guard = self.hs_cache.read().unwrap_or_else(|e| e.into_inner());
            (guard.0, guard.1.clone())
        };
        if Instant::now().saturating_duration_since(ts) >= HOTSPOT_CACHE_TTL
            && !self.hs_refreshing.swap(true, Ordering::SeqCst)
        {
            let cache = Arc::clone(&self.hs_cache);
            let flag = Arc::clone(&self.hs_refreshing);
            tokio::task::spawn_blocking(move || {
                struct ResetFlag(Arc<AtomicBool>);
                impl Drop for ResetFlag {
                    fn drop(&mut self) {
                        self.0.store(false, Ordering::SeqCst);
                    }
                }
                let _reset = ResetFlag(flag);
                let fresh = win_net::detect_hotspot_adapter();
                *cache.write().unwrap_or_else(|e| e.into_inner()) = (Instant::now(), fresh);
            });
        }
        info
    }

    async fn refresh_hotspot_info_async(&self) -> HotspotInterfaceInfo {
        let fresh = tokio::task::spawn_blocking(win_net::detect_hotspot_adapter)
            .await
            .unwrap_or_else(|_| self.cached_hotspot_info_nonblocking());
        *self.hs_cache.write().unwrap_or_else(|e| e.into_inner()) = (Instant::now(), fresh.clone());
        fresh
    }

    pub async fn start(&self) -> Result<(), String> {
        let _guard = self.lifecycle_lock.lock().await;
        self.start_locked().await
    }

    pub async fn start_if_wanted(&self) -> Result<(), String> {
        let _guard = self.lifecycle_lock.lock().await;
        self.start_if_wanted_locked().await
    }

    async fn start_if_wanted_locked(&self) -> Result<(), String> {
        if !self.want_auto_start.load(Ordering::SeqCst) {
            return Err("Otomatik başlatma durduruldu.".into());
        }
        let (user_stopped, wait_for_profile) = {
            let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
            (
                cfg.user_stopped,
                cfg.gsb_auto_enabled && cfg.gsb_restore.is_none(),
            )
        };
        if user_stopped {
            self.want_auto_start.store(false, Ordering::SeqCst);
            return Err("Kullanıcı Sieve'i durdurdu; otomatik başlatma yapılmayacak.".into());
        }
        if wait_for_profile && matches!(Self::gsb_network().await, Network::Gsb(_)) {
            return Err("GSBWiFi giriş ve profil kontrolü bekleniyor.".into());
        }
        self.start_locked().await
    }

    pub async fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.want_auto_start.store(false, Ordering::SeqCst);
        let _guard = self.lifecycle_lock.lock().await;
        self.stop_inner().await;
    }

    pub async fn handle_session_change(&self) {
        let _guard = self.lifecycle_lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        if self.is_running() {
            if cfg.enable_connect_pac_proxy && cfg.configure_system_pac {
                let pac_url = format!("http://127.0.0.1:{}/sieve.pac", self.connect_proxy.port());
                let _ = tokio::task::spawn_blocking(move || win_net::apply_system_pac(&pac_url)).await;
            }
        } else if cfg.skip_system_dns && self.want_auto_start.load(Ordering::Relaxed) {
            // At early boot an interactive Windows profile may not yet be loaded.
            if let Err(e) = self.start_if_wanted_locked().await {
                log_line(format!("Oturum açılışında proxy başlatılamadı. {e}"));
            }
        } else {
            let _ = tokio::task::spawn_blocking(|| {
                if win_net::has_active_proxy_backup() {
                    win_net::restore_system_pac();
                }
            })
            .await;
        }
    }

    async fn start_locked(&self) -> Result<(), String> {
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Servis kapanıyor.".into());
        }
        if self.running.load(Ordering::Relaxed) {
            return Ok(());
        }

        let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        cfg.enforce_anticheat_policy();
        cfg.validate()?;
        // If Eduroam Gaming Mode was left on from a prior session on another network, disable it now.
        if cfg.eduroam_gaming_mode {
            let has_sig = self
                .eduroam_network_sig
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .is_some();
            if !has_sig {
                let ssid = tokio::task::spawn_blocking(gsb_auto::current_wifi_ssid)
                    .await
                    .ok()
                    .flatten();
                let on_eduroam = ssid
                    .as_deref()
                    .map(|s| s.to_ascii_lowercase().contains("eduroam"))
                    .unwrap_or(false);
                if !on_eduroam {
                    cfg.set_eduroam_gaming(false);
                    let save_cfg = cfg.clone();
                    let _ = tokio::task::spawn_blocking(move || save_cfg.save()).await;
                    *self.config.write().unwrap_or_else(|e| e.into_inner()) = cfg.clone();
                    log_line("Başlangıçta Eduroam ağı algılanmadı; Eduroam Oyun Modu otomatik kapatıldı.");
                }
            }
        }

        if !cfg.skip_system_dns {
            if !win_net::check_port_available(53, true) {
                return Err("UDP 53 portu başka bir program tarafından kullanılıyor.".into());
            }
            if !win_net::check_port_available(443, false) {
                return Err("TCP 443 portu başka bir program tarafından kullanılıyor.".into());
            }
        }

        self.ad_blocker.set_enabled(cfg.ad_block_enabled);
        self.matcher.update_from_config(&cfg);
        self.always_relay.update(cfg.all_always_relay_domains());
        self.shield.update_from_config(&cfg.exclusion_shield);
        self.process_tracker
            .set_builtin_anticheat_enabled(!cfg.eduroam_gaming_mode);
        self.process_tracker
            .update_excluded_apps(&cfg.exclusion_shield.excluded_apps);
        self.doh.gsb.store(cfg.isp_preset == IspPreset::GsbWifi, Ordering::Relaxed);
        self.doh.set_provider(cfg.doh_provider);
        self.doh.set_gsb_preference(cfg.gsb_dns_preference);
        self.doh.set_custom_url(&cfg.custom_dns_url);
        self.doh.set_dot_fallback(cfg.enable_dot_fallback);
        self.dns_server.set_encrypt_all_dns(cfg.encrypt_all_dns);
        self.dns_server
            .set_auto_detect_poisoning(cfg.auto_detect_dns_poisoning);
        self.dns_server.set_strip_quic_https(
            cfg.strip_quic_https_records
                || cfg.social_media_crisis_mode
                || cfg.isp_preset == IspPreset::GsbWifi,
        );
        self.dns_server
            .set_block_icloud_relay(cfg.hotspot_sharing.block_icloud_private_relay);
        self.dns_server.set_split_suffixes(&cfg.split_dns_suffixes);
        self.dns_server.set_bind_ipv6(cfg.enable_ipv6_dns);
        self.connect_proxy.set_operation_mode(cfg.operation_mode);
        self.connect_proxy.set_split_suffixes(&cfg.split_dns_suffixes);
        self.connect_proxy.set_port(cfg.hotspot_sharing.proxy_port);
        self.discord_bridge.set_port(cfg.discord_bridge_port);

        let hs = self.refresh_hotspot_info_async().await;
        let mut hotspot_subnet: Option<IpSubnet> = None;
        let mut hotspot_mask: Option<String> = None;
        let mut lan_mask: Option<String> = None;
        let mut share_subnets = Vec::new();
        let mut allow_udp_53 = false;

        if cfg.hotspot_sharing.enabled {
            if hs.active {
                if let Some(ip_str) = &hs.ip {
                    if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                        let sub = IpSubnet {
                            addr: ip,
                            prefix_len: hs.prefix_len,
                        };
                        share_subnets.push(sub);
                        hotspot_mask = win_net::ipv4_to_subnet_mask(IpAddr::V4(ip), hs.prefix_len);
                        if !cfg.skip_system_dns && cfg.hotspot_sharing.mode == HotspotMode::DnsAndProxy {
                            hotspot_subnet = Some(sub);
                            allow_udp_53 = true;
                        }
                    }
                }
            }
            if cfg.hotspot_sharing.allow_lan_sharing {
                if let Some(lan_str) = &hs.lan_ip {
                    if let Ok(ip) = lan_str.parse::<Ipv4Addr>() {
                        if !share_subnets.iter().any(|s| s.addr == ip) {
                            share_subnets.push(IpSubnet {
                                addr: ip,
                                prefix_len: hs.lan_prefix_len,
                            });
                        }
                        if hs.lan_prefix_len >= 16 {
                            lan_mask =
                                win_net::ipv4_to_subnet_mask(IpAddr::V4(ip), hs.lan_prefix_len);
                        } else {
                            log_line("UYARI: LAN alt ağı /16'dan geniş olduğu için Firewall LAN kuralı eklenmedi.");
                        }
                    }
                }
            }
        }

        // Start proxies BEFORE pointing DNS to Hotspot IP so we never send synthetic Hotspot IP if :443 bind failed!
        self.dns_server.set_synthetic_ipv4(Ipv4Addr::LOCALHOST);
        self.dns_server.set_hotspot_subnet(hotspot_subnet);
        self.sni_proxy.update_settings(
            cfg.isp_preset,
            cfg.bypass_mode,
            cfg.enable_http_port_80,
            hotspot_subnet,
            cfg.fallback_relay.clone(),
        );
        self.connect_proxy.set_share_subnets(share_subnets);

        if cfg.skip_system_dns {
            if let Err(e) = self.connect_proxy.start().await {
                return Err(format!("GSBWIFI Güvenli Mod PAC Proxy başlatılamadı: {}", e));
            }
            if cfg.configure_system_pac {
                let pac_url = format!("http://127.0.0.1:{}/sieve.pac", self.connect_proxy.port());
                let result = tokio::task::spawn_blocking(move || win_net::apply_system_pac(&pac_url))
                    .await.unwrap_or_else(|e| Err(e.to_string()));
                if let Err(e) = result {
                    self.connect_proxy.stop();
                    let _ = tokio::task::spawn_blocking(win_net::restore_system_pac).await;
                    return Err(format!("PAC başlatılamadı. {e}"));
                }
            }
        } else {
            let dhcp_servers = tokio::task::spawn_blocking(win_net::collect_dhcp_v4_dns)
                .await
                .unwrap_or_default();
            self.dns_server.set_dhcp_upstreams(&dhcp_servers);

            *self.last_dns_mutation.write().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            let enable_v6 = cfg.enable_ipv6_dns;
            let upstreams = tokio::task::spawn_blocking(move || {
                win_net::apply_local_dns(Ipv4Addr::LOCALHOST, enable_v6)
            })
            .await
            .map_err(|e| format!("DNS görevi hatası: {}", e))??;
            *self.last_dns_mutation.write().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            self.dns_server.set_upstreams(&upstreams);

            if let Err(e) = self.sni_proxy.start().await {
                *self.last_dns_mutation.write().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                let _ = tokio::task::spawn_blocking(win_net::restore_original_dns).await;
                return Err(format!("SNI Proxy başlatılamadı: {}", e));
            }

            if hotspot_subnet.is_some() && !self.sni_proxy.hotspot_https_bound() {
                // Fall back cleanly if Hotspot :443 couldn't bind
                self.dns_server.set_hotspot_subnet(None);
            }

            if let Err(e) = self.dns_server.start().await {
                self.sni_proxy.stop();
                *self.last_dns_mutation.write().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                let _ = tokio::task::spawn_blocking(win_net::restore_original_dns).await;
                return Err(format!("Yerel DNS başlatılamadı: {}", e));
            }

            if cfg.enable_connect_pac_proxy {
                if let Err(e) = self.connect_proxy.start().await {
                    let _ = self.stop_inner().await;
                    return Err(format!(
                        "CONNECT/PAC Proxy :{} başlatılamadı (ağ ayarları geri alındı): {}",
                        self.connect_proxy.port(),
                        e
                    ));
                } else if cfg.configure_system_pac {
                    let pac_url = format!("http://127.0.0.1:{}/sieve.pac", self.connect_proxy.port());
                    let pac_res = tokio::task::spawn_blocking(move || win_net::apply_system_pac(&pac_url))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                    if let Err(e) = pac_res {
                        let _ = self.stop_inner().await;
                        return Err(format!(
                            "Sistem PAC ayarı uygulanamadı (ağ ayarları geri alındı): {e}"
                        ));
                    }
                }
            }
        }

        if hotspot_mask.is_some() || lan_mask.is_some() {
            let proxy_port = self.connect_proxy.port();
            let hs_opt = hotspot_mask.clone();
            let lan_opt = lan_mask.clone();
            let hs_sni = allow_udp_53;
            let fw_res = tokio::task::spawn_blocking(move || {
                win_net::configure_firewall_rules(
                    hs_opt.as_deref(),
                    lan_opt.as_deref(),
                    proxy_port,
                    hs_sni,
                    allow_udp_53,
                )
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            if let Err(e) = fw_res {
                log_line(format!("Firewall kuralı eklenemedi: {}", e));
            } else {
                log_line(format!(
                    "Güvenlik duvarı kuralları güncellendi (hotspot={}, lan_private_only={})",
                    hotspot_mask.as_deref().unwrap_or("kapalı"),
                    lan_mask.as_deref().unwrap_or("kapalı")
                ));
            }
        }

        if cfg.discord_update_bridge {
            if let Err(e) = self.discord_bridge.start().await {
                log_line(format!("Discord Güncelleme Köprüsü başlatılamadı: {}", e));
            }
        }

        // Verify that all required listeners are genuinely active before reporting Running; roll back if not.
        let verified = if cfg.skip_system_dns {
            self.connect_proxy.is_running()
        } else {
            self.dns_server.is_running()
                && self.sni_proxy.is_running()
                && (!cfg.enable_connect_pac_proxy || self.connect_proxy.is_running())
        };
        if !verified {
            let _ = self.stop_inner().await;
            return Err(
                "Motor başlatma doğrulaması başarısız oldu (DNS/SNI/PAC dinleyicisi ayakta değil); ağ ayarları geri yüklendi."
                    .into(),
            );
        }

        // Only clear `user_stopped` AFTER start + verification have genuinely succeeded!
        if cfg.user_stopped {
            cfg.user_stopped = false;
            let save_cfg = cfg.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let _ = save_cfg.save();
                let _ = win_net::write_user_stopped_state(false);
            })
            .await;
            *self.config.write().unwrap_or_else(|e| e.into_inner()) = cfg.clone();
        } else {
            let _ = tokio::task::spawn_blocking(|| {
                let _ = win_net::write_user_stopped_state(false);
            })
            .await;
        }

        self.running.store(true, Ordering::SeqCst);
        let msg = if cfg.skip_system_dns {
            format!(
                "Sieve GSBWIFI Güvenli Mod aktif (Sistem DNS'e dokunulmadı · Yalnızca PAC/Proxy + Dahili DoH, bellek={:.1} MB)",
                win_net::current_process_memory_mb()
            )
        } else {
            format!(
                "Sieve aktif (mod={:?}, kural={}, bellek={:.1} MB)",
                cfg.operation_mode,
                self.matcher.rule_count(),
                win_net::current_process_memory_mb()
            )
        };
        log_line(&msg);
        let msg_ev = msg.clone();
        let _ = tokio::task::spawn_blocking(move || win_net::log_windows_event(false, &msg_ev)).await;
        Ok(())
    }

    async fn stop_inner(&self) -> StopOutcome {
        let was_running = self.running.swap(false, Ordering::SeqCst);
        {
            let _gate = self.lan_gate.lock().await;
            self.virtual_lan.stop().await;
            *self.lan_owner.write().unwrap_or_else(|e| e.into_inner()) = None;
        }
        self.discord_bridge.stop();
        self.connect_proxy.stop();
        self.sni_proxy.stop();
        self.dns_server.stop();
        let port = self.connect_proxy.port();
        *self.last_dns_mutation.write().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        let (pac_ok, dns_ok, fw_ok) = tokio::task::spawn_blocking(move || {
            let fw_ok = win_net::configure_firewall_rules(None, None, port, false, false).is_ok();
            let had_pac = win_net::has_active_proxy_backup();
            let had_dns = win_net::has_active_dns_backup();
            let pac_ok = win_net::restore_system_pac() || !had_pac;
            let dns_ok =
                win_net::restore_original_dns() || !had_dns || !win_net::has_active_dns_backup();
            if was_running {
                win_net::log_windows_event(
                    !(pac_ok && dns_ok && fw_ok),
                    if pac_ok && dns_ok && fw_ok {
                        "Sieve durduruldu ve sistem ayarları geri yüklendi."
                    } else {
                        "Sieve durduruldu ancak bazı sistem ayarları geri yüklenemedi; yedek saklandı."
                    },
                );
            }
            (pac_ok, dns_ok, fw_ok)
        })
        .await
        .unwrap_or((false, false, false));
        *self.last_dns_mutation.write().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        if was_running {
            log_line(if pac_ok && dns_ok && fw_ok {
                "Sieve durduruldu; sistem DNS, PAC ve Firewall ayarları geri yüklendi."
            } else {
                "Sieve durduruldu; bazı DNS/PAC/Firewall ayarları geri yüklenemedi, yedek saklandı."
            });
        }
        StopOutcome {
            dns_ok,
            pac_ok,
            firewall_ok: fw_ok,
        }
    }

    pub async fn full_stop(&self) -> StopReport {
        let _g = self.lifecycle_lock.lock().await;
        self.full_stop_locked().await
    }

    async fn full_stop_locked(&self) -> StopReport {
        self.pause_gsb();
        let outcome = self.stop_inner().await;

        let mut remaining_steps = Vec::new();
        if !outcome.dns_ok {
            remaining_steps.push("Sistem DNS ayarları geri yüklenemedi.".into());
        }
        if !outcome.pac_ok {
            remaining_steps.push("Sistem PAC/Proxy ayarları geri yüklenemedi.".into());
        }
        if !outcome.firewall_ok {
            remaining_steps.push("Güvenlik duvarı kuralları temizlenemedi.".into());
        }

        // Persist user_stopped = true so reboot, logon, crash recovery, or upgrade never auto-starts Sieve.
        let save_res = {
            let mut cfg = self.config.write().unwrap_or_else(|e| e.into_inner());
            cfg.user_stopped = true;
            cfg.clone()
        };
        let persisted = tokio::task::spawn_blocking(move || {
            let cfg_ok = save_res.save().is_ok();
            let reg_ok = win_net::write_user_stopped_state(true).is_ok();
            cfg_ok && reg_ok
        })
        .await
        .unwrap_or(false);
        if !persisted {
            remaining_steps.push("Kalıcı durdurma tercihi diske/kayıt defterine kaydedilemedi.".into());
        }

        // Briefly wait for sockets to finish dropping, then verify ports are free.
        let proxy_port = self.connect_proxy.port();
        let (skip_dns, http80) = {
            let c = self.config.read().unwrap_or_else(|e| e.into_inner());
            (c.skip_system_dns, c.enable_http_port_80)
        };
        let mut ports_free = false;
        for _ in 0..8 {
            let p_ok = tokio::task::spawn_blocking(move || {
                let proxy_ok = win_net::check_port_available(proxy_port, false);
                if skip_dns {
                    proxy_ok
                } else {
                    win_net::check_port_available(53, true)
                        && win_net::check_port_available(53, false)
                        && win_net::check_port_available(443, false)
                        && (!http80 || win_net::check_port_available(80, false))
                        && proxy_ok
                }
            })
            .await
            .unwrap_or(false);
            if p_ok {
                ports_free = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
        if !ports_free {
            remaining_steps.push(format!(
                "Portlar (53/443/{}) henüz tamamen boşalmadı.",
                proxy_port
            ));
        }

        StopReport {
            stopped: remaining_steps.is_empty(),
            dns_restored: outcome.dns_ok,
            pac_restored: outcome.pac_ok,
            firewall_cleared: outcome.firewall_ok,
            ports_free,
            remaining_steps,
            status: self.status(),
        }
    }

    pub async fn restart_if_running(&self) {
        let _guard = self.lifecycle_lock.lock().await;
        if self.is_running() && !self.shutting_down.load(Ordering::SeqCst) {
            self.stop_inner().await;
            tokio::time::sleep(Duration::from_millis(250)).await;
            if let Err(e) = self.start_locked().await {
                log_line(format!("Yeniden başlatma hatası: {}", e));
            }
        }
    }

    pub async fn handle_power_resume(&self) {
        self.doh.clear_cache();
        self.dns_server.clear_cache();
        self.connect_proxy.clear_direct_cache();
        let _ = self.refresh_hotspot_info_async().await;
        if self.is_running() {
            log_line("Uyku modundan dönüldü; ağ ve DNS yenileniyor...");
            self.restart_if_running().await;
        }
    }

    pub async fn update_config(&self, new_cfg: SieveConfig) -> Result<(), String> {
        self.update_config_authorized(new_cfg, true).await
    }

    async fn update_config_authorized(
        &self,
        mut new_cfg: SieveConfig,
        is_admin: bool,
    ) -> Result<(), String> {
        let _guard = self.lifecycle_lock.lock().await;
        let (old_cfg, toggled) = {
            let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
            if cfg.gsb_restore.is_some() != new_cfg.gsb_restore.is_some() {
                return Err("GSBWiFi profili değişti. Ayarları yenileyip tekrar deneyin.".into());
            }
            new_cfg.gsb_restore = cfg.gsb_restore.clone();
            crate::config::preserve_redacted_relay_secret(&cfg, &mut new_cfg);
            if new_cfg.custom_dns_url.trim().ends_with("/***") {
                return Err("Özel DNS adresi maskelenmiş. Adresin tamamını yeniden girin.".into());
            }
            new_cfg.eduroam_restore = cfg.eduroam_restore.clone();
            new_cfg.user_stopped = cfg.user_stopped;
            if new_cfg.eduroam_gaming_mode != cfg.eduroam_gaming_mode {
                let enabled = new_cfg.eduroam_gaming_mode;
                new_cfg.set_eduroam_gaming(enabled);
            }
            new_cfg.enforce_anticheat_policy();
            if !is_admin && SieveConfig::requires_admin_change(&cfg, &new_cfg) {
                return Err("ADMIN_REQUIRED: Bu güvenlik hassasiyetli ayar değişikliği (Özel DNS, Relay, Kalkan kapatma veya LAN paylaşımı) için Yönetici onayı gerekir.".into());
            }
            (cfg.clone(), cfg.gsb_auto_enabled != new_cfg.gsb_auto_enabled)
        };
        let result = self.update_config_locked(new_cfg).await;
        if result.is_ok() && toggled {
            self.gsb_generation.fetch_add(1, Ordering::SeqCst);
            self.gsb_paused.store(false, Ordering::SeqCst);
        }
        let _ = old_cfg;
        result
    }

    async fn update_config_locked(&self, new_cfg: SieveConfig) -> Result<(), String> {
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Servis kapanıyor.".into());
        }
        new_cfg.validate()?;
        let was_running = self.is_running();

        let (old_cfg, need_restart) = {
            let old = self.config.read().unwrap_or_else(|e| e.into_inner());
            let restart = old.enable_ipv6_dns != new_cfg.enable_ipv6_dns
                || old.enable_http_port_80 != new_cfg.enable_http_port_80
                || old.enable_connect_pac_proxy != new_cfg.enable_connect_pac_proxy
                || old.configure_system_pac != new_cfg.configure_system_pac
                || old.skip_system_dns != new_cfg.skip_system_dns
                || old.operation_mode != new_cfg.operation_mode
                || old.hotspot_sharing.enabled != new_cfg.hotspot_sharing.enabled
                || old.hotspot_sharing.mode != new_cfg.hotspot_sharing.mode
                || old.hotspot_sharing.allow_lan_sharing != new_cfg.hotspot_sharing.allow_lan_sharing
                || old.hotspot_sharing.proxy_port != new_cfg.hotspot_sharing.proxy_port
                || old.discord_update_bridge != new_cfg.discord_update_bridge
                || old.discord_bridge_port != new_cfg.discord_bridge_port;
            (old.clone(), restart)
        };

        let cfg_save = new_cfg.clone();
        tokio::task::spawn_blocking(move || cfg_save.save())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;

        self.apply_config_in_memory(&new_cfg, was_running).await;

        let notify_pac = !need_restart && was_running && new_cfg.configure_system_pac;
        *self.config.write().unwrap_or_else(|e| e.into_inner()) = new_cfg;

        if need_restart && was_running && !self.shutting_down.load(Ordering::SeqCst) {
            self.stop_inner().await;
            tokio::time::sleep(Duration::from_millis(250)).await;
            if let Err(err) = self.start_locked().await {
                // Roll back broken config on disk & memory and restart with previous working config
                let rollback_save = old_cfg.clone();
                let _ = tokio::task::spawn_blocking(move || rollback_save.save()).await;
                self.apply_config_in_memory(&old_cfg, false).await;
                *self.config.write().unwrap_or_else(|e| e.into_inner()) = old_cfg;
                let _ = self.start_locked().await;
                return Err(format!("{err} Önceki ayarlara dönüldü."));
            }
        } else if notify_pac {
            let _ = tokio::task::spawn_blocking(win_net::notify_internet_settings_changed).await;
        }
        Ok(())
    }

    async fn apply_config_in_memory(&self, new_cfg: &SieveConfig, was_running: bool) {
        self.ad_blocker.set_enabled(new_cfg.ad_block_enabled);
        self.ad_blocker.set_custom_rules(
            new_cfg.adblock_whitelist.clone(),
            new_cfg.adblock_custom_block.clone(),
        );
        self.matcher.update_from_config(new_cfg);
        self.always_relay.update(new_cfg.all_always_relay_domains());
        self.shield.update_from_config(&new_cfg.exclusion_shield);
        self.process_tracker
            .set_builtin_anticheat_enabled(!new_cfg.eduroam_gaming_mode);
        self.process_tracker
            .update_excluded_apps(&new_cfg.exclusion_shield.excluded_apps);
        self.doh.gsb.store(new_cfg.isp_preset == IspPreset::GsbWifi, Ordering::Relaxed);
        self.doh.set_provider(new_cfg.doh_provider);
        self.doh.set_gsb_preference(new_cfg.gsb_dns_preference);
        self.doh.set_custom_url(&new_cfg.custom_dns_url);
        self.doh.set_dot_fallback(new_cfg.enable_dot_fallback);
        self.dns_server.set_encrypt_all_dns(new_cfg.encrypt_all_dns);
        self.dns_server
            .set_auto_detect_poisoning(new_cfg.auto_detect_dns_poisoning);
        self.dns_server.set_strip_quic_https(
            new_cfg.strip_quic_https_records
                || new_cfg.social_media_crisis_mode
                || new_cfg.isp_preset == IspPreset::GsbWifi,
        );
        self.dns_server
            .set_block_icloud_relay(new_cfg.hotspot_sharing.block_icloud_private_relay);
        self.dns_server.set_split_suffixes(&new_cfg.split_dns_suffixes);
        self.connect_proxy.set_operation_mode(new_cfg.operation_mode);
        self.connect_proxy.set_split_suffixes(&new_cfg.split_dns_suffixes);
        if !was_running {
            self.connect_proxy.set_port(new_cfg.hotspot_sharing.proxy_port);
        }
        self.dns_server.clear_cache();
        self.connect_proxy.clear_direct_cache();
        self.sni_proxy.clear_blackhole_cache();
        if !new_cfg.skip_system_dns {
            let _ = tokio::task::spawn_blocking(win_net::flush_dns_cache).await;
        }

        let hotspot_subnet = if new_cfg.hotspot_sharing.enabled
            && new_cfg.hotspot_sharing.mode == HotspotMode::DnsAndProxy
        {
            let hs = self.refresh_hotspot_info_async().await;
            hs.ip.and_then(|s| s.parse::<Ipv4Addr>().ok()).map(|ip| IpSubnet {
                addr: ip,
                prefix_len: hs.prefix_len,
            })
        } else {
            None
        };
        self.sni_proxy.update_settings(
            new_cfg.isp_preset,
            new_cfg.bypass_mode,
            new_cfg.enable_http_port_80,
            hotspot_subnet,
            new_cfg.fallback_relay.clone(),
        );
    }

    async fn set_gsb_wifi(&self, enabled: bool) -> Result<serde_json::Value, String> {
        let generation = self.gsb_generation.fetch_add(1, Ordering::SeqCst) + 1;
        // Probe before taking the lifecycle lock so Stop stays responsive.
        let measurement = if enabled {
            let (portal, detail) = diagnostics::portal_state().await;
            match portal {
                diagnostics::PortalState::Online => (),
                diagnostics::PortalState::Login => return Ok(serde_json::json!({ "portal": true })),
                diagnostics::PortalState::Unknown => return Err(detail),
            }
            Some(crate::gsb::choose_dns(&self.doh).await?)
        } else {
            None
        };
        let _guard = self.lifecycle_lock.lock().await;
        if generation != self.gsb_generation.load(Ordering::SeqCst) {
            return Err("Profil işlemi iptal edildi.".into());
        }
        let result = self.apply_gsb_locked(measurement).await?;
        self.gsb_paused.store(false, Ordering::SeqCst);
        self.gsb_status.write().unwrap_or_else(|e| e.into_inner()).1 = None;
        Ok(result)
    }

    async fn apply_gsb_locked(&self, measurement: Option<(crate::gsb::DnsChoice, u64)>) -> Result<serde_json::Value, String> {
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err("Servis kapanıyor.".into());
        }
        let old = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        let running = self.is_running();
        let mut cfg = old.clone();
        let run_after = if let Some((choice, _)) = measurement {
            cfg.enable_gsb(choice.provider, running);
            cfg.gsb_dns_preference = Some(choice);
            true
        } else {
            cfg.gsb_auto_enabled = false;
            cfg.restore_gsb()? && running
        };
        cfg.validate()?;
        let apply = async {
            if !run_after && running {
                self.stop_inner().await;
            }
            self.update_config_locked(cfg).await?;
            if run_after {
                self.start_locked().await?;
            }
            Ok::<_, String>(())
        }.await;
        if let Err(reason) = apply {
            let rollback = async {
                self.update_config_locked(old).await?;
                if running { self.start_locked().await?; }
                Ok::<_, String>(())
            }.await;
            return Err(match rollback {
                Ok(()) => format!("{reason} Önceki ayarlara dönüldü."),
                Err(e) => format!("{reason} Geri yükleme de başarısız oldu. {e}"),
            });
        }
        self.set_want_auto_start(run_after);
        Ok(serde_json::json!({
            "running": self.is_running(),
            "dns_ms": measurement.map(|(_, ms)| ms),
            "provider": measurement.map(|(p, _)| p.label()),
        }))
    }

    pub fn status(&self) -> EngineStatus {
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        let (auto_status, dns_ms) = self.gsb_status.read().unwrap_or_else(|e| e.into_inner()).clone();
        let hs = self.cached_hotspot_info_nonblocking();
        let port = self.connect_proxy.port();
        let hotspot_pac_url = hs
            .ip
            .as_ref()
            .map(|ip| format!("http://{}:{}/sieve.pac", ip, port));
        let hotspot_setup_url = hs
            .ip
            .as_ref()
            .map(|ip| format!("http://{}:{}/setup", ip, port));

        let metrics = self.sni_proxy.metrics();
        let ad_block_count = self.ad_blocker.blocked_count();
        self.daily_stats
            .record_totals(metrics.total_bypassed, ad_block_count);

        EngineStatus {
            running: self.is_running(),
            gsb_auto_enabled: cfg.gsb_auto_enabled,
            gsb_installed: cfg.gsb_restore.is_some(),
            gsb_auto_status: if !cfg.gsb_auto_enabled { "Kapalı".into() }
                else if self.gsb_paused.load(Ordering::SeqCst) { "Kullanıcı tarafından durduruldu.".into() }
                else { auto_status },
            gsb_auto_dns_ms: dns_ms,
            operation_mode: cfg.operation_mode,
            social_media_crisis_mode: cfg.social_media_crisis_mode,
            eduroam_gaming_mode: cfg.eduroam_gaming_mode,
            isp_preset: cfg.isp_preset,
            skip_system_dns: cfg.skip_system_dns,
            doh_fail_open: self.dns_server.is_doh_fail_open(),
            active_rules: self.matcher.rule_count(),
            session_auto_domains: self.matcher.session_auto_count(),
            pac_url: format!("http://127.0.0.1:{}/sieve.pac", port),
            hotspot_active: hs.active,
            hotspot_sharing_enabled: cfg.hotspot_sharing.enabled,
            hotspot_ip: hs.ip,
            hotspot_setup_url,
            hotspot_pac_url,
            hotspot_clients: hs.client_count,
            metrics,
            service_memory_mb: win_net::current_process_memory_mb(),
            doh_provider: cfg.gsb_dns_preference
                .filter(|choice| cfg.isp_preset == IspPreset::GsbWifi && choice.provider == cfg.doh_provider)
                .map(|choice| choice.label())
                .unwrap_or_else(|| cfg.doh_provider.label().to_string()),
            discord_bridge_running: self.discord_bridge.is_running(),
            discord_bridge_port: self.discord_bridge.port(),
            ad_block_enabled: self.ad_blocker.is_enabled(),
            ad_block_count,
            ad_block_rules: self.ad_blocker.rule_count(),
            ui_language: cfg.ui_prefs.language.clone(),
            version: format!("v{} (Derleme {})", env!("CARGO_PKG_VERSION"), crate::BUILD.trim()),
        }
    }

    async fn check_site(&self, domain: &str) -> DiagnoseResult {
        if self.is_running() && self.connect_proxy.is_running()
            && self.sni_proxy.isp_preset() == IspPreset::GsbWifi
            && crate::config::normalize_test_host(domain).is_some_and(|host| !self.shield.is_excluded(&host))
        {
            return crate::gsb::check_site(domain, Some(self.connect_proxy.port())).await;
        }
        self.sni_proxy.test_domain(domain).await
    }

    pub async fn handle_ipc(
        &self,
        req: IpcRequest,
        is_admin: bool,
        client_sid: Option<String>,
    ) -> IpcResponse {
        match req {
            IpcRequest::GetStatus => to_resp(self.status()),
            IpcRequest::StartEngine => {
                let _guard = self.lifecycle_lock.lock().await;
                self.gsb_paused.store(false, Ordering::SeqCst);
                self.want_auto_start.store(true, Ordering::Relaxed);
                match self.start_locked().await {
                    Ok(()) => to_resp(self.status()),
                    Err(e) => IpcResponse::err(e),
                }
            }
            IpcRequest::StopEngine => {
                let _g = self.lifecycle_lock.lock().await;
                let rep = self.full_stop_locked().await;
                if rep.stopped {
                    to_resp(rep.status)
                } else {
                    IpcResponse::err(format!(
                        "Durdurma tamamlanamadı: {}",
                        rep.remaining_steps.join(" ")
                    ))
                }
            }
            IpcRequest::FullStop => {
                let _g = self.lifecycle_lock.lock().await;
                to_resp(self.full_stop_locked().await)
            }
            IpcRequest::GetConfig => {
                let cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                if is_admin {
                    to_resp(cfg)
                } else {
                    to_resp(cfg.redacted_clone())
                }
            }
            IpcRequest::UpdateConfig { config } => {
                match self.update_config_authorized(config, is_admin).await {
                    Ok(()) => to_resp(self.status()),
                    Err(e) => IpcResponse::err(e),
                }
            }
            IpcRequest::ExportConfig => {
                let cfg = self
                    .config
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .redacted_clone();
                match serde_json::to_string_pretty(&cfg) {
                    Ok(json) => to_resp(serde_json::json!({ "json": json })),
                    Err(e) => IpcResponse::err(e.to_string()),
                }
            }
            IpcRequest::ImportConfig { json } => match serde_json::from_str::<SieveConfig>(&json) {
                Ok(cfg) => match self.update_config_authorized(cfg, is_admin).await {
                    Ok(()) => to_resp(self.status()),
                    Err(e) => IpcResponse::err(e),
                },
                Err(e) => IpcResponse::err(format!("Geçersiz ayar JSON'u: {}", e)),
            },
            IpcRequest::TestDomain { domain } => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Çok fazla eşzamanlı teşhis isteği sürüyor.");
                };
                let r = self.check_site(&domain).await;
                to_resp(r)
            }
            IpcRequest::ResetStrategy { domain } => {
                let removed = self.strategies.remove(&domain);
                log_line(format!("Strateji sıfırlandı: {}", crate::sni_proxy::sanitize_log_host(&domain)));
                to_resp(serde_json::json!({ "removed": removed }))
            }
            IpcRequest::ResetAllStrategies => {
                self.strategies.clear();
                self.matcher.clear_session_domains();
                self.connect_proxy.clear_direct_cache();
                log_line("Tüm öğrenilmiş stratejiler sıfırlandı.");
                to_resp(serde_json::json!({ "cleared": true }))
            }
            IpcRequest::RunHealthScan => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir sağlık taraması zaten çalışıyor.");
                };
                let res: HealthScanResult = diagnostics::run_health_scan(&self.doh).await;
                to_resp(res)
            }
            IpcRequest::PingDoh => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir ölçüm zaten sürüyor.");
                };
                let pings: Vec<DohPingResult> = self.doh.ping_all_providers().await;
                to_resp(pings)
            }
            IpcRequest::BenchmarkDns => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir DNS hız testi zaten sürüyor.");
                };
                let res = diagnostics::run_dns_benchmark().await;
                to_resp(res)
            }
            IpcRequest::RunDnsLeakTest { extended } => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir DNS sızıntı testi zaten sürüyor.");
                };
                let res = diagnostics::run_dns_leak_test(extended).await;
                to_resp(res)
            }
            IpcRequest::AuditWifiSecurity => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir Wi-Fi güvenlik denetimi zaten sürüyor.");
                };
                let ssid = tokio::task::spawn_blocking(crate::gsb_auto::current_wifi_ssid)
                    .await
                    .ok()
                    .flatten();
                let res = diagnostics::run_wifi_security_audit(&self.doh, Vec::new(), ssid).await;
                to_resp(res)
            }
            IpcRequest::GetDailyStats => {
                let metrics = self.sni_proxy.metrics();
                self.daily_stats
                    .record_totals(metrics.total_bypassed, self.ad_blocker.blocked_count());
                to_resp(self.daily_stats.last_7_days())
            }
            IpcRequest::ScanMissingCdns { window_secs } => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir tarama zaten sürüyor.");
                };
                let list: Vec<CdnCandidateResult> = diagnostics::scan_missing_cdns(
                    &self.dns_server,
                    &self.sni_proxy,
                    &self.doh,
                    window_secs,
                )
                .await;
                to_resp(list)
            }
            IpcRequest::GetLogs { since_seq } => to_resp(LogBus::global().snapshot_since(since_seq)),
            IpcRequest::ClearLogs => {
                LogBus::global().clear();
                to_resp(serde_json::json!({ "cleared": true }))
            }
            IpcRequest::FlushDns => {
                self.doh.clear_cache();
                self.dns_server.clear_cache();
                self.connect_proxy.clear_direct_cache();
                let _ = tokio::task::spawn_blocking(win_net::flush_dns_cache).await;
                log_line("DNS, DoH ve PAC önbelleği temizlendi.");
                to_resp(serde_json::json!({ "flushed": true }))
            }
            IpcRequest::EmergencyRestore => {
                let _g = self.lifecycle_lock.lock().await;
                self.pause_gsb();
                self.stop_inner().await;
                let restored = tokio::task::spawn_blocking(|| {
                    win_net::force_restore_pac();
                    win_net::force_restore_dns()
                })
                .await
                .unwrap_or(false);
                to_resp(serde_json::json!({ "restored": restored }))
            }
            IpcRequest::GetHotspotStatus => {
                let mut hs: HotspotInterfaceInfo = self.refresh_hotspot_info_async().await;
                let hits = self
                    .hotspot_client_hits
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                for cli in &mut hs.clients {
                    cli.requests = hits.get(&cli.ip).copied().unwrap_or(0);
                }
                to_resp(hs)
            }
            IpcRequest::ToggleHotspot {
                enabled,
                mode,
                allow_lan,
            } => {
                let _guard = self.lifecycle_lock.lock().await;
                let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                if allow_lan && !cfg.hotspot_sharing.allow_lan_sharing && !is_admin {
                    return IpcResponse::err("ADMIN_REQUIRED: LAN paylaşımını açmak için Yönetici onayı gerekir.");
                }
                cfg.hotspot_sharing.enabled = enabled;
                cfg.hotspot_sharing.mode = mode;
                cfg.hotspot_sharing.allow_lan_sharing = allow_lan;
                match self.update_config_locked(cfg).await {
                    Ok(()) => to_resp(self.status()),
                    Err(e) => IpcResponse::err(e),
                }
            }
            IpcRequest::GetAdapters => {
                let adapters = tokio::task::spawn_blocking(win_net::scan_adapters)
                    .await
                    .unwrap_or_default();
                to_resp(adapters)
            }
            IpcRequest::ScanConflicts => {
                let conflicts = tokio::task::spawn_blocking(win_net::detect_conflicts)
                    .await
                    .unwrap_or_default();
                to_resp(conflicts)
            }
            IpcRequest::GetExclusionShield => to_resp(self.shield.snapshot()),
            IpcRequest::GetStrategies => to_resp(self.strategies.snapshot()),
            IpcRequest::GetDiagnosticBundle => {
                let st = self.status();
                let (adapters, conflicts) = tokio::task::spawn_blocking(|| {
                    (win_net::scan_adapters(), win_net::detect_conflicts())
                })
                .await
                .unwrap_or_default();
                let text = format_diagnostic_bundle(&st, adapters, conflicts);
                to_resp(serde_json::json!({ "text": text }))
            }
            IpcRequest::GetAppTraffic => to_resp(self.process_tracker.snapshot_events()),
            IpcRequest::ClearAppTraffic => {
                self.process_tracker.clear_events();
                to_resp(serde_json::json!({ "cleared": true }))
            }
            IpcRequest::SetGsbWifi { enabled } => match self.set_gsb_wifi(enabled).await {
                Ok(data) => IpcResponse::ok(data),
                Err(e) => IpcResponse::err(e),
            },
            IpcRequest::RunGsbWifiProbe => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir teşhis testi zaten sürüyor.");
                };
                let res: GsbWifiProbeResult = diagnostics::run_gsbwifi_probe(&self.doh).await;
                to_resp(res)
            }
            IpcRequest::DetectLocalRelays => {
                to_resp(diagnostics::detect_local_relays().await)
            }
            IpcRequest::BatchTestDomains { domains } => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir toplu test zaten sürüyor.");
                };
                let res = futures_util::future::join_all(
                    domains.iter().take(8).map(|domain| self.check_site(domain))
                ).await;
                to_resp(res)
            }
            IpcRequest::ToggleSocialCrisisMode { enabled } => {
                let _guard = self.lifecycle_lock.lock().await;
                let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                cfg.social_media_crisis_mode = enabled;
                if let Some(p) = cfg.profiles.iter_mut().find(|p| p.id == "tr_social_crisis") {
                    p.enabled = enabled;
                }
                match self.update_config_locked(cfg).await {
                    Ok(()) => {
                        crate::diag_archive::record_event(
                            "CRISIS_MODE",
                            &format!("enabled={}", enabled),
                        );
                        log_line(if enabled {
                            "Sosyal Medya Kriz Modu AÇILDI (Instagram, YouTube, WhatsApp, Ekşi, X, TikTok, Telegram)."
                        } else {
                            "Sosyal Medya Kriz Modu kapatıldı."
                        });
                        to_resp(self.status())
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }
            IpcRequest::ToggleEduroamGamingMode { enabled } => {
                let _guard = self.lifecycle_lock.lock().await;
                let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                cfg.set_eduroam_gaming(enabled);
                match self.update_config_locked(cfg).await {
                    Ok(()) => {
                        if enabled {
                            let sig = Self::capture_network_signature().await;
                            *self
                                .eduroam_network_sig
                                .write()
                                .unwrap_or_else(|e| e.into_inner()) = Some(sig);
                        } else {
                            *self
                                .eduroam_network_sig
                                .write()
                                .unwrap_or_else(|e| e.into_inner()) = None;
                        }
                        crate::diag_archive::record_event(
                            "EDUROAM_GAME",
                            &format!("enabled={}", enabled),
                        );
                        log_line(if enabled {
                            "Eduroam / Kampüs Oyun Modu AÇILDI (ağ değişince otomatik kapanacak)."
                        } else {
                            "Eduroam / Kampüs Oyun Modu kapatıldı; oyun/anti-cheat koruması tekrar aktif."
                        });
                        to_resp(self.status())
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }
            IpcRequest::MarkDiagIssue { note } => {
                let marker = crate::diag_archive::mark_issue(&note);
                log_line(format!("Sorun işaretlendi: {}", marker.note));
                to_resp(marker)
            }
            IpcRequest::ExportDiagArchive => {
                let cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                let st = self.status();
                let hdr = format!(
                    "running={} mode={:?} isp={:?} bypass_total={} ads={} mem_mb={:.1}",
                    st.running,
                    st.operation_mode,
                    st.isp_preset,
                    st.metrics.total_bypassed,
                    st.ad_block_count,
                    st.service_memory_mb
                );
                match crate::diag_archive::export_archive_file(&cfg, &hdr) {
                    Ok(rep) => {
                        log_line(format!("Gizlilik korumalı tanı arşivi kaydedildi: {}", rep.filename));
                        to_resp(rep)
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }
            IpcRequest::RunDiscordDiag => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir teşhis testi zaten sürüyor.");
                };
                let res: DiscordDiagResult = diagnostics::run_discord_diagnostics(&self.doh).await;
                to_resp(res)
            }
            IpcRequest::TestRelay { url } => {
                let Ok(_permit) = Arc::clone(&self.diag_sem).try_acquire_owned() else {
                    return IpcResponse::err("Başka bir tünel testi zaten sürüyor.");
                };
                let effective_url = {
                    let trimmed = url.trim();
                    let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(ref existing) = cfg.fallback_relay {
                        if (trimmed.contains(":***@") || trimmed.starts_with("vless://***@"))
                            && crate::config::redact_relay_credentials(&existing.url) == trimmed
                        {
                            existing.url.clone()
                        } else {
                            trimmed.to_string()
                        }
                    } else {
                        trimmed.to_string()
                    }
                };
                let res = crate::upstream_tunnel::test_relay_connection(
                    &effective_url,
                    &self.doh,
                    self.connect_proxy.port(),
                )
                .await;
                to_resp(res)
            }
            IpcRequest::ToggleDiscordBridge { enabled } => {
                let _guard = self.lifecycle_lock.lock().await;
                let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                cfg.discord_update_bridge = enabled;
                let port = cfg.discord_bridge_port;
                let save_cfg = cfg.clone();
                if let Err(e) = tokio::task::spawn_blocking(move || save_cfg.save())
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| e.to_string()))
                {
                    return IpcResponse::err(e);
                }
                *self.config.write().unwrap_or_else(|e| e.into_inner()) = cfg;
                self.discord_bridge.set_port(port);
                if enabled {
                    if let Err(e) = self.discord_bridge.start().await {
                        return IpcResponse::err(format!(
                            "Discord Güncelleme Köprüsü başlatılamadı: {}",
                            e
                        ));
                    }
                } else {
                    self.discord_bridge.stop();
                    log_line("Discord Güncelleme Köprüsü durduruldu.");
                }
                to_resp(self.status())
            }
            IpcRequest::ToggleAdBlock { enabled } => {
                let _guard = self.lifecycle_lock.lock().await;
                let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                cfg.ad_block_enabled = enabled;
                let save_cfg = cfg.clone();
                if let Err(e) = tokio::task::spawn_blocking(move || save_cfg.save())
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| e.to_string()))
                {
                    return IpcResponse::err(e);
                }
                *self.config.write().unwrap_or_else(|e| e.into_inner()) = cfg;
                self.ad_blocker.set_enabled(enabled);
                self.dns_server.clear_cache();
                self.connect_proxy.clear_direct_cache();
                let _ = tokio::task::spawn_blocking(win_net::flush_dns_cache).await;
                log_line(if enabled {
                    "Reklam Engelleyici AÇILDI (Bu PC + Hotspot'a bağlanan tüm cihazlarda aktif)."
                } else {
                    "Reklam Engelleyici kapatıldı."
                });
                to_resp(self.status())
            }
            IpcRequest::GetVirtualLanStatus => {
                // While a room is changing, its status and owner may not match: hide the key then.
                let gate = self.lan_gate.try_lock();
                let mut st = self.virtual_lan.status();
                // The invite code is the room key: only its owner (or an admin) may read it.
                let owner = self.lan_owner.read().unwrap_or_else(|e| e.into_inner());
                if !is_admin && (gate.is_err() || client_sid.is_none() || *owner != client_sid) {
                    st.invite_code = None;
                    st.public_ip = None;
                }
                drop(owner);
                to_resp(st)
            }
            IpcRequest::StartVirtualLanHost {
                room_name,
                game_port,
                proto,
                tunnel_port,
            } => {
                let _gate = self.lan_gate.lock().await;
                if self.lan_owned_by_other(&client_sid, is_admin) {
                    return IpcResponse::err(LAN_OWNED_BY_OTHER);
                }
                let result = self
                    .virtual_lan
                    .start_host(room_name, game_port, proto, tunnel_port)
                    .await;
                self.finish_lan_change(result, client_sid)
            }
            IpcRequest::JoinVirtualLan {
                invite_code,
                local_port,
            } => {
                let _gate = self.lan_gate.lock().await;
                if self.lan_owned_by_other(&client_sid, is_admin) {
                    return IpcResponse::err(LAN_OWNED_BY_OTHER);
                }
                let result = self.virtual_lan.join_room(&invite_code, local_port).await;
                self.finish_lan_change(result, client_sid)
            }
            IpcRequest::StopVirtualLan => {
                let _gate = self.lan_gate.lock().await;
                if self.lan_owned_by_other(&client_sid, is_admin) {
                    return IpcResponse::err(LAN_OWNED_BY_OTHER);
                }
                self.virtual_lan.stop().await;
                *self.lan_owner.write().unwrap_or_else(|e| e.into_inner()) = None;
                to_resp(self.virtual_lan.status())
            }
        }
    }

    /// True while someone else's room is open. A room that is gone has no owner to protect.
    /// A caller we cannot identify may not own a room at all.
    fn lan_owned_by_other(&self, client_sid: &Option<String>, is_admin: bool) -> bool {
        if is_admin {
            return false;
        }
        if client_sid.is_none() {
            return true;
        }
        let owner = self.lan_owner.read().unwrap_or_else(|e| e.into_inner());
        self.virtual_lan.status().mode != "idle" && *owner != *client_sid
    }

    fn finish_lan_change(
        &self,
        result: Result<crate::virtual_lan::VirtualLanStatus, String>,
        client_sid: Option<String>,
    ) -> IpcResponse {
        match result {
            Ok(st) => {
                *self.lan_owner.write().unwrap_or_else(|e| e.into_inner()) = client_sid;
                to_resp(st)
            }
            Err(e) => IpcResponse::err(e),
        }
    }

    fn pause_gsb(&self) {
        self.want_auto_start.store(false, Ordering::SeqCst);
        self.gsb_paused.store(true, Ordering::SeqCst);
        self.gsb_generation.fetch_add(1, Ordering::SeqCst);
    }

    async fn gsb_network() -> Network {
        tokio::task::spawn_blocking(gsb_auto::current_network).await.unwrap_or(Network::Unknown)
    }

    fn gsb_auto_ready(&self) -> bool {
        let cfg = self.config.read().unwrap_or_else(|e| e.into_inner());
        cfg.gsb_auto_enabled
            && !cfg.user_stopped
            && cfg.gsb_restore.is_none()
            && !self.gsb_paused.load(Ordering::SeqCst)
            && !self.shutting_down.load(Ordering::SeqCst)
    }

    fn set_gsb_status(&self, message: &str) {
        self.gsb_status.write().unwrap_or_else(|e| e.into_inner()).0 = message.into();
    }

    async fn auto_apply_gsb(&self, network: Network, generation: u64) {
        use diagnostics::PortalState;
        match diagnostics::portal_state().await.0 {
            PortalState::Login => {
                self.set_gsb_status("GSBWiFi girişi bekleniyor.");
                return;
            }
            PortalState::Unknown => {
                self.set_gsb_status("İnternet bağlantısı henüz doğrulanamadı.");
                return;
            }
            PortalState::Online => (),
        }
        let Ok(measurement) = crate::gsb::choose_dns(&self.doh).await else {
            self.set_gsb_status("Kararlı şifreli DNS bekleniyor.");
            return;
        };
        let _guard = self.lifecycle_lock.lock().await;
        if self.gsb_generation.load(Ordering::SeqCst) != generation
            || !self.gsb_auto_ready() || Self::gsb_network().await != network {
            return;
        }
        match self.apply_gsb_locked(Some(measurement)).await {
            Ok(_) => {
                *self.gsb_status.write().unwrap_or_else(|e| e.into_inner()) =
                    ("GSBWiFi profili etkinleştirildi.".into(), Some(measurement.1));
            }
            Err(e) => self.set_gsb_status(&format!("GSBWiFi profili uygulanamadı. {e}")),
        }
    }

    fn spawn_gsb_monitor(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut budget = gsb_auto::AttemptBudget::default();
            loop {
                let Some(engine) = weak.upgrade() else { break };
                if engine.shutting_down.load(Ordering::SeqCst) { break; }
                let generation = engine.gsb_generation.load(Ordering::SeqCst);
                if engine.gsb_auto_ready() {
                    let network = Self::gsb_network().await;
                    match network {
                        Network::Gsb(index) => {
                            if budget.take(index, generation) {
                                engine.auto_apply_gsb(network, generation).await;
                            } else {
                                engine.set_gsb_status("Deneme süresi doldu. Giriş yaptıktan sonra otomatik geçişi kapatıp açın.");
                            }
                        }
                        Network::Other => {
                            budget = Default::default();
                            engine.set_gsb_status("GSBWIFI bağlantısı bekleniyor.");
                        }
                        Network::Unknown => engine.set_gsb_status("Ağ veya Wi-Fi adı doğrulanamadı."),
                    }
                } else {
                    budget = Default::default();
                    if engine.config.read().unwrap_or_else(|e| e.into_inner()).gsb_restore.is_some() {
                        engine.set_gsb_status("GSBWiFi profili kurulu.");
                    }
                }
                drop(engine);
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        });
    }

    async fn capture_network_signature() -> (Option<String>, Vec<String>) {
        tokio::task::spawn_blocking(|| {
            let ssid = gsb_auto::current_wifi_ssid();
            let mut adapters: Vec<String> = win_net::scan_adapters()
                .physical_adapters
                .into_iter()
                .map(|a| format!("{}={}", a.id, a.ipv4_address.unwrap_or_default()))
                .collect();
            adapters.sort();
            (ssid, adapters)
        })
        .await
        .unwrap_or((None, Vec::new()))
    }

    async fn auto_disable_eduroam_if_network_changed(&self) {
        let eduroam_on = self
            .config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .eduroam_gaming_mode;
        if !eduroam_on {
            return;
        }
        let now_sig = Self::capture_network_signature().await;
        let prev_sig = self
            .eduroam_network_sig
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let changed = match prev_sig {
            Some(prev) => prev.0 != now_sig.0 || (!now_sig.1.is_empty() && prev.1 != now_sig.1),
            None => {
                // If Eduroam was restored from config without a recorded signature, disable if not on an eduroam SSID.
                !now_sig
                    .0
                    .as_deref()
                    .map(|s| s.to_ascii_lowercase().contains("eduroam"))
                    .unwrap_or(false)
            }
        };
        if !changed {
            return;
        }
        let _guard = self.lifecycle_lock.lock().await;
        let mut cfg = self.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        if !cfg.eduroam_gaming_mode {
            return;
        }
        cfg.set_eduroam_gaming(false);
        if self.update_config_locked(cfg).await.is_ok() {
            *self
                .eduroam_network_sig
                .write()
                .unwrap_or_else(|e| e.into_inner()) = None;
            log_line("Ağ değişikliği algılandı; Eduroam Oyun Modu otomatik kapatıldı ve oyun/anti-cheat koruması geri açıldı.");
        }
    }

    pub fn spawn_network_watcher(self: &Arc<Self>) -> Option<NetworkWatcherGuard> {
        #[cfg(windows)]
        {
            self.spawn_gsb_monitor();
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let handle = win_net::start_network_change_watcher(tx)?;
            let me = Arc::clone(self);
            tokio::spawn(async move {
                let mut last_hotspot = me.refresh_hotspot_info_async().await.ip;
                let snapshot_phys = |adapters: win_net::AdapterScanResult| {
                    adapters
                        .physical_adapters
                        .into_iter()
                        .map(|a| {
                            let v6: Vec<String> = a
                                .runtime_ipv6_servers
                                .into_iter()
                                .filter(|s| s != "::1")
                                .collect();
                            (a.id, a.ipv4_address, a.dhcp_v4_servers, v6)
                        })
                        .collect::<Vec<_>>()
                };
                let mut last_phys = snapshot_phys(
                    tokio::task::spawn_blocking(win_net::scan_adapters)
                        .await
                        .unwrap_or_default(),
                );

                while rx.recv().await.is_some() {
                    tokio::time::sleep(Duration::from_millis(900)).await;
                    while rx.try_recv().is_ok() {}
                    let hs_now = me.refresh_hotspot_info_async().await.ip;
                    let phys_now = snapshot_phys(
                        tokio::task::spawn_blocking(win_net::scan_adapters)
                            .await
                            .unwrap_or_default(),
                    );

                    // Suppress notifications triggered by Sieve's own DNS edits.
                    let recent_self_edit = me
                        .last_dns_mutation
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .map(|t| t.elapsed() < Duration::from_millis(2000))
                        .unwrap_or(false);
                    if recent_self_edit {
                        last_phys = phys_now;
                        last_hotspot = hs_now;
                        continue;
                    }

                    if !me.is_running() {
                        last_hotspot = hs_now;
                        last_phys = phys_now;
                        if me.want_auto_start.load(Ordering::Relaxed)
                            && !me.shutting_down.load(Ordering::SeqCst)
                            && !last_phys.is_empty()
                        {
                            if let Err(e) = me.start_if_wanted().await {
                                log_line(format!("Ağ hazır olduğunda otomatik başlatma ertelendi: {}", e));
                            } else {
                                log_line("Ağ bağlantısı hazırlandı; koruma otomatik başlatıldı.");
                            }
                        }
                        continue;
                    }

                    let cfg = me.config.read().unwrap_or_else(|e| e.into_inner()).clone();
                    let phys_changed = phys_now != last_phys && !phys_now.is_empty();
                    let hs_changed = cfg.hotspot_sharing.enabled && hs_now != last_hotspot;

                    // Always check Eduroam auto-disable on any network change (including skip_system_dns mode).
                    me.auto_disable_eduroam_if_network_changed().await;

                    if cfg.skip_system_dns && !cfg.hotspot_sharing.enabled {
                        last_phys = phys_now;
                        last_hotspot = hs_now;
                        me.doh.clear_cache();
                        me.connect_proxy.clear_direct_cache();
                        me.sni_proxy.clear_blackhole_cache();
                        continue;
                    }
                    if phys_changed || hs_changed {
                        log_line("Ağ/Hotspot arayüzü değişti, Sieve uyarlanıyor...");
                        last_hotspot = hs_now;
                        last_phys = phys_now;
                        me.connect_proxy.clear_direct_cache();
                        me.restart_if_running().await;
                    } else {
                        me.doh.clear_cache();
                        me.dns_server.clear_cache();
                        me.connect_proxy.clear_direct_cache();
                    }
                }
            });
            Some(NetworkWatcherGuard(handle))
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

pub struct NetworkWatcherGuard(#[allow(dead_code)] #[cfg(windows)] win_net::NetworkChangeHandle);

fn format_diagnostic_bundle(
    st: &EngineStatus,
    adapters: win_net::AdapterScanResult,
    conflicts: Vec<String>,
) -> String {
    let logs = LogBus::global().snapshot();
    let tail: Vec<String> = logs.into_iter().rev().take(40).rev().collect();

    let mut out = String::new();
    out.push_str(&format!("=== Sieve Teşhis Raporu (v{}) ===\n", st.version));
    out.push_str(&format!(
        "Durum: {} | Mod: {:?} | Kural: {} | Oto: {} | DoH: {}\n",
        if st.running { "Aktif" } else { "Kapalı" },
        st.operation_mode,
        st.active_rules,
        st.session_auto_domains,
        st.doh_provider
    ));
    out.push_str(&format!(
        "Bellek: {:.1} MB | Aktif Bağlantı: {} | Aşılan: {} | Ort. Gecikme: {} ms\n",
        st.service_memory_mb,
        st.metrics.active_connections,
        st.metrics.total_bypassed,
        st.metrics.avg_latency_ms
    ));
    out.push_str(&format!(
        "Hotspot: aktif={} paylaşım={} cihaz={}\n",
        st.hotspot_active, st.hotspot_sharing_enabled, st.hotspot_clients
    ));
    out.push_str("Adaptörler:\n");
    for a in adapters.physical_adapters {
        out.push_str(&format!(
            "  - {} (DHCPv4={} IPv6={} adet)\n",
            a.alias,
            a.was_dhcp_v4,
            a.runtime_ipv6_servers.len()
        ));
    }
    out.push_str(&format!(
        "Çakışmalar: {}\n",
        if conflicts.is_empty() {
            "yok".to_string()
        } else {
            conflicts.join(", ")
        }
    ));
    out.push_str("--- Son 40 Log (domain ve yerel IP maskeli) ---\n");
    for l in tail {
        out.push_str(&redact_diag_line(&l));
        out.push('\n');
    }
    out
}

fn redact_diag_line(line: &str) -> String {
    line.split(' ')
        .map(|tok| {
            let clean = tok.trim_matches(|c: char| ",;:()[]{}'\"".contains(c));
            if let Some((h, _p)) = clean.split_once(':') {
                if let Ok(ip) = h.parse::<IpAddr>() {
                    if !ip.is_loopback() && !crate::doh::is_public_routable_ip(ip) {
                        return tok.replace(h, "<local-ip>");
                    }
                } else if h.contains('.')
                    && h.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
                {
                    return tok.replace(h, "<domain>");
                }
            } else if let Ok(ip) = clean.parse::<IpAddr>() {
                if !ip.is_loopback() && !crate::doh::is_public_routable_ip(ip) {
                    return tok.replace(clean, "<local-ip>");
                }
            } else if clean.contains('.')
                && !clean.eq_ignore_ascii_case("sieve.pac")
                && !clean.eq_ignore_ascii_case("sieve.log")
                && !clean.eq_ignore_ascii_case("sieve.exe")
                && !clean.ends_with(".exe")
                && !clean.ends_with(".json")
                && clean.split('.').next_back().map(|t| t.len() >= 2 && t.bytes().all(|b| b.is_ascii_alphabetic())).unwrap_or(false)
                && clean.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            {
                return tok.replace(clean, "<domain>");
            }
            tok.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn to_resp<T: Serialize>(value: T) -> IpcResponse {
    match serde_json::to_value(value) {
        Ok(v) => IpcResponse::ok(v),
        Err(e) => IpcResponse::err(e.to_string()),
    }
}
