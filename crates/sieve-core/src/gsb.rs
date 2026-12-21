//! GSBWiFi setup. Only the settings owned by the profile are restored on exit.
use crate::config::{BypassMode, DohProvider, IspPreset, OperationMode, SieveConfig};
use crate::doh::{build_dns_query, endpoints_for_provider, parse_a_records, DohClient, DOT_ENDPOINTS};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GsbRestore {
    isp: IspPreset,
    mode: OperationMode,
    bypass: BypassMode,
    provider: DohProvider,
    #[serde(default)]
    preference: Option<DnsChoice>,
    dot: bool,
    proxy: bool,
    pac: bool,
    skip_dns: bool,
    pub was_running: bool,
}

impl SieveConfig {
    pub fn enable_gsb(&mut self, provider: DohProvider, running: bool) {
        self.gsb_restore.get_or_insert(GsbRestore {
            isp: self.isp_preset,
            mode: self.operation_mode,
            bypass: self.bypass_mode,
            provider: self.doh_provider,
            preference: self.gsb_dns_preference,
            dot: self.enable_dot_fallback,
            proxy: self.enable_connect_pac_proxy,
            pac: self.configure_system_pac,
            skip_dns: self.skip_system_dns,
            was_running: running,
        });
        self.isp_preset = IspPreset::GsbWifi;
        self.operation_mode = OperationMode::SmartAuto;
        self.bypass_mode = BypassMode::Balanced;
        self.doh_provider = provider;
        self.gsb_dns_preference = None;
        self.enable_dot_fallback = true;
        self.enable_connect_pac_proxy = true;
        self.configure_system_pac = true;
        self.skip_system_dns = true;
        self.ui_prefs.onboarding_completed = true;
    }

    pub fn restore_gsb(&mut self) -> Result<bool, String> {
        let old = self
            .gsb_restore
            .take()
            .ok_or("GSBWiFi profili kurulu değil.")?;
        self.isp_preset = old.isp;
        self.operation_mode = old.mode;
        self.bypass_mode = old.bypass;
        self.doh_provider = old.provider;
        self.gsb_dns_preference = old.preference;
        self.enable_dot_fallback = old.dot;
        self.enable_connect_pac_proxy = old.proxy;
        self.configure_system_pac = old.pac;
        self.skip_system_dns = old.skip_dns;
        Ok(old.was_running)
    }
}

