use crate::{linux_net, Options};
use serde::Deserialize;
use serde_json::{json, Value};
use sieve_core::{
    adblock::AdBlocker,
    config::*,
    connect_proxy::ConnectProxy,
    diag_archive, diagnostics,
    dns_server::LocalDnsServer,
    doh::DohClient,
    log_bus::LogBus,
    matcher::{DomainMatcher, ExclusionShield},
    process_tracker::ProcessTracker,
    sni_proxy::SniProxy,
    strategies::StrategyStore,
    upstream_tunnel,
    virtual_lan::{LanProto, VirtualLanManager},
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct Engine {
    closing: AtomicBool,
    pub opts: Options,
    config: Mutex<SieveConfig>,
    lifecycle: Mutex<bool>,
    matcher: Arc<DomainMatcher>,
    always: Arc<DomainMatcher>,
    shield: Arc<ExclusionShield>,
    ads: Arc<AdBlocker>,
    pub doh: Arc<DohClient>,
    pub sni: Arc<SniProxy>,
    dns: Arc<LocalDnsServer>,
    proxy: Arc<ConnectProxy>,
    lan: VirtualLanManager,
}

#[derive(Deserialize)]
struct Host {
    room_name: String,
    game_port: u16,
    proto: LanProto,
    tunnel_port: Option<u16>,
}
#[derive(Deserialize)]
struct Join {
    invite_code: String,
    local_port: Option<u16>,
}

fn masked(cfg: &SieveConfig) -> SieveConfig {
    let mut c = cfg.clone();
    c.gsb_restore = None;
    c.trusted_wifi_ssids.clear();
    if !c.custom_dns_url.is_empty() {
        c.custom_dns_url = "***".into()
    }
    if let Some(r) = &mut c.fallback_relay {
        if !r.url.is_empty() {
            r.url = "***".into()
        }
    }
    c
}

fn normalize(c: &mut SieveConfig, opts: &Options) -> Result<(), String> {
    c.hotspot_sharing.proxy_port = opts.proxy;
    c.hotspot_sharing.enabled = false;
    c.hotspot_sharing.allow_lan_sharing = false;
    c.configure_system_pac = false;
    c.skip_system_dns = !opts.system;
    c.enable_connect_pac_proxy = true;
    c.enable_http_port_80 = opts.system;
    c.enforce_anticheat_policy();
    if let Some(p) = c.profiles.iter_mut().find(|p| p.id == "tr_social_crisis") {
        p.enabled = c.social_media_crisis_mode
    }
    c.validate()
}

impl Engine {
    pub fn new(opts: Options) -> Result<Self, String> {
        let mut c = SieveConfig::load();
        // Eduroam gaming mode is strictly session-scoped on Linux and never stays on across restarts.
        if c.eduroam_gaming_mode {
            c.set_eduroam_gaming(false);
            let _ = c.save();
        }
        normalize(&mut c, &opts)?;
        let matcher = Arc::new(DomainMatcher::new());
        let shield = Arc::new(ExclusionShield::default());
        let doh = Arc::new(DohClient::new(c.doh_provider));
        let ads = Arc::new(AdBlocker::new(c.ad_block_enabled));
        let dns = Arc::new(LocalDnsServer::new(
            matcher.clone(),
            shield.clone(),
            doh.clone(),
            opts.dns,
        ));
        dns.attach_ad_blocker(ads.clone());
        let sni = Arc::new(SniProxy::new(
            matcher.clone(),
            shield.clone(),
            doh.clone(),
            Arc::new(StrategyStore::new(true)),
            opts.https(),
            opts.http(),
            true,
        ));
        let always = Arc::new(DomainMatcher::new());
        sni.attach_extensions(
            Arc::new(ProcessTracker::new()),
            always.clone(),
            Default::default(),
        );
        let proxy = Arc::new(ConnectProxy::new(
            matcher.clone(),
            shield.clone(),
            doh.clone(),
            sni.clone(),
            opts.proxy,
        ));
        proxy.attach_ad_blocker(ads.clone());
        let lan = VirtualLanManager::new(doh.clone());
        let e = Self {
            closing: AtomicBool::new(false),
            opts,
            config: Mutex::new(c.clone()),
            lifecycle: Mutex::new(false),
            matcher,
            always,
            shield,
            doh,
            ads,
            dns,
            sni,
            proxy,
            lan,
        };
        e.apply(&c);
        Ok(e)
    }
    fn apply(&self, c: &SieveConfig) {
        let campus = c.eduroam_gaming_mode;
        let isp = if campus && c.isp_preset == IspPreset::Auto {
            IspPreset::GsbWifi
        } else {
            c.isp_preset
        };
        let mut shield = c.exclusion_shield.clone();
        if campus {
            shield.protect_anticheat_games = false
        }
        self.shield.update_from_config(&shield);
        self.matcher.update_from_config(c);
        self.always.update(c.all_always_relay_domains());
        self.ads
            .set_custom_rules(c.adblock_whitelist.clone(), c.adblock_custom_block.clone());
        self.ads.set_enabled(c.ad_block_enabled);
        self.doh.set_provider(c.doh_provider);
        self.doh.set_custom_url(&c.custom_dns_url);
        self.doh.set_gsb_mode(isp == IspPreset::GsbWifi);
        self.doh.set_dot_fallback(c.enable_dot_fallback || campus);
        self.doh.clear_cache();
        self.dns.set_encrypt_all_dns(c.encrypt_all_dns);
        self.dns
            .set_auto_detect_poisoning(c.auto_detect_dns_poisoning);
        self.dns.set_strip_quic_https(
            c.strip_quic_https_records
                || campus
                || c.social_media_crisis_mode
                || isp == IspPreset::GsbWifi,
        );
        self.dns.set_split_suffixes(&c.split_dns_suffixes);
        self.dns.set_bind_ipv6(c.enable_ipv6_dns);
        self.dns.clear_cache();
        self.sni
            .update_settings(isp, c.bypass_mode, true, None, c.fallback_relay.clone());
        self.sni.clear_blackhole_cache();
        self.proxy.set_operation_mode(c.operation_mode);
        self.proxy.set_split_suffixes(&c.split_dns_suffixes);
        self.proxy.clear_direct_cache();
    }
    async fn launch(&self) -> Result<(), String> {
        self.sni.start().await.map_err(|e| format!("SNI: {e}"))?;
        if !self.sni.metrics().http_active {
            return Err(format!("HTTP port {} unavailable", self.opts.http()));
        }
        self.proxy
            .start()
            .await
            .map_err(|e| format!("proxy: {e}"))?;
        self.dns.start().await.map_err(|e| format!("DNS: {e}"))?;
        if self.opts.system {
            linux_net::dns(true)?
        }
        Ok(())
    }
    pub async fn is_user_stopped(&self) -> bool {
        self.config.lock().await.user_stopped
    }

    pub async fn start(&self) -> Result<(), String> {
        let mut running = self.lifecycle.lock().await;
        if self.closing.load(Ordering::Acquire) {
            return Err("Shutting down".into());
        }
        if !*running {
            if let Err(e) = self.launch().await {
                self.halt();
                if self.opts.system {
                    let _ = linux_net::dns(false);
                }
                return Err(e);
            }
            {
                let mut c = self.config.lock().await;
                if c.user_stopped {
                    c.user_stopped = false;
                    let _ = c.save();
                }
            }
            *running = true;
        }
        Ok(())
    }
    fn halt(&self) {
        self.dns.stop();
        self.proxy.stop();
        self.sni.stop()
    }
    pub async fn shutdown(&self) -> Result<(), String> {
        self.closing.store(true, Ordering::Release);
        self.stop_inner(false).await
    }
    pub async fn stop(&self) -> Result<(), String> {
        self.stop_inner(true).await
    }
    async fn stop_inner(&self, persist_stop: bool) -> Result<(), String> {
        let mut running = self.lifecycle.lock().await;
        if *running && self.opts.system {
            linux_net::dns(false)?
        }
        self.halt();
        *running = false;
        self.lan.stop().await;
        if persist_stop {
            let mut c = self.config.lock().await;
            c.user_stopped = true;
            c.save().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    pub async fn status(&self) -> Value {
        let running = *self.lifecycle.lock().await;
        let c = self.config.lock().await;
        json!({
            "running":running, "version":env!("CARGO_PKG_VERSION"),
            "time":chrono::Utc::now().to_rfc3339(),
            "dns":self.opts.dns, "proxy":self.opts.proxy,
            "system_dns":running&&self.opts.system, "backend":linux_net::backend(),
            "metrics":self.sni.metrics(), "blocked":self.ads.blocked_count(),
            "crisis":c.social_media_crisis_mode,"eduroam":c.eduroam_gaming_mode,
            "adblock":c.ad_block_enabled,"relay":c.fallback_relay.as_ref().is_some_and(|r|r.enabled)
        })
    }
    async fn edit(&self, path: &str, b: Value) -> Result<(), String> {
        let mut old = self.config.lock().await;
        let mut c = old.clone();
        let flag = |prev: bool| b["enabled"].as_bool().unwrap_or(!prev);
        match path {
            "toggle-crisis" => c.social_media_crisis_mode = flag(c.social_media_crisis_mode),
            "toggle-eduroam" => c.eduroam_gaming_mode = flag(c.eduroam_gaming_mode),
            "toggle-adblock" => c.ad_block_enabled = flag(c.ad_block_enabled),
            "relay" => {
                let r = c.fallback_relay.get_or_insert_with(Default::default);
                r.enabled = b["enabled"].as_bool().ok_or("enabled")?;
                if let Some(url) = b["url"].as_str().filter(|s| !s.is_empty()) {
                    r.url = url.into()
                }
            }
            _ => {
                if !b.is_object() || b.get("profiles").is_none() {
                    return Err("Invalid configuration".into());
                }
                c = serde_json::from_value(b).map_err(|e| e.to_string())?;
                if c.custom_dns_url == "***" {
                    c.custom_dns_url = old.custom_dns_url.clone()
                }
                if let Some(r) = &mut c.fallback_relay {
                    if r.url == "***" {
                        r.url = old
                            .fallback_relay
                            .as_ref()
                            .ok_or("Relay URL required")?
                            .url
                            .clone()
                    }
                }
                c.trusted_wifi_ssids = old.trusted_wifi_ssids.clone();
                c.gsb_restore = None;
                c.user_stopped = old.user_stopped;
            }
        }
        normalize(&mut c, &self.opts)?;
        c.save().map_err(|e| e.to_string())?;
        self.apply(&c);
        *old = c;
        diag_archive::record_event("LINUX_CONFIG", path);
        Ok(())
    }
    pub async fn api(&self, path: &str, post: bool, b: Value) -> Result<Value, String> {
        match path {
            "status" => (),
            "start" => self.start().await?,
            "stop" => self.stop().await?,
            "config" | "export-config" if !post => {
                return Ok(json!(masked(&*self.config.lock().await)))
            }
            "config" | "import-config" | "toggle-crisis" | "toggle-eduroam" | "toggle-adblock"
            | "relay" => self.edit(path, b).await?,
            "relay-test" => {
                let r = self
                    .config
                    .lock()
                    .await
                    .fallback_relay
                    .clone()
                    .ok_or("Relay URL required")?;
                return Ok(json!(
                    upstream_tunnel::test_relay_connection(&r.url, &self.doh, self.opts.proxy)
                        .await
                ));
            }
            "test-domain" => {
                return Ok(json!(
                    self.sni
                        .test_domain(b["domain"].as_str().ok_or("domain")?)
                        .await
                ))
            }
            "discord-diag" => {
                return Ok(json!(diagnostics::run_discord_diagnostics(&self.doh).await))
            }
            "health" => return Ok(json!(diagnostics::run_health_scan(&self.doh).await)),
            "ping-doh" => return Ok(json!(self.doh.ping_all_providers().await)),
            "diag-mark" => {
                return Ok(json!(diag_archive::mark_issue(
                    b["note"].as_str().unwrap_or("")
                )))
            }
            "diag-export" => {
                let cfg = masked(&*self.config.lock().await);
                return Ok(json!(diag_archive::export_archive_file(
                    &cfg,
                    "Sieve Linux"
                )?));
            }
            "logs" => {
                return Ok(json!(LogBus::global()
                    .snapshot()
                    .iter()
                    .map(|l| diag_archive::sanitize_diagnostic_line(l))
                    .collect::<Vec<_>>()))
            }
            "vlan/status" => return Ok(json!(self.lan.status())),
            "vlan/stop" => {
                self.lan.stop().await;
                return Ok(json!(self.lan.status()));
            }
            "vlan/host" | "vlan/join" => {
                let running = self.lifecycle.lock().await;
                if !*running {
                    return Err("Engine stopped".into());
                }
                if path == "vlan/host" {
                    let h: Host = serde_json::from_value(b).map_err(|e| e.to_string())?;
                    if [
                        self.opts.web,
                        self.opts.proxy,
                        self.opts.dns,
                        self.opts.http(),
                        self.opts.https(),
                    ]
                    .contains(&h.game_port)
                    {
                        return Err("Reserved port".into());
                    }
                    return Ok(json!(
                        self.lan
                            .start_host(h.room_name, h.game_port, h.proto, h.tunnel_port)
                            .await?
                    ));
                }
                let j: Join = serde_json::from_value(b).map_err(|e| e.to_string())?;
                return Ok(json!(
                    self.lan.join_room(&j.invite_code, j.local_port).await?
                ));
            }
            _ => return Err("Unknown endpoint".into()),
        }
        Ok(self.status().await)
    }
}

#[test]
fn export_hides_secrets() {
    let c = SieveConfig {
        custom_dns_url: "https://dns.example/private".into(),
        fallback_relay: Some(FallbackRelayConfig {
            url: "vless://private@example.com".into(),
            ..Default::default()
        }),
        trusted_wifi_ssids: vec!["private".into()],
        ..Default::default()
    };
    assert!(!json!(masked(&c)).to_string().contains("private@example"));
    assert_eq!(masked(&c).custom_dns_url, "***");
    assert!(masked(&c).trusted_wifi_ssids.is_empty())
}
