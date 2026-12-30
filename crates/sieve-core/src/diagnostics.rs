use futures_util::stream::{FuturesUnordered, StreamExt};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

use crate::config::{IspPreset, OperationMode, SieveConfig};
use crate::dns_server::LocalDnsServer;
use crate::doh::{build_dns_query, parse_a_records_unfiltered, DohClient, DohPingResult};
use crate::log_bus::LogBus;
use crate::matcher::{DomainMatcher, ExclusionShield};
use crate::sni_proxy::{connect_with_timeout, send_client_hello, SniProxy};
use crate::strategies::StrategyStore;
use crate::tls_parser::build_tls13_client_hello;
#[cfg(windows)]
use crate::win_net;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserDohStatus {
    pub browser: String,
    pub enabled: bool,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthScanResult {
    pub isp_dns_poisoned: bool,
    pub isp_dns_detail: String,
    pub ipv6_dns_detected: bool,
    pub ipv6_dns_detail: String,
    pub browser_doh: Vec<BrowserDohStatus>,
    pub doh_pings: Vec<DohPingResult>,
    pub fastest_doh: Option<String>,
    pub recommended_strategy: Option<String>,
    pub recommended_isp: IspPreset,
    pub strategy_detail: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdnCandidateResult {
    pub domain: String,
    pub status: String, // "blocked_by_dpi" | "failed_or_reset" | "open"
    pub recommended: bool,
    pub strategy: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfTestItem {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfTestReport {
    pub passed: usize,
    pub failed: usize,
    pub items: Vec<SelfTestItem>,
}

/// 3-second Line & System Health Scan. Works accurately BOTH while Sieve is stopped AND while Sieve is running
/// (reads original ISP DNS from `dns-backup.json` and ignores Sieve's own `::1` loopback entry!).
pub async fn run_health_scan(doh: &Arc<DohClient>) -> HealthScanResult {
    run_health_scan_with_sys_dns(doh, Vec::new()).await
}

pub async fn run_health_scan_with_sys_dns(
    doh: &Arc<DohClient>,
    extra_sys_dns: Vec<Ipv4Addr>,
) -> HealthScanResult {
    let start = Instant::now();
    #[cfg(windows)]
    let (ipv6_dns_detected, ipv6_dns_detail, sys_dns) = {
        let _ = extra_sys_dns;
        let (adapters, backup) = tokio::task::spawn_blocking(|| {
            (win_net::scan_adapters(), win_net::load_dns_backup())
        })
        .await
        .unwrap_or_default();

        // 1. IPv6 DNS check (ignore Sieve's own `::1` loopback!)
        let mut ipv6_servers = Vec::new();
        for a in &adapters.physical_adapters {
            for s in &a.runtime_ipv6_servers {
                if s != "::1" && !ipv6_servers.contains(s) {
                    ipv6_servers.push(s.clone());
                }
            }
        }
        let ipv6_dns_detected = !ipv6_servers.is_empty();
        let ipv6_dns_detail = if ipv6_dns_detected {
            format!(
                "IPv6 DNS tespit edildi ({}). Sieve IPv6 koruması açıkken kaçak önlenir.",
                ipv6_servers.join(", ")
            )
        } else {
            "Aktif fiziksel adaptörde harici IPv6 DNS sızıntısı yok.".into()
        };

        // 2. Determine real ISP DNS even while Sieve owns 127.0.0.1
        let mut sys_dns: Vec<Ipv4Addr> = adapters
            .physical_adapters
            .first()
            .map(|a| {
                a.runtime_servers
                    .iter()
                    .filter_map(|s| s.parse::<Ipv4Addr>().ok())
                    .filter(|ip| !ip.is_loopback())
                    .collect()
            })
            .unwrap_or_default();

        if sys_dns.is_empty() {
            if let Some(b) = backup {
                if let Some(first) = b.adapters.first() {
                    let src = if first.was_dhcp_v4 {
                        &first.runtime_servers
                    } else {
                        &first.original_v4_servers
                    };
                    sys_dns = src
                        .iter()
                        .filter_map(|s| s.parse::<Ipv4Addr>().ok())
                        .filter(|ip| !ip.is_loopback())
                        .collect();
                }
            }
        }
        (ipv6_dns_detected, ipv6_dns_detail, sys_dns)
    };
    #[cfg(not(windows))]
    let (ipv6_dns_detected, ipv6_dns_detail, sys_dns): (bool, String, Vec<Ipv4Addr>) = {
        let filtered: Vec<Ipv4Addr> = extra_sys_dns
            .into_iter()
            .filter(|ip| {
                !ip.is_loopback()
                    && !ip.is_unspecified()
                    && *ip != Ipv4Addr::new(10, 10, 0, 1)
            })
            .collect();
        (
            false,
            "Android VPN tüneli tüm DNS trafiğini şifreli DoH üzerinden geçirir.".into(),
            filtered,
        )
    };

    let doh_ping_fut = doh.ping_all_providers();

    let doh_for_poison = Arc::clone(doh);
    let poison_fut = async move {
        if sys_dns.is_empty() {
            return (false, "Karşılaştırılacak harici ISS DNS bulunamadı.".to_string());
        }
        let target = sys_dns[0];
        let q = build_dns_query("discord.com", 1);
        let udp_res = query_udp_single(target, 53, &q, Duration::from_millis(1200)).await;
        let doh_ips = doh_for_poison.resolve_a("discord.com", true).await;
        match udp_res {
            Some(resp) => {
                let rcode = resp.get(3).map(|b| b & 0x0F).unwrap_or(0);
                let udp_ips = parse_a_records_unfiltered(&resp);
                let poisoned = rcode == 3
                    || udp_ips
                        .iter()
                        .any(|ip| *ip == Ipv4Addr::UNSPECIFIED || ip.is_loopback())
                    || (udp_ips.is_empty() && !doh_ips.is_empty());
                if poisoned {
                    (
                        true,
                        format!(
                            "ISS DNS ({}) discord.com için müdahaleli yanıt döndü; DoH korumasını açık tut.",
                            target
                        ),
                    )
                } else {
                    (
                        false,
                        format!(
                            "ISS DNS ({}) discord.com için temiz yanıt verdi.",
                            target
                        ),
                    )
                }
            }
            None => (
                false,
                format!("Sistem DNS ({}) UDP:53 yanıt vermedi (timeout).", target),
            ),
        }
    };

    let doh_for_strat = Arc::clone(doh);
    let strat_fut = async move {
        let store = StrategyStore::new(false);
        let matcher = Arc::new(DomainMatcher::new());
        let shield = Arc::new(ExclusionShield::default());
        let proxy = SniProxy::new(
            matcher,
            shield,
            doh_for_strat,
            Arc::new(store),
            0,
            0,
            false,
        );
        match tokio::time::timeout(Duration::from_millis(4500), proxy.test_domain("discord.com"))
            .await
        {
            Ok(r) if r.success => {
                // Don't mislabel every `tlsrec`-capable ISP as Superonline — keep Auto unless specifically distinct
                let isp = match r.strategy.as_deref() {
                    Some("tlsrec_hdr") => IspPreset::Vodafone,
                    Some("tlsrec_ver") | Some("multi") => IspPreset::TurkTelecom,
                    _ => IspPreset::Auto,
                };
                (
                    r.strategy.clone(),
                    isp,
                    format!("discord.com: {} ({} ms)", r.status, r.latency_ms),
                )
            }
            Ok(r) => (None, IspPreset::Auto, format!("discord.com: {}", r.status)),
            Err(_) => (
                None,
                IspPreset::Auto,
                "discord.com: hızlı tarama zaman aşımı (normal bağlantı denenebilir)".into(),
            ),
        }
    };

    let browser_fut = tokio::task::spawn_blocking(detect_browser_doh);

    let (
        doh_pings,
        (isp_dns_poisoned, isp_dns_detail),
        (recommended_strategy, recommended_isp, strategy_detail),
        browser_res,
    ) = tokio::join!(doh_ping_fut, poison_fut, strat_fut, browser_fut);

    let fastest_doh = doh_pings
        .iter()
        .find(|p| p.ok)
        .map(|p| format!("{} ({} ms)", p.name, p.latency_ms));

    let browser_doh = browser_res.unwrap_or_default();

    HealthScanResult {
        isp_dns_poisoned,
        isp_dns_detail,
        ipv6_dns_detected,
        ipv6_dns_detail,
        browser_doh,
        doh_pings,
        fastest_doh,
        recommended_strategy,
        recommended_isp,
        strategy_detail,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

/// Read-only inspection of Chrome/Edge/Brave Local State and Firefox active default profile (`profiles.ini`).
/// Note: `sieve-ui.exe` runs in the interactive user session and merges this result over IPC because
/// `SieveService` runs under `LocalSystem`.
pub fn detect_browser_doh() -> Vec<BrowserDohStatus> {
    let mut out = Vec::new();
    let local_app = match std::env::var("LOCALAPPDATA") {
        Ok(v) if !v.is_empty() => std::path::PathBuf::from(v),
        _ => return out,
    };

    let chromium = [
        ("Chrome", local_app.join(r"Google\Chrome\User Data\Local State")),
        ("Edge", local_app.join(r"Microsoft\Edge\User Data\Local State")),
        (
            "Brave",
            local_app.join(r"BraveSoftware\Brave-Browser\User Data\Local State"),
        ),
    ];

    for (name, path) in chromium {
        if !path.exists() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let mode = json
            .get("dns_over_https")
            .and_then(|d| d.get("mode"))
            .and_then(|m| m.as_str())
            .unwrap_or("automatic");
        // Only "secure" strictly bypasses OS 127.0.0.1 DNS; "automatic" follows OS/ISP behavior
        let enabled = mode == "secure";
        out.push(BrowserDohStatus {
            browser: name.to_string(),
            enabled,
            mode: mode.to_string(),
        });
    }

    if let Ok(app_data) = std::env::var("APPDATA") {
        let ff_root = std::path::PathBuf::from(app_data).join(r"Mozilla\Firefox");
        let profiles_ini = ff_root.join("profiles.ini");
        let mut target_prefs = None;

        if let Ok(ini) = std::fs::read_to_string(&profiles_ini) {
            let mut in_install = false;
            for line in ini.lines() {
                let t = line.trim();
                if t.starts_with("[Install") {
                    in_install = true;
                    continue;
                }
                if t.starts_with('[') {
                    in_install = false;
                    continue;
                }
                if in_install {
                    if let Some(rel) = t.strip_prefix("Default=") {
                        target_prefs = Some(ff_root.join(rel.replace('/', "\\")).join("prefs.js"));
                        break;
                    }
                }
            }
            if target_prefs.is_none() {
                let mut cur_path: Option<String> = None;
                let mut is_default = false;
                for line in ini.lines() {
                    let t = line.trim();
                    if t.starts_with('[') {
                        if is_default {
                            if let Some(p) = cur_path.take() {
                                target_prefs =
                                    Some(ff_root.join(p.replace('/', "\\")).join("prefs.js"));
                                break;
                            }
                        }
                        cur_path = None;
                        is_default = false;
                    } else if let Some(p) = t.strip_prefix("Path=") {
                        cur_path = Some(p.to_string());
                    } else if t == "Default=1" {
                        is_default = true;
                    }
                }
                if target_prefs.is_none() && is_default {
                    if let Some(p) = cur_path {
                        target_prefs = Some(ff_root.join(p.replace('/', "\\")).join("prefs.js"));
                    }
                }
            }
        }

        if let Some(prefs) = target_prefs {
            if let Ok(content) = std::fs::read_to_string(prefs) {
                let trr_line = content.lines().rev().find(|l| {
                    let t = l.trim();
                    !t.starts_with("//") && t.starts_with("user_pref(\"network.trr.mode\"")
                });
                let (enabled, mode) = match trr_line {
                    Some(l) if l.contains(", 2)") => (true, "mode 2 (TRR + fallback)".into()),
                    Some(l) if l.contains(", 3)") => (true, "mode 3 (strict DoH)".into()),
                    Some(l) if l.contains(", 5)") => (false, "disabled (mode 5)".into()),
                    _ => (false, "default (canary korumalı)".into()),
                };
                out.push(BrowserDohStatus {
                    browser: "Firefox".into(),
                    enabled,
                    mode,
                });
            }
        }
    }

    out
}

pub async fn scan_missing_cdns(
    dns: &Arc<LocalDnsServer>,
    proxy: &Arc<SniProxy>,
    doh: &Arc<DohClient>,
    window_secs: u64,
) -> Vec<CdnCandidateResult> {
    let mut candidates = proxy.recent_failed_domains(window_secs.max(30));
    for entry in dns.recent_unmatched_domains(window_secs.max(30)) {
        if !candidates.contains(&entry.domain) {
            candidates.push(entry.domain);
        }
        if candidates.len() >= 15 {
            break;
        }
    }
    scan_missing_cdns_from_domains(candidates, doh).await
}

pub async fn scan_missing_cdns_from_domains(
    mut candidates: Vec<String>,
    doh: &Arc<DohClient>,
) -> Vec<CdnCandidateResult> {
    candidates.truncate(15);

    let mut handles = Vec::new();
    for domain in candidates {
        let doh_c = Arc::clone(doh);
        handles.push(tokio::spawn(async move {
            probe_cdn_candidate(&doh_c, &domain).await
        }));
    }

    let mut out = Vec::new();
    for h in handles {
        if let Ok(item) = h.await {
            out.push(item);
        }
    }
    out.sort_by_key(|c| match c.status.as_str() {
        "blocked_by_dpi" => 0,
        "failed_or_reset" => 1,
        _ => 2,
    });
    out
}

async fn probe_cdn_candidate(doh: &Arc<DohClient>, domain: &str) -> CdnCandidateResult {
    let mut ips: Vec<IpAddr> = doh
        .resolve_a(domain, false)
        .await
        .into_iter()
        .map(IpAddr::V4)
        .collect();
    if ips.is_empty() {
        ips = doh
            .resolve_aaaa(domain, false)
            .await
            .into_iter()
            .map(IpAddr::V6)
            .collect();
    }
    let Some(ip) = ips.first().copied() else {
        return CdnCandidateResult {
            domain: domain.to_string(),
            status: "failed_or_reset".into(),
            recommended: false,
            strategy: None,
            detail: "DoH IP çözemedi.".into(),
        };
    };

    let (probe, _sni_off, _sni_len) = build_tls13_client_hello(domain);
    let mut tcp_connected = false;
    let plain_ok = match connect_with_timeout(ip, 443, Duration::from_millis(1600)).await {
        Ok(mut s) => {
            tcp_connected = true;
            let _ = s.set_nodelay(true);
            if s.write_all(&probe).await.is_ok() {
                let mut r = [0u8; 64];
                matches!(
                    tokio::time::timeout(Duration::from_millis(1400), s.read(&mut r)).await,
                    Ok(Ok(n)) if n > 0 && r[0] == 0x16
                )
            } else {
                false
            }
        }
        Err(_) => false,
    };

    if plain_ok {
        return CdnCandidateResult {
            domain: domain.to_string(),
            status: "open".into(),
            recommended: false,
            strategy: Some("plain".into()),
            detail: "Doğrudan açık.".into(),
        };
    }

    if !tcp_connected {
        return CdnCandidateResult {
            domain: domain.to_string(),
            status: "failed_or_reset".into(),
            recommended: false,
            strategy: None,
            detail: "TCP 443 bağlantısı kurulamadı (HTTPS kullanmıyor veya IP kapalı).".into(),
        };
    }

    for strat in ["tlsrec", "tlsrec_hdr", "mss_split"] {
        let (fresh_probe, sni_off, sni_len) = build_tls13_client_hello(domain);
        let ok = match connect_with_timeout(ip, 443, Duration::from_millis(1600)).await {
            Ok(mut s) => {
                let _ = s.set_nodelay(true);
                if send_client_hello(&mut s, &fresh_probe, sni_off, sni_len, strat)
                    .await
                    .is_ok()
                {
                    let mut r = [0u8; 64];
                    matches!(
                        tokio::time::timeout(Duration::from_millis(1800), s.read(&mut r)).await,
                        Ok(Ok(n)) if n > 0 && r[0] == 0x16
                    )
                } else {
                    false
                }
            }
            Err(_) => false,
        };
        if ok {
            return CdnCandidateResult {
                domain: domain.to_string(),
                status: "blocked_by_dpi".into(),
                recommended: true,
                strategy: Some(strat.into()),
                detail: format!("DPI engeli tespit edildi — {} ile açılıyor! Tek tıkla ekleyin.", strat),
            };
        }
    }

    CdnCandidateResult {
        domain: domain.to_string(),
        status: "failed_or_reset".into(),
        recommended: true,
        strategy: None,
        detail: "Düz bağlantıda hata/reset görüldü.".into(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GsbWifiTargetCheck {
    pub domain: String,
    pub status: String, // "open" | "bypassed" | "tls_alert" | "tcp_blocked" | "tls_unverified" | "dns_failed"
    pub strategy: Option<String>,
    pub latency_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedLocalRelay {
    pub name: String,
    pub url: String,
    pub protocol: String,
    pub latency_ms: u64,
}

/// Probes common local VPN/proxy tunnel ports on 127.0.0.1 concurrently (~120 ms total, zero shells).
pub async fn detect_local_relays() -> Vec<DetectedLocalRelay> {
    let candidates: &[(&str, u16, &str)] = &[
        ("Cloudflare WARP Proxy (SOCKS5)", 40000, "socks5"),
        ("V2Ray / Xray / v2rayN (SOCKS5)", 10808, "socks5"),
        ("V2Ray / v2rayN (HTTP)", 10809, "http"),
        ("Nekoray / Sing-box (SOCKS5)", 2080, "socks5"),
        ("Hiddify (SOCKS5)", 12334, "socks5"),
        ("Clash / Mihomo (HTTP)", 7890, "http"),
        ("Yerel SOCKS5 / SSH Tünel", 1080, "socks5"),
    ];
    let mut handles = Vec::new();
    for &(name, port, proto) in candidates {
        handles.push(tokio::spawn(async move {
            let sw = Instant::now();
            let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
            match tokio::time::timeout(Duration::from_millis(120), TcpStream::connect(addr)).await {
                Ok(Ok(_stream)) => Some(DetectedLocalRelay {
                    name: name.to_string(),
                    url: format!("{}://127.0.0.1:{}", proto, port),
                    protocol: proto.to_string(),
                    latency_ms: sw.elapsed().as_millis() as u64,
                }),
                _ => None,
            }
        }));
    }
    let mut out = Vec::new();
    for h in handles {
        if let Ok(Some(item)) = h.await {
            out.push(item);
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GsbWifiProbeResult {
    pub captive_portal_detected: bool,
    pub captive_portal_url: Option<String>,
    pub captive_detail: String,
    pub udp53_open: bool,
    #[serde(default)]
    pub static_dns_warning: Option<String>,
    #[serde(default)]
    pub udp_game_open: bool,
    #[serde(default)]
    pub udp_game_latency_ms: Option<u64>,
    #[serde(default)]
    pub udp_game_detail: String,
    #[serde(default)]
    pub local_relays: Vec<DetectedLocalRelay>,
    pub doh_results: Vec<DohPingResult>,
    pub dot_results: Vec<DohPingResult>,
    pub targets: Vec<GsbWifiTargetCheck>,
    pub summary_text: String,
    pub elapsed_ms: u64,
}

/// Sends a minimal 20-byte RFC 5389 STUN Binding Request over UDP to check if outgoing
/// high-port UDP traffic (games like CS2, Discord Voice) is open and measures real UDP RTT.
async fn probe_udp_stun(doh: &Arc<DohClient>) -> (bool, Option<u64>, String) {
    let stun_targets = [("stun.l.google.com", 19302u16), ("stun.cloudflare.com", 3478u16)];
    let mut txid = [0u8; 12];
    let _ = getrandom::getrandom(&mut txid);
    let mut pkt = Vec::with_capacity(20);
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]); // Binding Request, length 0
    pkt.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]); // Magic Cookie
    pkt.extend_from_slice(&txid);

    for (host, port) in stun_targets {
        let Some(ip) = doh.resolve_a(host, false).await.first().copied() else {
            continue;
        };
        let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
            continue;
        };
        let dst = SocketAddr::new(IpAddr::V4(ip), port);
        let sw = Instant::now();
        if sock.send_to(&pkt, dst).await.is_err() {
            continue;
        }
        let mut buf = [0u8; 128];
        if let Ok(Ok((n, _from))) =
            tokio::time::timeout(Duration::from_millis(1200), sock.recv_from(&mut buf)).await
        {
            if n >= 20
                && buf[0] == 0x01
                && buf[1] == 0x01
                && buf[4..8] == [0x21, 0x12, 0xA4, 0x42]
                && buf[8..20] == txid
            {
                let ms = sw.elapsed().as_millis() as u64;
                return (
                    true,
                    Some(ms),
                    format!("AÇIK ({}:{} · {} ms)", host, port, ms),
                );
            }
        }
    }
    (
        false,
        None,
        "ENGELLİ / TIMEOUT (Oyun/ses UDP portları kısıtlı olabilir)".to_string(),
    )
}

pub(crate) async fn check_portal() -> (bool, Option<String>, String) {
    let (state, detail) = portal_state().await;
    (state == PortalState::Login, None, detail)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortalState { Online, Login, Unknown }

pub(crate) async fn portal_state() -> (PortalState, String) {
    // Follow no redirects. Never forward credentials or open a network-supplied URL.
    let unknown = || (PortalState::Unknown, "Giriş kontrolü yanıtsız veya belirsiz.".to_string());
    let Ok(client) = reqwest::Client::builder().no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(2500)).build() else { return unknown() };
    let Ok(mut response) = client.get("http://www.msftconnecttest.com/connecttest.txt").send().await
        else { return unknown() };
    if response.status().is_redirection() || response.status().as_u16() == 511 {
        return (PortalState::Login, "Ağ giriş yönlendirmesi algılandı.".into());
    }
    if response.status().as_u16() != 200 { return unknown(); }
    let mut buf = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if buf.len() + chunk.len() <= 4096 => buf.extend_from_slice(&chunk),
            Ok(None) => break,
            Ok(Some(_)) => return (PortalState::Login, "Beklenmeyen giriş sayfası.".into()),
            Err(_) => return unknown(),
        }
    }
    if String::from_utf8_lossy(&buf).trim() == "Microsoft Connect Test" {
        (PortalState::Online, "İnternet kontrolü başarılı.".into())
    } else {
        (PortalState::Login, "Olası ağ giriş sayfası algılandı.".into())
    }
}

/// Read-only GSBWIFI / KYK Dormitory Network Probe (~5s).
/// Detects captive portal redirect, static DNS hazard, UDP:53 & STUN/game UDP, DoH vs DoT(:853),
/// local tunnels/WARP, and FortiGate DPI strategy behavior.
pub async fn run_gsbwifi_probe(doh: &Arc<DohClient>) -> GsbWifiProbeResult {
    let start = Instant::now();

    #[cfg(windows)]
    let static_dns_fut = tokio::task::spawn_blocking(|| {
        let scan = win_net::scan_adapters();
        let mut found = Vec::new();
        for ad in &scan.physical_adapters {
            let mut statics: Vec<String> = Vec::new();
            for s in ad
                .original_v4_servers
                .iter()
                .chain(ad.original_profile_v4_servers.iter())
            {
                if s != "127.0.0.1" && !statics.contains(s) {
                    statics.push(s.clone());
                }
            }
            if !statics.is_empty() {
                found.push(format!("{} ({})", ad.alias, statics.join(", ")));
            }
        }
        if found.is_empty() {
            None
        } else {
            Some(format!(
                "Statik DNS tespit edildi: {}. GSBWIFI girişinde 'hiçbir site açılmıyor' hatası olmaması için DHCP (Otomatik) veya 'Güvenli DNS Modu' önerilir.",
                found.join(" | ")
            ))
        }
    });
    #[cfg(not(windows))]
    let static_dns_fut = async { Ok::<Option<String>, ()>(None) };

    let captive_fut = check_portal();

    let udp53_fut = async {
        let q = build_dns_query("example.com", 1);
        query_udp_single(Ipv4Addr::new(8, 8, 8, 8), 53, &q, Duration::from_millis(1200))
            .await
            .map(|r| r.len() >= 12 && (r[2] & 0x80) != 0)
            .unwrap_or(false)
    };

    let udp_game_fut = probe_udp_stun(doh);
    let relays_fut = detect_local_relays();
    let doh_fut = doh.ping_all_providers();
    let dot_fut = doh.ping_dot_endpoints();

    let targets_list = [
        "discord.com",
        "www.youtube.com",
        "www.instagram.com",
        "store.steampowered.com",
    ];
    let doh_t = Arc::clone(doh);
    let targets_fut = async move {
        let mut handles = Vec::new();
        for d in targets_list {
            let dc = Arc::clone(&doh_t);
            let dom = d.to_string();
            handles.push(tokio::spawn(async move {
                probe_gsbwifi_target(&dc, &dom).await
            }));
        }
        let mut out = Vec::new();
        for h in handles {
            if let Ok(item) = h.await {
                out.push(item);
            }
        }
        out
    };

    let (
        static_dns_res,
        (captive_portal_detected, captive_portal_url, captive_detail),
        udp53_open,
        (udp_game_open, udp_game_latency_ms, udp_game_detail),
        local_relays,
        doh_results,
        dot_results,
        targets,
    ) = tokio::join!(
        static_dns_fut,
        captive_fut,
        udp53_fut,
        udp_game_fut,
        relays_fut,
        doh_fut,
        dot_fut,
        targets_fut
    );
    let static_dns_warning = static_dns_res.unwrap_or(None);

    let elapsed_ms = start.elapsed().as_millis() as u64;
    let mut sum = String::new();
    sum.push_str(&format!("=== Sieve GSBWIFI / Yurt Ağı Raporu ({} ms) ===\n", elapsed_ms));
    sum.push_str(&format!("Captive Portal: {}\n", captive_detail));
    if let Some(ref w) = static_dns_warning {
        sum.push_str(&format!("UYARI (Statik DNS): {}\n", w));
    }
    sum.push_str(&format!(
        "UDP 53 (8.8.8.8): {}\n",
        if udp53_open { "AÇIK" } else { "ENGELLİ / TIMEOUT" }
    ));
    sum.push_str(&format!("UDP Oyun/STUN: {}\n", udp_game_detail));
    sum.push_str("Tespit Edilen Yerel Tüneller:\n");
    if local_relays.is_empty() {
        sum.push_str("  - Bulunamadı.\n");
    } else {
        for lr in &local_relays {
            sum.push_str(&format!("  - {} -> {} ({} ms)\n", lr.name, lr.url, lr.latency_ms));
        }
    }
    sum.push_str("DoH (:443):\n");
    for r in &doh_results {
        sum.push_str(&format!(
            "  - {} : {}\n",
            r.name,
            if r.ok { format!("{} ms", r.latency_ms) } else { "HATA".into() }
        ));
    }
    sum.push_str("DoT (:853):\n");
    for r in &dot_results {
        sum.push_str(&format!(
            "  - {} : {}\n",
            r.name,
            if r.ok { format!("{} ms", r.latency_ms) } else { "HATA".into() }
        ));
    }
    sum.push_str("Hedef DPI Testleri:\n");
    for t in &targets {
        sum.push_str(&format!(
            "  - {:<24} | {:<12} | strat={:<18} | {} ms | {}\n",
            t.domain,
            t.status,
            t.strategy.as_deref().unwrap_or("-"),
            t.latency_ms,
            t.detail
        ));
    }

    GsbWifiProbeResult {
        captive_portal_detected,
        captive_portal_url,
        captive_detail,
        udp53_open,
        static_dns_warning,
        udp_game_open,
        udp_game_latency_ms,
        udp_game_detail,
        local_relays,
        doh_results,
        dot_results,
        targets,
        summary_text: sum,
        elapsed_ms,
    }
}

async fn probe_gsbwifi_target(doh: &Arc<DohClient>, domain: &str) -> GsbWifiTargetCheck {
    let ips_v4: Vec<IpAddr> = doh
        .resolve_a(domain, false)
        .await
        .into_iter()
        .map(IpAddr::V4)
        .collect();
    let Some(ip) = ips_v4.first().copied() else {
        return GsbWifiTargetCheck {
            domain: domain.to_string(),
            status: "dns_failed".into(),
            strategy: None,
            latency_ms: 0,
            detail: "DoH/DoT IP çözemedi.".into(),
        };
    };

    let (probe, _sni_off, _sni_len) = build_tls13_client_hello(domain);
    let sw = Instant::now();
    let mut tcp_ok = false;
    let mut plain_err = "Timeout";
    if let Ok(mut s) = connect_with_timeout(ip, 443, Duration::from_millis(1400)).await {
        tcp_ok = true;
        let _ = s.set_nodelay(true);
        if s.write_all(&probe).await.is_ok() {
            let mut r = [0u8; 64];
            match tokio::time::timeout(Duration::from_millis(1300), s.read(&mut r)).await {
                Ok(Ok(n)) if n > 0 && r[0] == 0x16 => {
                    return GsbWifiTargetCheck {
                        domain: domain.to_string(),
                        status: "open".into(),
                        strategy: Some("plain".into()),
                        latency_ms: sw.elapsed().as_millis() as u64,
                        detail: "Doğrudan açık.".into(),
                    };
                }
                Ok(Ok(n)) if n > 0 && r[0] == 0x15 => {
                    plain_err = "TLS Alert 0x15";
                }
                Ok(Ok(0)) => {
                    plain_err = "EOF/FIN";
                }
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionReset => {
                    plain_err = "TCP RST";
                }
                Ok(Err(_)) => {
                    plain_err = "TCP RST";
                }
                Err(_) => {
                    plain_err = "Timeout";
                }
                _ => {
                    plain_err = "Bilinmeyen yanıt";
                }
            }
        } else {
            plain_err = "TCP RST";
        }
    }

    if !tcp_ok {
        return GsbWifiTargetCheck {
            domain: domain.to_string(),
            status: "tcp_blocked".into(),
            strategy: None,
            latency_ms: 0,
            detail: "TCP 443 bağlantısı engelli veya timeout.".into(),
        };
    }

    let strategies = crate::strategies::base_strategy_order(
        IspPreset::GsbWifi, crate::config::BypassMode::Balanced, false,
    );
    let probe_ips: Vec<IpAddr> = ips_v4.iter().copied().take(2).collect();
    let deadline = Instant::now() + Duration::from_secs(12);
    for batch in strategies.chunks(3) {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            break;
        }
        let mut race = FuturesUnordered::new();
        for &strat in batch {
            let ip_list = probe_ips.clone();
            let (p_fresh, sni_off, sni_len) = build_tls13_client_hello(domain);
            race.push(async move {
                match crate::sni_proxy::try_strategy_on_ips(
                    &ip_list, 443, &p_fresh, sni_off, sni_len, strat,
                )
                .await
                {
                    crate::sni_proxy::StrategyOutcome::Connected(hit) => {
                        Some((strat, hit.latency_ms))
                    }
                    _ => None,
                }
            });
        }
        let batch_hit = tokio::time::timeout(rem, async {
            while let Some(hit) = race.next().await {
                if let Some(found) = hit {
                    return Some(found);
                }
            }
            None
        })
        .await;
        if let Ok(Some((strat, ms))) = batch_hit {
            return GsbWifiTargetCheck {
                domain: domain.to_string(),
                status: "bypassed".into(),
                strategy: Some(strat.into()),
                latency_ms: ms,
                detail: format!("{} ile 0x16 ServerHello alındı!", strat),
            };
        }
    }

    GsbWifiTargetCheck {
        domain: domain.to_string(),
        status: if plain_err == "TLS Alert 0x15" {
            "tls_alert".into()
        } else {
            "tls_unverified".into()
        },
        strategy: None,
        latency_ms: sw.elapsed().as_millis() as u64,
        detail: format!(
            "İlk IP üzerinde TLS doğrulanamadı ({}). Gerçek HTTPS bağlantısı farklı sonuç verebilir.",
            plain_err
        ),
    }
}

/// Concurrent batch diagnostic helper for Home "Popüler Siteleri Toplu Test Et" strip (max 8 domains).
pub async fn batch_test_domains(
    proxy: &Arc<SniProxy>,
    domains: &[String],
) -> Vec<crate::sni_proxy::DiagnoseResult> {
    let mut handles = Vec::new();
    for d in domains.iter().take(8) {
        let p = Arc::clone(proxy);
        let dom = d.clone();
        handles.push(tokio::spawn(async move { p.test_domain(&dom).await }));
    }
    let mut out = Vec::new();
    for h in handles {
        if let Ok(r) = h.await {
            out.push(r);
        }
    }
    out
}

/// Comprehensive ephemeral loopback self-test (ports :15353, :18443, :18080).
/// Touches ZERO live Windows DNS, Proxy, Firewall, or Service settings!
pub async fn run_self_test() -> SelfTestReport {
    LogBus::global().set_file_enabled(false);

    const DNS_PORT: u16 = 15353;
    const HTTPS_PORT: u16 = 18443;
    const PAC_PORT: u16 = 18080;

    let cfg = SieveConfig::default();
    let matcher = Arc::new(DomainMatcher::new());
    matcher.update_from_config(&cfg);
    let shield = Arc::new(ExclusionShield::default());
    let doh = Arc::new(DohClient::default());
    let strategies = Arc::new(StrategyStore::new(false));

    let dns = Arc::new(LocalDnsServer::new(
        Arc::clone(&matcher),
        Arc::clone(&shield),
        Arc::clone(&doh),
        DNS_PORT,
    ));
    dns.set_encrypt_all_dns(false);
    dns.set_auto_detect_poisoning(false);

    let proxy = Arc::new(SniProxy::new(
        Arc::clone(&matcher),
        Arc::clone(&shield),
        Arc::clone(&doh),
        Arc::clone(&strategies),
        HTTPS_PORT,
        0,
        false,
    ));

    let connect_proxy = Arc::new(crate::connect_proxy::ConnectProxy::new(
        Arc::clone(&matcher),
        Arc::clone(&shield),
        Arc::clone(&doh),
        Arc::clone(&proxy),
        PAC_PORT,
    ));
    connect_proxy.set_operation_mode(OperationMode::SmartAuto);

    let mut items = Vec::new();
    let record = |items: &mut Vec<SelfTestItem>, name: &str, ok: bool, detail: String| {
        items.push(SelfTestItem {
            name: name.to_string(),
            passed: ok,
            detail,
        });
    };

    if let Err(e) = dns.start().await {
        record(&mut items, "DNS start", false, e.to_string());
        return summarize_report(items);
    }
    if let Err(e) = proxy.start().await {
        dns.stop();
        record(&mut items, "SNI Proxy start", false, e.to_string());
        return summarize_report(items);
    }
    if let Err(e) = connect_proxy.start().await {
        proxy.stop();
        dns.stop();
        record(&mut items, "CONNECT/PAC Proxy start", false, e.to_string());
        return summarize_report(items);
    }
    tokio::time::sleep(Duration::from_millis(120)).await;

    // 1. Wildcard DNS A -> 127.0.0.1
    for h in [
        "gofile.io",
        "store99.gofile.io",
        "download1234.mediafire.com",
        "gateway.discord.gg",
        "www.roblox.com",
    ] {
        let q = build_dns_query(h, 1);
        let resp = query_udp_single(Ipv4Addr::LOCALHOST, DNS_PORT, &q, Duration::from_secs(3)).await;
        let ip = resp.as_deref().and_then(|r| parse_a_records_unfiltered(r).into_iter().next());
        record(
            &mut items,
            &format!("DNS A wildcard {}", h),
            ip == Some(Ipv4Addr::LOCALHOST),
            format!("-> {:?}", ip),
        );
    }

    // 2. UDP Passthrough: discord.media MUST NOT return 127.0.0.1!
    let vm_q = build_dns_query("voice1.discord.media", 1);
    let vm_r = dns.process_query(&vm_q, Ipv4Addr::LOCALHOST).await;
    let vm_ip = vm_r.as_deref().and_then(|r| parse_a_records_unfiltered(r).into_iter().next());
    record(
        &mut items,
        "UDP passthrough voice1.discord.media",
        vm_ip != Some(Ipv4Addr::LOCALHOST),
        format!("-> {:?}", vm_ip),
    );

    // 3. Hotspot synthetic IP check
    let hs_q = build_dns_query("discord.com", 1);
    let hs_r = dns.process_query(&hs_q, Ipv4Addr::new(192, 168, 137, 1)).await;
    let hs_ip = hs_r.as_deref().and_then(|r| parse_a_records_unfiltered(r).into_iter().next());
    record(
        &mut items,
        "Hotspot DNS synthetic IP",
        hs_ip == Some(Ipv4Addr::new(192, 168, 137, 1)),
        format!("-> {:?}", hs_ip),
    );

    // 4. AAAA (28), HTTPS (65), SVCB (64) empty NOERROR suppression
    for (label, qt) in [("AAAA(28)", 28u16), ("HTTPS(65)", 65), ("SVCB(64)", 64)] {
        let q = build_dns_query("gofile.io", qt);
        let r = query_udp_single(Ipv4Addr::LOCALHOST, DNS_PORT, &q, Duration::from_secs(3)).await;
        let ok = r
            .as_ref()
            .map(|b| b.len() >= 12 && (b[3] & 0x0F) == 0 && u16::from_be_bytes([b[6], b[7]]) == 0)
            .unwrap_or(false);
        record(
            &mut items,
            &format!("DNS {} suppression", label),
            ok,
            if ok { "ANCOUNT=0 NOERROR".into() } else { "FAIL".into() },
        );
    }

    // 5. Firefox DoH canary -> NXDOMAIN
    let canary_q = build_dns_query("use-application-dns.net", 1);
    let canary_r =
        query_udp_single(Ipv4Addr::LOCALHOST, DNS_PORT, &canary_q, Duration::from_secs(3)).await;
    let canary_ok = canary_r
        .as_ref()
        .map(|b| b.len() >= 12 && (b[3] & 0x0F) == 3)
        .unwrap_or(false);
    record(
        &mut items,
        "Firefox DoH canary NXDOMAIN",
        canary_ok,
        if canary_ok { "RCODE=3".into() } else { "FAIL".into() },
    );

    // 6. Exclusion Shield check
    for protected in ["turkiye.gov.tr", "riotgames.com"] {
        let q = build_dns_query(protected, 1);
        let r = query_udp_single(Ipv4Addr::LOCALHOST, DNS_PORT, &q, Duration::from_secs(3)).await;
        let ip = r.as_deref().and_then(|b| parse_a_records_unfiltered(b).into_iter().next());
        record(
            &mut items,
            &format!("Exclusion Shield {}", protected),
            ip.is_some() && ip != Some(Ipv4Addr::LOCALHOST),
            format!("-> {:?}", ip),
        );
    }

    // 7. Passthrough DNS (example.com)
    let pass_q = build_dns_query("example.com", 1);
    let pass_r =
        query_udp_single(Ipv4Addr::LOCALHOST, DNS_PORT, &pass_q, Duration::from_secs(3)).await;
    let pass_ip = pass_r
        .as_deref()
        .and_then(|b| parse_a_records_unfiltered(b).into_iter().next());
    record(
        &mut items,
        "DNS passthrough example.com",
        pass_ip.is_some() && pass_ip != Some(Ipv4Addr::LOCALHOST),
        format!("-> {:?}", pass_ip),
    );

    // 8. Real rustls certificate-verified E2E HTTPS through SNI Proxy (incl. TLS 1.3 HRR!)
    for h in ["discord.com", "api.gofile.io", "www.roblox.com", "www.mediafire.com"] {
        let (ok, detail) = https_probe_via_sni_proxy(HTTPS_PORT, h).await;
        let strat = strategies.get_exact(h).unwrap_or_else(|| "-".into());
        record(
            &mut items,
            &format!("HTTPS E2E SNI {} [{}]", h, strat),
            ok,
            detail,
        );
    }

    // 9. Real rustls certificate-verified E2E HTTPS through HTTP CONNECT Smart Auto-Bypass
    for h in ["discord.com", "api.gofile.io"] {
        let (ok, detail) = https_probe_via_connect_proxy(PAC_PORT, h).await;
        record(
            &mut items,
            &format!("HTTPS E2E CONNECT {}", h),
            ok,
            detail,
        );
    }

    // 10. /sieve.pac (ZERO isInNet!), /setup, /sieve.mobileconfig
    let (pac_ok, pac_body) = http_get_local(PAC_PORT, "/sieve.pac").await;
    let pac_valid = pac_ok
        && pac_body.contains("FindProxyForURL")
        && !pac_body.contains("isInNet(")
        && pac_body.contains("riotgames.com")
        && pac_body.contains("PROXY 127.0.0.1:18080; DIRECT");
    record(
        &mut items,
        "PAC /sieve.pac (no isInNet!)",
        pac_valid,
        if pac_valid {
            "Regex IP + shield + fail-open proxy".into()
        } else {
            pac_body.chars().take(80).collect()
        },
    );

    let (setup_ok, setup_body) = http_get_local(PAC_PORT, "/setup").await;
    record(
        &mut items,
        "Mobile portal GET /setup",
        setup_ok && setup_body.contains("Sieve Mobil Kurulum"),
        if setup_ok { "200 OK HTML".into() } else { "FAIL".into() },
    );

    let (mc_ok, mc_body) = http_get_local(PAC_PORT, "/sieve.mobileconfig").await;
    record(
        &mut items,
        "iOS profile GET /sieve.mobileconfig",
        mc_ok && mc_body.contains("com.apple.proxy.http.global"),
        if mc_ok { "200 OK Apple XML".into() } else { "FAIL".into() },
    );

    // 11. SSRF rejection tests (including trailing dot `localhost.`!)
    for bad in ["127.0.0.1:8080", "192.168.1.1:80", "localhost.:80"] {
        let ok = check_connect_rejected(PAC_PORT, bad).await;
        record(
            &mut items,
            &format!("SSRF reject CONNECT {}", bad),
            ok,
            if ok { "403 Forbidden".into() } else { "NOT REJECTED".into() },
        );
    }

    connect_proxy.stop();
    proxy.stop();
    dns.stop();

    summarize_report(items)
}

fn summarize_report(items: Vec<SelfTestItem>) -> SelfTestReport {
    let passed = items.iter().filter(|i| i.passed).count();
    let failed = items.len() - passed;
    SelfTestReport {
        passed,
        failed,
        items,
    }
}

pub async fn query_udp_dns_single(
    server: Ipv4Addr,
    port: u16,
    query: &[u8],
    timeout: Duration,
) -> Option<Vec<u8>> {
    query_udp_dns_single_ip(IpAddr::V4(server), port, query, timeout).await
}

pub async fn query_udp_dns_single_ip(
    server: IpAddr,
    port: u16,
    query: &[u8],
    timeout: Duration,
) -> Option<Vec<u8>> {
    let bind_addr = match server {
        IpAddr::V4(_) => "0.0.0.0:0",
        IpAddr::V6(_) => "[::]:0",
    };
    let sock = crate::net_protect::bind_protected_udp(bind_addr).await.ok()?;
    let target = SocketAddr::new(server, port);
    let mut txid = [0u8; 2];
    let _ = getrandom::getrandom(&mut txid);
    let mut q = query.to_vec();
    if q.len() >= 2 {
        q[0] = txid[0];
        q[1] = txid[1];
    }
    sock.send_to(&q, target).await.ok()?;
    let mut buf = [0u8; 4096];
    let deadline = Instant::now() + timeout;
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return None;
        }
        let (n, from) = tokio::time::timeout(rem, sock.recv_from(&mut buf))
            .await
            .ok()?
            .ok()?;
        let from_match = from == target
            || match (from.ip(), target.ip()) {
                (IpAddr::V6(v6), IpAddr::V4(v4)) => v6.to_ipv4_mapped() == Some(v4) && from.port() == port,
                _ => false,
            };
        if n >= 12 && from_match && buf[0..2] == txid && (buf[2] & 0x80) != 0 {
            // The caller may forward this reply: a client drops one that lacks its own ID.
            if query.len() >= 2 {
                buf[..2].copy_from_slice(&query[..2]);
            }
            return Some(buf[..n].to_vec());
        }
    }
}

async fn query_udp_single(
    server: Ipv4Addr,
    port: u16,
    query: &[u8],
    timeout: Duration,
) -> Option<Vec<u8>> {
    query_udp_dns_single(server, port, query, timeout).await
}

fn make_tls_connector() -> TlsConnector {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("safe TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(cfg))
}

async fn https_probe_via_sni_proxy(port: u16, host: &str) -> (bool, String) {
    let res = tokio::time::timeout(Duration::from_secs(7), async {
        let tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(|e| e.to_string())?;
        do_tls_head(tcp, host).await
    })
    .await;
    match res {
        Ok(Ok(line)) => (line.starts_with("HTTP/"), line),
        Ok(Err(e)) => (false, e),
        Err(_) => (false, "timeout".into()),
    }
}

async fn https_probe_via_connect_proxy(port: u16, host: &str) -> (bool, String) {
    let res = tokio::time::timeout(Duration::from_secs(8), async {
        let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(|e| e.to_string())?;
        let req = format!(
            "CONNECT {}:443 HTTP/1.1\r\nHost: {}:443\r\n\r\n",
            host, host
        );
        tcp.write_all(req.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        let mut ack = [0u8; 256];
        let n = tcp.read(&mut ack).await.map_err(|e| e.to_string())?;
        let ack_text = String::from_utf8_lossy(&ack[..n]);
        if !ack_text.starts_with("HTTP/1.1 200") {
            return Err(format!("CONNECT failed: {}", ack_text.trim()));
        }
        do_tls_head(tcp, host).await
    })
    .await;
    match res {
        Ok(Ok(line)) => (line.starts_with("HTTP/"), line),
        Ok(Err(e)) => (false, e),
        Err(_) => (false, "timeout".into()),
    }
}

async fn do_tls_head(tcp: TcpStream, host: &str) -> Result<String, String> {
    let connector = make_tls_connector();
    let server_name = rustls_pki_types::ServerName::try_from(host.to_string())
        .map_err(|e| format!("invalid SNI: {}", e))?;
    let mut tls = connector
        .connect(server_name, tcp)
        .await
        .map_err(|e| format!("TLS error: {}", e))?;

    let req = format!(
        "HEAD / HTTP/1.1\r\nHost: {}\r\nUser-Agent: SieveSelfTest/1.0\r\nConnection: close\r\n\r\n",
        host
    );
    tls.write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    tls.flush().await.map_err(|e| e.to_string())?;

    let mut buf = [0u8; 1024];
    let n = tls.read(&mut buf).await.map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("empty response".into());
    }
    let text = String::from_utf8_lossy(&buf[..n]);
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

async fn http_get_local(port: u16, path: &str) -> (bool, String) {
    let res = tokio::time::timeout(Duration::from_secs(3), async {
        let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            path, port
        );
        tcp.write_all(req.as_bytes()).await?;
        let mut body = String::new();
        tcp.read_to_string(&mut body).await?;
        Ok::<String, std::io::Error>(body)
    })
    .await;
    match res {
        Ok(Ok(s)) => (s.starts_with("HTTP/1.1 200"), s),
        Ok(Err(e)) => (false, e.to_string()),
        Err(_) => (false, "timeout".into()),
    }
}

async fn check_connect_rejected(port: u16, target: &str) -> bool {
    let res = tokio::time::timeout(Duration::from_secs(3), async {
        let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        let req = format!("CONNECT {} HTTP/1.1\r\nHost: {}\r\n\r\n", target, target);
        tcp.write_all(req.as_bytes()).await?;
        let mut buf = [0u8; 256];
        let n = tcp.read(&mut buf).await?;
        Ok::<String, std::io::Error>(String::from_utf8_lossy(&buf[..n]).to_string())
    })
    .await;
    matches!(res, Ok(Ok(s)) if s.contains("403"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordDiagStep {
    pub id: String,
    pub label: String,
    pub target: String,
    pub ok: bool,
    pub status: String,
    pub strategy: Option<String>,
    pub latency_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordDiagResult {
    pub all_ok: bool,
    pub recommend_bridge: bool,
    pub summary: String,
    pub elapsed_ms: u64,
    pub steps: Vec<DiscordDiagStep>,
}

/// Step-by-step Discord Diagnostics (DNS -> Web/API -> Gateway -> CDN -> Desktop Updater).
/// Read-only and zero child processes.
pub async fn run_discord_diagnostics(doh: &Arc<DohClient>) -> DiscordDiagResult {
    let start = Instant::now();

    let dns_fut = {
        let doh_c = Arc::clone(doh);
        async move {
            let sw = Instant::now();
            let v4 = doh_c.resolve_a("discord.com", true).await;
            let v6 = if v4.is_empty() {
                doh_c.resolve_aaaa("discord.com", true).await
            } else {
                Vec::new()
            };
            let ms = sw.elapsed().as_millis() as u64;
            if let Some(ip) = v4.first() {
                DiscordDiagStep {
                    id: "dns".into(),
                    label: "DNS Çözümleme (DoH)".into(),
                    target: "discord.com".into(),
                    ok: true,
                    status: "Açık".into(),
                    strategy: Some("DoH".into()),
                    latency_ms: ms,
                    detail: format!("IPv4: {} ({} adet kayıt · {} ms)", ip, v4.len(), ms),
                }
            } else if let Some(ip) = v6.first() {
                DiscordDiagStep {
                    id: "dns".into(),
                    label: "DNS Çözümleme (DoH)".into(),
                    target: "discord.com".into(),
                    ok: true,
                    status: "Açık (IPv6)".into(),
                    strategy: Some("DoH".into()),
                    latency_ms: ms,
                    detail: format!("IPv6: {} ({} ms)", ip, ms),
                }
            } else {
                DiscordDiagStep {
                    id: "dns".into(),
                    label: "DNS Çözümleme (DoH)".into(),
                    target: "discord.com".into(),
                    ok: false,
                    status: "Başarısız".into(),
                    strategy: None,
                    latency_ms: ms,
                    detail: "DoH üzerinden discord.com IP adresi çözülemedi.".into(),
                }
            }
        }
    };

    let make_tls_probe = |id: &'static str, label: &'static str, host: &'static str| {
        let doh_c = Arc::clone(doh);
        async move {
            let store = Arc::new(StrategyStore::new(false));
            let matcher = Arc::new(DomainMatcher::new());
            let shield = Arc::new(ExclusionShield::default());
            let proxy = SniProxy::new(matcher, shield, doh_c, store, 0, 0, false);
            let r = proxy.test_domain(host).await;
            DiscordDiagStep {
                id: id.into(),
                label: label.into(),
                target: host.into(),
                ok: r.success,
                status: r.status,
                strategy: r.strategy,
                latency_ms: r.latency_ms,
                detail: r.detail,
            }
        }
    };

    let web_fut = make_tls_probe("web_api", "Web & API", "discord.com");
    let gw_fut = make_tls_probe("gateway", "Gateway (Mesaj/Ses)", "gateway.discord.gg");
    let cdn_fut = make_tls_probe("cdn", "Medya & CDN", "cdn.discordapp.com");

    let updater_fut = {
        let doh_c = Arc::clone(doh);
        async move {
            let (ok, code, ms, detail) =
                crate::discord_bridge::probe_discord_updater(&doh_c).await;
            DiscordDiagStep {
                id: "updater".into(),
                label: "Masaüstü Güncelleyici".into(),
                target: "discord.com/api/updates/stable".into(),
                ok,
                status: if ok {
                    format!("HTTP {}", code.unwrap_or(200))
                } else {
                    "Engelli / Hata".into()
                },
                strategy: if ok { Some("tls13+tlsrec".into()) } else { None },
                latency_ms: ms,
                detail,
            }
        }
    };

    let (dns, web, gw, cdn, updater) =
        tokio::join!(dns_fut, web_fut, gw_fut, cdn_fut, updater_fut);

    let steps = vec![dns, web, gw, cdn, updater];
    let dns_ok = steps[0].ok;
    let web_ok = steps[1].ok;
    let gw_ok = steps[2].ok;
    let cdn_ok = steps[3].ok;
    let upd_ok = steps[4].ok;
    let all_ok = dns_ok && web_ok && gw_ok && cdn_ok && upd_ok;

    // Recommend the bridge if updater works via TLS 1.3 + DPI bypass (which helps desktop updater
    // whenever ISP DPI blocks Discord's older TLS 1.2 updater.node handshake) or if web works while
    // plain Discord desktop updater commonly stalls.
    let web_needed_bypass = steps[1]
        .strategy
        .as_deref()
        .map(|s| s != "plain")
        .unwrap_or(false);
    let recommend_bridge = (web_ok && web_needed_bypass) || (web_ok && !upd_ok);

    let summary = if !dns_ok {
        "DoH çözümlemesi başarısız. Farklı bir DoH sağlayıcı (Cloudflare / Google) seçin veya internet bağlantınızı kontrol edin.".into()
    } else if all_ok && web_needed_bypass {
        "Tüm Discord aşamaları Sieve DPI bypass ile açılıyor! Masaüstü uygulaması 'Checking for updates' ekranında takılıyorsa Discord Güncelleme Köprüsü'nü açın.".into()
    } else if all_ok {
        "Tüm Discord aşamaları (DNS, Web/API, Gateway, CDN ve Güncelleyici) sorunsuz erişilebilir.".into()
    } else if web_ok && !upd_ok {
        "Tarayıcı/Web açılıyor ancak Masaüstü Güncelleyici uç noktası yanıt vermiyor. Discord Güncelleme Köprüsü'nü veya Tünel Modu'nu deneyin.".into()
    } else if !web_ok && !gw_ok {
        "Discord TLS bağlantısı hattınızda sert şekilde engelleniyor. 'Güçlü' bypass modunu veya Eduroam/Tünel Modu'nu (VLESS/SOCKS5) kullanın.".into()
    } else {
        "Bazı Discord bileşenleri (Gateway veya CDN) engelli görünüyor. Eksik CDN taraması yapın veya Sieve korumasını başlatın.".into()
    };

    DiscordDiagResult {
        all_ok,
        recommend_bridge,
        summary,
        elapsed_ms: start.elapsed().as_millis() as u64,
        steps,
    }
}

// ---------------------------------------------------------------------------
// 27 DNS Speed Benchmark (DoT :853)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsBenchmarkItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub ip: String,
    pub dot_host: String,
    pub doh_url: String,
    pub provider_id: String,
    pub ok: bool,
    pub median_ms: u64,
    pub min_ms: u64,
    pub avg_ms: u64,
    pub max_ms: u64,
    pub success_count: u8,
    pub total_count: u8,
}

struct DnsBenchProfile {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    ip: &'static str,
    dot_host: &'static str,
    doh_url: &'static str,
    provider_id: &'static str,
}

const DNS_BENCHMARK_PROFILES: &[DnsBenchProfile] = &[
    DnsBenchProfile { id: "cloudflare", name: "Cloudflare", category: "fast", ip: "1.1.1.1", dot_host: "one.one.one.one", doh_url: "https://1.1.1.1/dns-query", provider_id: "cloudflare" },
    DnsBenchProfile { id: "cloudflare_sec", name: "Cloudflare Security", category: "security", ip: "1.1.1.2", dot_host: "security.cloudflare-dns.com", doh_url: "https://security.cloudflare-dns.com/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "cloudflare_family", name: "Cloudflare Family", category: "family", ip: "1.1.1.3", dot_host: "family.cloudflare-dns.com", doh_url: "https://family.cloudflare-dns.com/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "google", name: "Google Public DNS", category: "fast", ip: "8.8.8.8", dot_host: "dns.google", doh_url: "https://8.8.8.8/dns-query", provider_id: "google" },
    DnsBenchProfile { id: "google_2", name: "Google Secondary", category: "fast", ip: "8.8.4.4", dot_host: "dns.google", doh_url: "https://8.8.4.4/dns-query", provider_id: "google" },
    DnsBenchProfile { id: "adguard_unfiltered", name: "AdGuard Unfiltered", category: "privacy", ip: "94.140.14.140", dot_host: "unfiltered.adguard-dns.com", doh_url: "https://94.140.14.140/dns-query", provider_id: "ad_guard" },
    DnsBenchProfile { id: "adguard_adblock", name: "AdGuard AdBlock", category: "adblock", ip: "94.140.14.14", dot_host: "dns.adguard-dns.com", doh_url: "https://94.140.14.14/dns-query", provider_id: "ad_guard_ad_block" },
    DnsBenchProfile { id: "adguard_family", name: "AdGuard Family", category: "family", ip: "94.140.14.15", dot_host: "family.adguard-dns.com", doh_url: "https://family.adguard-dns.com/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "quad9", name: "Quad9 Security", category: "security", ip: "9.9.9.9", dot_host: "dns.quad9.net", doh_url: "https://dns.quad9.net/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "quad9_ecs", name: "Quad9 ECS", category: "security", ip: "9.9.9.11", dot_host: "dns11.quad9.net", doh_url: "https://dns11.quad9.net/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "quad9_unsecured", name: "Quad9 Unfiltered", category: "fast", ip: "9.9.9.10", dot_host: "dns10.quad9.net", doh_url: "https://dns10.quad9.net/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "opendns", name: "Cisco OpenDNS", category: "security", ip: "208.67.222.222", dot_host: "dns.opendns.com", doh_url: "https://208.67.222.222/dns-query", provider_id: "open_dns" },
    DnsBenchProfile { id: "opendns_family", name: "OpenDNS FamilyShield", category: "family", ip: "208.67.222.123", dot_host: "familyshield.opendns.com", doh_url: "https://doh.familyshield.opendns.com/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "mullvad", name: "Mullvad DNS", category: "privacy", ip: "194.242.2.2", dot_host: "dns.mullvad.net", doh_url: "https://dns.mullvad.net/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "mullvad_adblock", name: "Mullvad AdBlock", category: "adblock", ip: "194.242.2.3", dot_host: "adblock.dns.mullvad.net", doh_url: "https://adblock.dns.mullvad.net/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "mullvad_base", name: "Mullvad Base", category: "adblock", ip: "194.242.2.4", dot_host: "base.dns.mullvad.net", doh_url: "https://base.dns.mullvad.net/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "controld_p0", name: "Control D Unfiltered", category: "fast", ip: "76.76.2.0", dot_host: "p0.freedns.controld.com", doh_url: "https://freedns.controld.com/p0", provider_id: "custom" },
    DnsBenchProfile { id: "controld_p1", name: "Control D Malware", category: "security", ip: "76.76.2.1", dot_host: "p1.freedns.controld.com", doh_url: "https://freedns.controld.com/p1", provider_id: "custom" },
    DnsBenchProfile { id: "controld_p2", name: "Control D AdBlock", category: "adblock", ip: "76.76.2.2", dot_host: "p2.freedns.controld.com", doh_url: "https://freedns.controld.com/p2", provider_id: "custom" },
    DnsBenchProfile { id: "nextdns", name: "NextDNS Anycast", category: "privacy", ip: "45.90.28.0", dot_host: "dns.nextdns.io", doh_url: "https://dns.nextdns.io", provider_id: "custom" },
    DnsBenchProfile { id: "cleanbrowsing_sec", name: "CleanBrowsing Security", category: "security", ip: "185.228.168.9", dot_host: "security-filter-dns.cleanbrowsing.org", doh_url: "https://doh.cleanbrowsing.org/doh/security-filter/", provider_id: "custom" },
    DnsBenchProfile { id: "cleanbrowsing_fam", name: "CleanBrowsing Family", category: "family", ip: "185.228.168.168", dot_host: "family-filter-dns.cleanbrowsing.org", doh_url: "https://doh.cleanbrowsing.org/doh/family-filter/", provider_id: "custom" },
    DnsBenchProfile { id: "dnssb", name: "DNS.SB", category: "privacy", ip: "185.222.222.222", dot_host: "dot.sb", doh_url: "https://doh.dns.sb/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "dns0", name: "dns0.eu (EU)", category: "privacy", ip: "193.110.81.0", dot_host: "dns0.eu", doh_url: "https://dns0.eu", provider_id: "custom" },
    DnsBenchProfile { id: "cira", name: "CIRA Canadian Shield", category: "privacy", ip: "149.112.121.10", dot_host: "private.canadianshield.cira.ca", doh_url: "https://private.canadianshield.cira.ca/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "libredns", name: "LibreDNS", category: "privacy", ip: "116.202.176.26", dot_host: "dot.libredns.gr", doh_url: "https://doh.libredns.gr/dns-query", provider_id: "custom" },
    DnsBenchProfile { id: "uncensored", name: "UncensoredDNS", category: "privacy", ip: "91.239.100.100", dot_host: "anycast.censurfridns.dk", doh_url: "https://anycast.uncensoreddns.org/dns-query", provider_id: "custom" },
];

async fn probe_dot_once(
    connector: &TlsConnector,
    ip: IpAddr,
    dot_host: &str,
    query: &[u8],
) -> Option<u64> {
    let start = Instant::now();
    let tcp = connect_with_timeout(ip, 853, Duration::from_millis(1600)).await.ok()?;
    let _ = tcp.set_nodelay(true);
    let server_name = rustls_pki_types::ServerName::try_from(dot_host.to_string()).ok()?;
    let mut tls = tokio::time::timeout(
        Duration::from_millis(1800),
        connector.connect(server_name, tcp),
    )
    .await
    .ok()?
    .ok()?;
    let mut framed = Vec::with_capacity(2 + query.len());
    framed.extend_from_slice(&(query.len() as u16).to_be_bytes());
    framed.extend_from_slice(query);
    tokio::time::timeout(Duration::from_millis(1500), async {
        tls.write_all(&framed).await?;
        tls.flush().await?;
        let mut len_buf = [0u8; 2];
        tls.read_exact(&mut len_buf).await?;
        let rlen = u16::from_be_bytes(len_buf) as usize;
        if rlen < 12 || rlen > 4096 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "bad dns len"));
        }
        let mut resp = vec![0u8; rlen];
        tls.read_exact(&mut resp).await?;
        Ok::<(), std::io::Error>(())
    })
    .await
    .ok()?
    .ok()?;
    Some(start.elapsed().as_millis().max(1) as u64)
}

pub async fn run_dns_benchmark() -> Vec<DnsBenchmarkItem> {
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls_cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("rustls versions")
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = Arc::new(TlsConnector::from(Arc::new(tls_cfg)));
    let query = Arc::new(build_dns_query("cloudflare.com", 1));

    let mut futs = FuturesUnordered::new();
    for p in DNS_BENCHMARK_PROFILES {
        let conn = Arc::clone(&connector);
        let q = Arc::clone(&query);
        futs.push(async move {
            let ip: IpAddr = p.ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)));
            let mut samples = Vec::with_capacity(3);
            for _ in 0..3 {
                if let Some(ms) = probe_dot_once(&conn, ip, p.dot_host, &q).await {
                    samples.push(ms);
                }
            }
            samples.sort_unstable();
            let ok = !samples.is_empty();
            let min_ms = samples.first().copied().unwrap_or(0);
            let max_ms = samples.last().copied().unwrap_or(0);
            let median_ms = if samples.is_empty() {
                0
            } else {
                samples[samples.len() / 2]
            };
            let avg_ms = if samples.is_empty() {
                0
            } else {
                samples.iter().sum::<u64>() / samples.len() as u64
            };
            DnsBenchmarkItem {
                id: p.id.to_string(),
                name: p.name.to_string(),
                category: p.category.to_string(),
                ip: p.ip.to_string(),
                dot_host: p.dot_host.to_string(),
                doh_url: p.doh_url.to_string(),
                provider_id: p.provider_id.to_string(),
                ok,
                median_ms,
                min_ms,
                avg_ms,
                max_ms,
                success_count: samples.len() as u8,
                total_count: 3,
            }
        });
    }

    let mut out = Vec::with_capacity(DNS_BENCHMARK_PROFILES.len());
    while let Some(item) = futs.next().await {
        out.push(item);
    }
    out.sort_by(|a, b| {
        b.ok.cmp(&a.ok)
            .then_with(|| a.median_ms.cmp(&b.median_ms))
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

// ---------------------------------------------------------------------------
// Local DNS Leak Test (bash.ws)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsLeakServerItem {
    pub ip: String,
    pub country: String,
    pub asn: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsLeakTestResult {
    pub ok: bool,
    pub extended: bool,
    pub client_ip: String,
    pub client_country: String,
    pub client_asn: String,
    pub dns_servers: Vec<DnsLeakServerItem>,
    pub conclusion: String,
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

pub async fn run_dns_leak_test(extended: bool) -> DnsLeakTestResult {
    let start = Instant::now();
    let mut rnd = [0u8; 4];
    let _ = getrandom::getrandom(&mut rnd);
    let test_id: u32 = 100_000 + (u32::from_be_bytes(rnd) % 899_999);
    let probe_count = if extended { 24usize } else { 6usize };

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("SieveNetTools/1.0")
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return DnsLeakTestResult {
                ok: false,
                extended,
                client_ip: String::new(),
                client_country: String::new(),
                client_asn: String::new(),
                dns_servers: Vec::new(),
                conclusion: String::new(),
                error: Some(e.to_string()),
                elapsed_ms: start.elapsed().as_millis() as u64,
            };
        }
    };

    // Trigger system DNS lookups to <idx>.<test_id>.bash.ws in parallel
    let mut probe_futs = FuturesUnordered::new();
    for i in 1..=probe_count {
        let host = format!("{}.{}.bash.ws:80", i, test_id);
        probe_futs.push(async move {
            let _ = tokio::time::timeout(
                Duration::from_millis(2500),
                tokio::net::lookup_host(host),
            )
            .await;
        });
    }
    while probe_futs.next().await.is_some() {}

    // Fetch observed resolvers from fixed trusted endpoint https://bash.ws (capped at 64 KiB)
    let url = format!("https://bash.ws/dnsleak/test/{}?json", test_id);
    let body = match client.get(&url).send().await {
        Ok(resp) => match resp.bytes().await {
            Ok(b) if b.len() <= 64 * 1024 => String::from_utf8_lossy(&b).into_owned(),
            Ok(_) => {
                return DnsLeakTestResult {
                    ok: false,
                    extended,
                    client_ip: String::new(),
                    client_country: String::new(),
                    client_asn: String::new(),
                    dns_servers: Vec::new(),
                    conclusion: String::new(),
                    error: Some("Response too large".into()),
                    elapsed_ms: start.elapsed().as_millis() as u64,
                };
            }
            Err(e) => {
                return DnsLeakTestResult {
                    ok: false,
                    extended,
                    client_ip: String::new(),
                    client_country: String::new(),
                    client_asn: String::new(),
                    dns_servers: Vec::new(),
                    conclusion: String::new(),
                    error: Some(e.to_string()),
                    elapsed_ms: start.elapsed().as_millis() as u64,
                };
            }
        },
        Err(e) => {
            return DnsLeakTestResult {
                ok: false,
                extended,
                client_ip: String::new(),
                client_country: String::new(),
                client_asn: String::new(),
                dns_servers: Vec::new(),
                conclusion: String::new(),
                error: Some(e.to_string()),
                elapsed_ms: start.elapsed().as_millis() as u64,
            };
        }
    };

    let arr: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap_or_default();
    let mut client_ip = String::new();
    let mut client_country = String::new();
    let mut client_asn = String::new();
    let mut dns_servers = Vec::new();
    let mut conclusion = String::new();

    for entry in arr {
        let typ = entry.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let ip = entry.get("ip").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let country = entry.get("country_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let asn = entry.get("asn").and_then(|v| v.as_str()).unwrap_or("").to_string();
        match typ {
            "ip" => {
                client_ip = ip;
                client_country = country;
                client_asn = asn;
            }
            "dns" if !ip.is_empty() => {
                if !dns_servers.iter().any(|s: &DnsLeakServerItem| s.ip == ip) {
                    dns_servers.push(DnsLeakServerItem { ip, country, asn });
                }
            }
            "conclusion" => {
                conclusion = ip;
            }
            _ => {}
        }
    }

    DnsLeakTestResult {
        ok: true,
        extended,
        client_ip,
        client_country,
        client_asn,
        dns_servers,
        conclusion,
        error: None,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

// ---------------------------------------------------------------------------
// Public Wi-Fi Security Audit (DNS Hijack + TLS MITM) — Shared Core
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiSecurityAuditResult {
    pub risk_level: String, // "safe" | "caution" | "danger"
    pub dns_hijack_detected: bool,
    pub dns_detail: String,
    pub tls_mitm_detected: bool,
    pub tls_detail: String,
    pub current_ssid: Option<String>,
    pub summary: String,
    pub elapsed_ms: u64,
}

enum AuditTlsOutcome {
    Valid,
    Mitm(String),
    Unreachable,
}

async fn audit_probe_tls_ip(ip: IpAddr, host: &str) -> AuditTlsOutcome {
    let Ok(tcp) = connect_with_timeout(ip, 443, Duration::from_secs(3)).await else {
        return AuditTlsOutcome::Unreachable;
    };
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("rustls versions")
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(cfg));
    let Ok(server_name) = rustls_pki_types::ServerName::try_from(host.to_string()) else {
        return AuditTlsOutcome::Unreachable;
    };
    match tokio::time::timeout(Duration::from_secs(4), connector.connect(server_name, tcp)).await {
        Ok(Ok(_)) => AuditTlsOutcome::Valid,
        Ok(Err(e)) => {
            let msg = e.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("invalid")
                || lower.contains("certificate")
                || lower.contains("unknown issuer")
                || lower.contains("not valid for name")
                || lower.contains("expired")
            {
                AuditTlsOutcome::Mitm(msg)
            } else {
                AuditTlsOutcome::Unreachable
            }
        }
        Err(_) => AuditTlsOutcome::Unreachable,
    }
}

async fn audit_probe_tls(doh: &DohClient, host: &str) -> AuditTlsOutcome {
    let ip = match doh.resolve_a(host, false).await.into_iter().next() {
        Some(v4) => IpAddr::V4(v4),
        None => return AuditTlsOutcome::Unreachable,
    };
    audit_probe_tls_ip(ip, host).await
}

pub async fn run_wifi_security_audit(
    doh: &Arc<DohClient>,
    local_dns_override: Vec<Ipv4Addr>,
    current_ssid: Option<String>,
) -> WifiSecurityAuditResult {
    let sw = Instant::now();
    #[cfg(windows)]
    let local_dns = if local_dns_override.is_empty() {
        tokio::task::spawn_blocking(win_net::collect_dhcp_v4_dns)
            .await
            .unwrap_or_default()
    } else {
        local_dns_override
    };
    #[cfg(not(windows))]
    let local_dns = local_dns_override;

    let (health, tls_cf, tls_bank) = tokio::join!(
        run_health_scan_with_sys_dns(doh, local_dns.clone()),
        audit_probe_tls(doh, "cloudflare.com"),
        audit_probe_tls(doh, "www.garantibbva.com.tr"),
    );

    let mut dns_hijack = health.isp_dns_poisoned;
    let mut tls_mitm = false;
    let mut mitm_notes: Vec<String> = Vec::new();
    let mut dns_detail = if local_dns.is_empty() {
        "Yerel ağ DNS sunucusu okunamadı; Sieve tüm sorguları şifreli DoH ile koruyor.".into()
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
                doh.resolve_a(target, true),
            );
            if let Some(resp) = udp_res {
                let rcode = resp.get(3).map(|b| b & 0x0F).unwrap_or(0);
                let udp_ips = parse_a_records_unfiltered(&resp);
                let poisoned_addr = udp_ips
                    .iter()
                    .any(|ip| !crate::doh::is_public_routable_ipv4(*ip));
                if poisoned_addr || (rcode == 3 && !doh_ips.is_empty()) {
                    dns_hijack = true;
                    dns_detail = format!(
                        "Yerel ağ DNS ({}) {} için müdahaleli/sahte yanıt döndü! Sieve şifreli DoH ile koruyor.",
                        dns_ip, target
                    );
                } else if !doh_ips.is_empty() {
                    for ip in udp_ips.into_iter().filter(|i| !doh_ips.contains(i)).take(1) {
                        if let AuditTlsOutcome::Mitm(msg) =
                            audit_probe_tls_ip(IpAddr::V4(ip), target).await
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

    let tls_detail = match (&tls_cf, &tls_bank) {
        (AuditTlsOutcome::Mitm(msg), _) => {
            tls_mitm = true;
            format!("TEHLİKE: Sahte TLS sertifikası (MITM) algılandı! ({msg})")
        }
        (_, AuditTlsOutcome::Mitm(msg)) => {
            tls_mitm = true;
            format!("TEHLİKE: Banka TLS sertifikasında MITM algılandı! ({msg})")
        }
        _ if tls_mitm => format!(
            "TEHLİKE: Yerel DNS yönlendirmesi sahte TLS sertifikasına çıktı! ({})",
            mitm_notes.join("; ")
        ),
        (AuditTlsOutcome::Valid, AuditTlsOutcome::Valid) => {
            "Cloudflare ve Türk bankası TLS sertifika zincirleri doğrulandı (MITM yok).".into()
        }
        (AuditTlsOutcome::Valid, AuditTlsOutcome::Unreachable)
        | (AuditTlsOutcome::Unreachable, AuditTlsOutcome::Valid) => {
            "TLS sertifika zinciri doğrulandı (MITM bulgusu yok).".into()
        }
        (AuditTlsOutcome::Unreachable, AuditTlsOutcome::Unreachable) => {
            "TLS doğrulama uç noktalarına ulaşılamadı (captive portal veya internet kesintisi olabilir).".into()
        }
    };

    let (risk_level, summary) = if tls_mitm {
        (
            "danger".into(),
            "Bu ağda HTTPS araya girme (MITM) şüphesi var! Hassas işlemler için tünel veya güvenli ağ kullanın.".into(),
        )
    } else if dns_hijack {
        (
            "caution".into(),
            "Ağ DNS müdahalesi yapıyor ancak Sieve Şifreli DoH aktif; güvenle devam edebilirsiniz.".into(),
        )
    } else if local_dns.is_empty() {
        (
            "caution".into(),
            "Yerel DNS sunucusu okunamadı (tam DNS denetimi yapılamadı). Sieve şifreli DoH aktif.".into(),
        )
    } else {
        (
            "safe".into(),
            "Ağ temiz görünüyor. Şifreli DoH ve sertifika doğrulaması sağlıklı.".into(),
        )
    };

    WifiSecurityAuditResult {
        risk_level,
        dns_hijack_detected: dns_hijack,
        dns_detail,
        tls_mitm_detected: tls_mitm,
        tls_detail,
        current_ssid,
        summary,
        elapsed_ms: sw.elapsed().as_millis() as u64,
    }
}

// ---------------------------------------------------------------------------
// 7-Day Daily Stats Store (Bypass + AdBlock)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyStatEntry {
    pub date: String, // YYYY-MM-DD
    pub bypassed: u64,
    pub ads_blocked: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct DailyStatsFile {
    days: Vec<DailyStatEntry>,
}

pub struct DailyStatsStore {
    inner: std::sync::Mutex<DailyStatsState>,
}

struct DailyStatsState {
    days: Vec<DailyStatEntry>,
    last_bypass_total: u64,
    last_ads_total: u64,
    last_saved: Instant,
}

impl DailyStatsStore {
    pub fn load() -> Self {
        let path = crate::paths::AppPaths::get().data_dir.join("daily-stats.json");
        let days = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<DailyStatsFile>(&s).ok())
            .map(|f| f.days)
            .unwrap_or_default();
        Self {
            inner: std::sync::Mutex::new(DailyStatsState {
                days,
                last_bypass_total: 0,
                last_ads_total: 0,
                last_saved: Instant::now() - Duration::from_secs(60),
            }),
        }
    }

    pub fn record_totals(&self, bypassed_total: u64, ads_total: u64) {
        let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let d_bypass = bypassed_total.saturating_sub(st.last_bypass_total);
        let d_ads = ads_total.saturating_sub(st.last_ads_total);
        st.last_bypass_total = bypassed_total;
        st.last_ads_total = ads_total;
        if d_bypass == 0 && d_ads == 0 {
            return;
        }
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if let Some(entry) = st.days.iter_mut().find(|e| e.date == today) {
            entry.bypassed = entry.bypassed.saturating_add(d_bypass);
            entry.ads_blocked = entry.ads_blocked.saturating_add(d_ads);
        } else {
            st.days.push(DailyStatEntry {
                date: today,
                bypassed: d_bypass,
                ads_blocked: d_ads,
            });
            st.days.sort_by(|a, b| a.date.cmp(&b.date));
            if st.days.len() > 14 {
                let drop_n = st.days.len() - 14;
                st.days.drain(..drop_n);
            }
        }
        if st.last_saved.elapsed() >= Duration::from_secs(15) {
            st.last_saved = Instant::now();
            let file = DailyStatsFile { days: st.days.clone() };
            drop(st);
            if let Ok(json) = serde_json::to_string_pretty(&file) {
                let path = crate::paths::AppPaths::get().data_dir.join("daily-stats.json");
                let _ = crate::paths::atomic_write_string(&path, &json);
            }
        }
    }

    pub fn last_7_days(&self) -> Vec<DailyStatEntry> {
        let st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let today = chrono::Local::now().date_naive();
        let mut out = Vec::with_capacity(7);
        for offset in (0..7).rev() {
            let d = today - chrono::Duration::days(offset);
            let key = d.format("%Y-%m-%d").to_string();
            if let Some(found) = st.days.iter().find(|e| e.date == key) {
                out.push(found.clone());
            } else {
                out.push(DailyStatEntry {
                    date: key,
                    bypassed: 0,
                    ads_blocked: 0,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn udp_dns_reply_carries_the_callers_id() {
        let server = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = server.local_addr().unwrap();
        tokio::spawn(async move {
            let mut buf = [0u8; 512];
            let (n, from) = server.recv_from(&mut buf).await.unwrap();
            buf[2] |= 0x80;
            server.send_to(&buf[..n], from).await.unwrap();
        });
        let query = [0x12, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, b'a', 0, 0, 1, 0, 1];
        let reply = query_udp_dns_single_ip(addr.ip(), addr.port(), &query, Duration::from_secs(2))
            .await
            .unwrap();
        assert_eq!(reply[..2], query[..2]);
    }
}