// Prefer three successes to an intermittently fast resolver. With one timeout,
// the upper sample is the median of the three attempts.
fn rank(samples: &mut [u64]) -> Option<(usize, u64)> {
    if samples.len() < 2 {
        return None;
    }
    samples.sort_unstable();
    Some((3 - samples.len(), samples[1]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport { Primary, Secondary, Dot }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsChoice {
    pub provider: DohProvider,
    pub transport: Transport,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Endpoint {
    Https(&'static str),
    Tls(&'static str, &'static str),
}

impl DnsChoice {
    pub(crate) fn endpoint(self) -> Option<Endpoint> {
        let dot_index = match self.provider {
            DohProvider::Cloudflare => 0,
            DohProvider::Google => 1,
            DohProvider::AdGuard => 2,
            _ => return None,
        };
        match self.transport {
            Transport::Primary => Some(Endpoint::Https(endpoints_for_provider(self.provider)[0])),
            Transport::Secondary => Some(Endpoint::Https(endpoints_for_provider(self.provider)[1])),
            Transport::Dot => {
                let (addr, sni) = DOT_ENDPOINTS[dot_index];
                Some(Endpoint::Tls(addr, sni))
            }
        }
    }

    pub fn label(self) -> String {
        match self.endpoint() {
            Some(Endpoint::Https(url)) => format!("DoH {}", url.trim_start_matches("https://").trim_end_matches("/dns-query")),
            Some(Endpoint::Tls(ip, _)) => format!("DoT {ip}"),
            None => self.provider.label().into(),
        }
    }
}

async fn measure_stage(doh: &DohClient, transports: &[Transport]) -> Option<(DnsChoice, u64)> {
    let providers = [DohProvider::Google, DohProvider::Cloudflare, DohProvider::AdGuard];
    let candidates = transports.iter().flat_map(|&transport| providers.map(|provider| DnsChoice {provider, transport}));
    let results = join_all(candidates.map(|choice| async move {
        let endpoint = choice.endpoint()?;
        let mut samples = Vec::new();
        for name in ["example.com", "example.org", "example.net"] {
            let query = build_dns_query(name, 1);
            let start = Instant::now();
            let request = doh.exchange_endpoint(endpoint, &query);
            if let Ok(Some(bytes)) = tokio::time::timeout(Duration::from_millis(1600), request).await
            {
                if bytes.len() >= 12
                    && bytes[2] & 0x80 != 0
                    && bytes[3] & 15 == 0
                    && !parse_a_records(&bytes).0.is_empty()
                {
                    samples.push(start.elapsed().as_millis() as u64);
                }
            }
        }
        rank(&mut samples).map(|score| (choice, score))
    }))
    .await;
    results
        .into_iter()
        .flatten()
        .min_by_key(|(_, score)| *score)
        .map(|(choice, (_, ms))| (choice, ms))
}

pub async fn choose_dns(doh: &DohClient) -> Result<(DnsChoice, u64), String> {
    choose_with(|transports| measure_stage(doh, transports)).await
}

async fn choose_with<F, T>(measure: F) -> Result<(DnsChoice, u64), String>
where
    F: Fn(&'static [Transport]) -> T,
    T: std::future::Future<Output = Option<(DnsChoice, u64)>>,
{
    if let Some(primary) = measure(&[Transport::Primary]).await {
        return Ok(primary);
    }
    measure(&[Transport::Secondary, Transport::Dot]).await
        .ok_or_else(|| {
            "Kararlı şifreli DNS bulunamadı. GSB girişini ve bağlantını kontrol edip tekrar dene."
                .into()
        })
}

/// Read-only detection for support. Does not log the actual network name.
pub fn detect_network() -> &'static str {
    match crate::gsb_auto::current_network() {
        crate::gsb_auto::Network::Gsb(_) => "GSBWIFI · varsayılan Wi-Fi rotası doğrulandı",
        crate::gsb_auto::Network::Other => "GSBWIFI varsayılan bağlantı değil",
        crate::gsb_auto::Network::Unknown => "Wi-Fi bilgisi okunamadı. Konum iznini ve ağ durumunu kontrol edin.",
    }
}

fn web_client(proxy: Option<u16>) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10));
    if let Some(port) = proxy {
        builder = builder.proxy(
            reqwest::Proxy::https(format!("http://127.0.0.1:{port}")).map_err(|e| e.to_string())?,
        );
    }
    builder.build().map_err(|e| e.to_string())
}

#[derive(Debug, Serialize)]
pub struct SpeedReport {
    pub direct_mbps: Option<f64>,
    pub sieve_mbps: Option<f64>,
}

/// Two equal transfers per route in ABBA order. Include TLS and request overhead,
/// reject partial/captive-portal responses and never extrapolate from an error.
pub async fn compare_download(port: u16) -> Result<SpeedReport, String> {
    const BYTES: usize = 1_000_000;
    let clients = [web_client(None)?, web_client(Some(port))?];
    let mut seconds = [0.0; 2];
    let mut count = [0; 2];
    for (n, route) in [0, 1, 1, 0].into_iter().enumerate() {
        let start = Instant::now();
        let url = format!("https://speed.cloudflare.com/__down?bytes={BYTES}&sample={n}");
        let Ok(mut response) = clients[route]
            .get(url)
            .header("Cache-Control", "no-store")
            .send()
            .await
        else {
            continue;
        };
        if response.status() != reqwest::StatusCode::OK {
            continue;
        }
        let mut total = 0;
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) if total + chunk.len() <= BYTES => total += chunk.len(),
                Ok(None) if total == BYTES => {
                    seconds[route] += start.elapsed().as_secs_f64();
                    count[route] += 1;
                    break;
                }
                _ => break,
            }
        }
    }
    let rate = |i: usize| {
        (count[i] == 2 && seconds[i] > 0.0).then(|| 2.0 * BYTES as f64 * 8.0 / seconds[i] / 1e6)
    };
    Ok(SpeedReport {
        direct_mbps: rate(0),
        sieve_mbps: rate(1),
    })
}

/// Confirm the real CONNECT and certificate-verified HTTPS path. No redirects,
/// credentials, response body processing or user-controlled ports.
pub(crate) async fn check_site(input: &str, port: Option<u16>) -> crate::sni_proxy::DiagnoseResult {
    let mut result = crate::sni_proxy::DiagnoseResult {
        input: input.to_string(),
        domain: crate::config::normalize_test_host(input),
        success: false,
        status: "Geçersiz alan adı".into(),
        strategy: None,
        resolved_ip: None,
        latency_ms: 0,
        detail: "Geçerli bir alan adı girin.".into(),
    };
    let Some(host) = &result.domain else {
        return result;
    };
    let start = Instant::now();
    let request = async {
        web_client(port)?
            .get(format!("https://{host}/"))
            .send()
            .await
            .map_err(|err| err.without_url().to_string())
    };
    match request.await {
        Ok(response) => {
            // Certificate verification already proved authentic origin reachability; accept non-5xx (incl. 401/403/404 API roots).
            result.success = response.status().as_u16() < 500;
            result.status = format!("HTTP {}", response.status().as_u16());
            result.strategy = Some("HTTPS".into());
            result.detail = "TLS sertifikası doğrulandı. Yönlendirmeler takip edilmedi.".into();
        }
        Err(e) => {
            result.status = "HTTPS doğrulanamadı".into();
            result.detail = e;
        }
    }
    result.latency_ms = start.elapsed().as_millis() as u64;
    result
}

/// Isolated diagnostic. No engine startup, settings writes, or external relays.
pub async fn check_network(download: bool) -> Result<(), String> {
    use crate::{
        connect_proxy::ConnectProxy,
        matcher::{DomainMatcher, ExclusionShield},
        sni_proxy::SniProxy,
        strategies::StrategyStore,
    };
    use std::sync::Arc;
    let doh = Arc::new(DohClient::default());
    let (portal, detail) = crate::diagnostics::portal_state().await;
    println!("{detail}");
    if portal == crate::diagnostics::PortalState::Unknown { return Err(detail); }
    if portal == crate::diagnostics::PortalState::Login {
        return Err("Önce wifi.gsb.gov.tr üzerinden giriş yapın.".into());
    }
    let (choice, ms) = choose_dns(&doh).await?;
    println!("DNS {} · {ms} ms", choice.label());
    doh.set_provider(choice.provider);
    doh.set_gsb_preference(Some(choice));
    doh.gsb.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut cfg = SieveConfig::default();
    cfg.enable_gsb(choice.provider, false);
    let matcher = Arc::new(DomainMatcher::new());
    matcher.update_from_config(&cfg);
    let shield = Arc::new(ExclusionShield::default());
    let sni = Arc::new(SniProxy::new(
        matcher.clone(),
        shield.clone(),
        doh.clone(),
        Arc::new(StrategyStore::new(false)),
        0,
        0,
        false,
    ));
    sni.update_settings(cfg.isp_preset, cfg.bypass_mode, false, None, None);
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr().map(|a| a.port()))
        .unwrap_or(18080);
    let proxy = Arc::new(ConnectProxy::new(matcher, shield, doh, sni, port));
    proxy.start().await.map_err(|e| e.to_string())?;
    struct ProxyStopGuard(Arc<ConnectProxy>);
    impl Drop for ProxyStopGuard {
        fn drop(&mut self) {
            self.0.stop();
        }
    }
    let _stop_guard = ProxyStopGuard(Arc::clone(&proxy));
    let mut success = false;
    for route in [None, Some(port)] {
        let label = if route.is_some() { "Sieve" } else { "Direkt" };
        let checks = [
            "example.com",
            "discord.com",
            "www.roblox.com",
            "www.mediafire.com",
            "gofile.io",
        ]
        .into_iter()
        .map(|host| check_site(host, route));
        for result in join_all(checks).await {
            println!(
                "{label} {} {} {} ms",
                result.input, result.status, result.latency_ms
            );
            success |= route.is_some() && result.success;
        }
    }
    for line in crate::log_bus::LogBus::global().snapshot() {
        if line.contains("PAC ") || line.contains("OTOMATİK") {
            println!("{line}");
        }
    }
    if download {
        let result = compare_download(port).await?;
        println!("{}", serde_json::to_string(&result).unwrap_or_default());
    }
    if !success {
        return Err("HTTPS doğrulanamadı.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reject_ip_targets_before_connect() {
        let result = check_site("https://127.0.0.1:443/", Some(18080)).await;
        assert!(!result.success);
        assert!(result.domain.is_none());
    }

    #[test]
    fn median_penalizes_lost_replies() {
        assert_eq!(rank(&mut [240, 25, 21]), Some((0, 25)));
        assert!(rank(&mut [10, 5]) > rank(&mut [40, 50, 60]));
        assert_eq!(rank(&mut [3]), None);
        assert_eq!(rank(&mut []), None);
    }

    #[tokio::test]
    async fn retries_secondary_and_dot_only_if_no_primary_passes() {
        for working in [Transport::Primary, Transport::Secondary, Transport::Dot] {
            let calls = std::cell::Cell::new(0);
            let choice = DnsChoice { provider: DohProvider::Cloudflare, transport: working };
            let result = choose_with(|transports| {
                calls.set(calls.get() + 1);
                std::future::ready(transports.contains(&working).then_some((choice, 25)))
            }).await.unwrap();
            assert_eq!(result, (choice, 25));
            assert_eq!(calls.get(), if working == Transport::Primary { 1 } else { 2 });
        }
        assert!(choose_with(|_| std::future::ready(None)).await.is_err());
    }

    #[test]
    fn profile_survives_restart_and_retune_preserves_original_settings() {
        let mut cfg: SieveConfig = serde_json::from_str(r#"{"operation_mode":"whitelist_only","doh_provider":"open_dns","enable_dot_fallback":false,"configure_system_pac":false,"enable_connect_pac_proxy":false}"#).unwrap();
        assert!(cfg.restore_gsb().is_err());
        let original = cfg.clone();
        cfg.enable_gsb(DohProvider::Google, false);
        cfg.validate().unwrap();
        assert!(cfg.skip_system_dns && cfg.enable_connect_pac_proxy && cfg.configure_system_pac);
        assert!(cfg.ui_prefs.onboarding_completed && cfg.enable_dot_fallback);
        assert_eq!(cfg.operation_mode, OperationMode::SmartAuto);
        assert!(cfg.fallback_relay.is_none());
        let mut cfg: SieveConfig =
            serde_json::from_value(serde_json::to_value(cfg).unwrap()).unwrap();
        cfg.enable_gsb(DohProvider::Cloudflare, true);
        cfg.ui_prefs.theme = "light".into();
        assert!(!cfg.restore_gsb().unwrap());
        cfg.validate().unwrap();
        assert_eq!(cfg.ui_prefs.theme, "light");
        cfg.ui_prefs = original.ui_prefs.clone();
        assert_eq!(
            serde_json::to_value(cfg).unwrap(),
            serde_json::to_value(original).unwrap()
        );
    }

    #[test]
    fn measured_transport_survives_restart_and_restores_custom_dns() {
        let mut cfg = SieveConfig {
            doh_provider: DohProvider::Custom,
            custom_dns_url: "https://dns.example/dns-query".into(),
            ..Default::default()
        };
        let choice = DnsChoice { provider: DohProvider::Google, transport: Transport::Dot };
        cfg.enable_gsb(choice.provider, true);
        cfg.gsb_dns_preference = Some(choice);
        let mut saved: SieveConfig = serde_json::from_value(serde_json::to_value(cfg).unwrap()).unwrap();
        assert_eq!(saved.gsb_dns_preference, Some(choice));
        assert!(saved.restore_gsb().unwrap());
        assert_eq!(saved.doh_provider, DohProvider::Custom);
        assert_eq!(saved.custom_dns_url, "https://dns.example/dns-query");
        assert!(saved.gsb_dns_preference.is_none());
    }
}
