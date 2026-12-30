use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use std::sync::Mutex;
use tokio::sync::Notify;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

use crate::config::{normalize_host_for_match, DohProvider};
use crate::gsb::{DnsChoice, Endpoint};

/// Auto/default IP-based RFC 8484 endpoints (9.9.9.9 intentionally excluded due to timeouts).
pub const AUTO_ENDPOINTS: &[&str] = &[
    "https://8.8.8.8/dns-query",
    "https://1.1.1.1/dns-query",
    "https://8.8.4.4/dns-query",
    "https://1.0.0.1/dns-query",
    "https://94.140.14.140/dns-query",
    "https://94.140.14.141/dns-query",
];

/// IPv6 RFC 8484 fallback endpoints for IPv6-only / NAT64 mobile carriers (e.g. Vodafone/Turkcell 4.5G/5G).
pub const AUTO_ENDPOINTS_IPV6: &[&str] = &[
    "https://[2606:4700:4700::1111]/dns-query",
    "https://[2001:4860:4860::8888]/dns-query",
    "https://[2606:4700:4700::1001]/dns-query",
    "https://[2001:4860:4860::8844]/dns-query",
];

/// Native RFC 7858 DNS-over-TLS (:853) fallback endpoints (resilient when ISPs throttle DoH :443).
pub const DOT_ENDPOINTS: &[(&str, &str)] = &[
    ("1.1.1.1:853", "cloudflare-dns.com"),
    ("8.8.8.8:853", "dns.google"),
    ("94.140.14.140:853", "unfiltered.adguard-dns.com"),
];

pub const DOT_ENDPOINTS_IPV6: &[(&str, &str)] = &[
    ("[2606:4700:4700::1111]:853", "cloudflare-dns.com"),
    ("[2001:4860:4860::8888]:853", "dns.google"),
];

pub fn endpoints_for_provider(provider: DohProvider) -> &'static [&'static str] {
    match provider {
        DohProvider::Auto | DohProvider::Custom => AUTO_ENDPOINTS,
        DohProvider::Cloudflare => &["https://1.1.1.1/dns-query", "https://1.0.0.1/dns-query"],
        DohProvider::Google => &["https://8.8.8.8/dns-query", "https://8.8.4.4/dns-query"],
        DohProvider::AdGuard => &[
            "https://94.140.14.140/dns-query",
            "https://94.140.14.141/dns-query",
        ],
        DohProvider::AdGuardAdBlock => &[
            "https://94.140.14.14/dns-query",
            "https://94.140.14.15/dns-query",
        ],
        DohProvider::OpenDns => &[
            "https://208.67.222.222/dns-query",
            "https://208.67.220.220/dns-query",
        ],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DohPingResult {
    pub provider: DohProvider,
    pub name: String,
    pub endpoint: String,
    pub latency_ms: u64,
    pub ok: bool,
}

#[derive(Clone)]
struct CacheEntry<T> {
    value: T,
    expires_at: Instant,
}

struct InFlightGuard<'a> {
    map: &'a Mutex<HashMap<String, Arc<Notify>>>,
    key: String,
    notify: Arc<Notify>,
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.map.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.key);
        self.notify.notify_waiters();
    }
}

pub struct DohClient {
    client: reqwest::Client,
    tls_connector: TlsConnector,
    provider: RwLock<DohProvider>,
    custom_url: RwLock<String>,
    enable_dot_fallback: AtomicBool,
    a_cache: RwLock<HashMap<String, CacheEntry<Vec<Ipv4Addr>>>>,
    aaaa_cache: RwLock<HashMap<String, CacheEntry<Vec<Ipv6Addr>>>>,
    raw_cache: RwLock<HashMap<String, CacheEntry<Vec<u8>>>>,
    in_flight: Mutex<HashMap<String, Arc<Notify>>>,
    pub(crate) gsb: AtomicBool,
    gsb_preference: RwLock<Option<DnsChoice>>,
    good_idx: AtomicUsize,
    prefer_protected_doh: AtomicBool,
}

/// Tells the user, at most every ten minutes, that another resolver answers for now.
fn log_provider_fallback(selected: DohProvider) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(600)) {
        return;
    }
    *last = Some(Instant::now());
    crate::log_bus::log_line(format!(
        "Seçili DNS sağlayıcısı ({selected:?}) yanıt vermiyor; şifreli genel DNS geçici olarak kullanılıyor."
    ));
}

impl Default for DohClient {
    fn default() -> Self {
        Self::new(DohProvider::Auto)
    }
}

impl DohClient {
    pub fn new(provider: DohProvider) -> Self {
        // Ensure ring crypto provider is installed for rustls once per process.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        #[allow(deprecated)]
        let ring_provider = Arc::new(rustls::crypto::ring::default_provider());

        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls_cfg = ClientConfig::builder_with_provider(ring_provider)
            .with_safe_default_protocol_versions()
            .expect("safe TLS versions for DoT")
            .with_root_certificates(roots)
            .with_no_client_auth();
        let tls_connector = TlsConnector::from(Arc::new(tls_cfg));

        let client = reqwest::Client::builder()
            .no_proxy()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(8)
            .tcp_nodelay(true)
            .tcp_keepalive(Duration::from_secs(30))
            .http2_keep_alive_interval(Some(Duration::from_secs(25)))
            .http2_keep_alive_timeout(Duration::from_secs(10))
            .http2_keep_alive_while_idle(true)
            .connect_timeout(Duration::from_millis(3000))
            .timeout(Duration::from_millis(3500))
            .user_agent("Sieve/1.0")
            .build()
            .expect("reqwest DoH client build");

        Self {
            client,
            tls_connector,
            provider: RwLock::new(provider),
            custom_url: RwLock::new(String::new()),
            enable_dot_fallback: AtomicBool::new(true),
            a_cache: RwLock::new(HashMap::new()),
            aaaa_cache: RwLock::new(HashMap::new()),
            raw_cache: RwLock::new(HashMap::new()),
            in_flight: Mutex::new(HashMap::new()),
            gsb: AtomicBool::new(false),
            gsb_preference: RwLock::new(None),
            good_idx: AtomicUsize::new(0),
            prefer_protected_doh: AtomicBool::new(false),
        }
    }

    pub fn set_custom_url(&self, url: &str) {
        let mut guard = self.custom_url.write().unwrap_or_else(|e| e.into_inner());
        let trimmed = url.trim().to_string();
        if *guard != trimmed {
            *guard = trimmed;
            self.clear_cache();
        }
    }

    pub fn set_dot_fallback(&self, enabled: bool) {
        self.enable_dot_fallback.store(enabled, Ordering::Relaxed);
    }

    pub fn set_gsb_mode(&self, enabled: bool) {
        self.gsb.store(enabled, Ordering::Relaxed);
    }

    pub(crate) fn set_gsb_preference(&self, value: Option<DnsChoice>) {
        let mut current = self.gsb_preference.write().unwrap_or_else(|e| e.into_inner());
        if *current != value {
            *current = value;
            self.good_idx.store(0, Ordering::Relaxed);
            self.clear_cache();
        }
    }

    fn adaptive_endpoints(&self, selected: DohProvider, urls: &[&'static str]) -> Vec<Endpoint> {
        let mut endpoints: Vec<_> = urls.iter().map(|url| Endpoint::Https(url)).collect();
        if self.gsb.load(Ordering::Relaxed) {
            let choice = *self.gsb_preference.read().unwrap_or_else(|e| e.into_inner());
            if let Some(first) = choice.filter(|x| x.provider == selected).and_then(DnsChoice::endpoint) {
                if !matches!(first, Endpoint::Tls(..)) || self.enable_dot_fallback.load(Ordering::Relaxed) {
                    endpoints.retain(|&e| e != first);
                    endpoints.insert(0, first);
                }
            }
        }
        endpoints
    }

    pub(crate) async fn exchange_endpoint(&self, endpoint: Endpoint, payload: &[u8]) -> Option<Vec<u8>> {
        match endpoint {
            Endpoint::Https(url) => self.post_doh(url, payload).await.ok(),
            Endpoint::Tls(ip, sni) => self.exchange_dot(ip, sni, payload).await,
        }
    }

    async fn acquire_singleflight<'a>(&'a self, key: &str) -> Option<InFlightGuard<'a>> {
        let existing = {
            let mut map = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(n) = map.get(key) {
                let mut notified = Box::pin(Arc::clone(n).notified_owned());
                notified.as_mut().enable();
                Some(notified)
            } else {
                let n = Arc::new(Notify::new());
                map.insert(key.to_string(), Arc::clone(&n));
                return Some(InFlightGuard {
                    map: &self.in_flight,
                    key: key.to_string(),
                    notify: n,
                });
            }
        };
        if let Some(notify) = existing {
            let _ = tokio::time::timeout(Duration::from_millis(3500), notify).await;
        }
        None
    }

    pub fn set_provider(&self, provider: DohProvider) {
        let mut guard = self.provider.write().unwrap_or_else(|e| e.into_inner());
        if *guard != provider {
            *guard = provider;
            self.good_idx.store(0, Ordering::Relaxed);
            self.clear_cache();
        }
    }

    pub fn provider(&self) -> DohProvider {
        *self.provider.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn clear_cache(&self) {
        self.a_cache.write().unwrap_or_else(|e| e.into_inner()).clear();
        self.aaaa_cache.write().unwrap_or_else(|e| e.into_inner()).clear();
        self.raw_cache.write().unwrap_or_else(|e| e.into_inner()).clear();
        self.prefer_protected_doh.store(false, Ordering::Relaxed);
    }

    fn candidate_endpoints(&self) -> Vec<&'static str> {
        let selected = self.provider();
        if selected == DohProvider::Auto {
            return AUTO_ENDPOINTS.to_vec();
        }
        endpoints_for_provider(selected).to_vec()
    }

    pub async fn resolve_a(&self, hostname: &str, force_refresh: bool) -> Vec<Ipv4Addr> {
        let Some(host) = normalize_host_for_match(hostname) else {
            return Vec::new();
        };

        if !force_refresh {
            let guard = self.a_cache.read().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = guard.get(&host) {
                if Instant::now() < entry.expires_at {
                    return entry.value.clone();
                }
            }
        }

        // Singleflight deduplication prevents thundering herd on concurrent CDN requests
        let sf_key = format!("A:{}", host);
        let sf_guard = if !force_refresh {
            match self.acquire_singleflight(&sf_key).await {
                Some(g) => Some(g),
                None => {
                    let guard = self.a_cache.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(entry) = guard.get(&host) {
                        if Instant::now() < entry.expires_at {
                            return entry.value.clone();
                        }
                    }
                    None
                }
            }
        } else {
            None
        };

        let Some(query) = try_build_dns_query(&host, 1) else {
            return Vec::new();
        };
        let result = if let Some(resp) = self.exchange_raw_uncached(&query).await {
            let (ips, ttl) = parse_a_records(&resp);
            let mut guard = self.a_cache.write().unwrap_or_else(|e| e.into_inner());
            if guard.len() > 4000 {
                guard.clear();
            }
            if !ips.is_empty() {
                let clamped = ttl.clamp(60, 3600);
                guard.insert(
                    host,
                    CacheEntry {
                        value: ips.clone(),
                        expires_at: Instant::now() + Duration::from_secs(clamped as u64),
                    },
                );
                ips
            } else {
                // Short negative cache avoids singleflight thundering herd on failures.
                guard.insert(
                    host,
                    CacheEntry {
                        value: Vec::new(),
                        expires_at: Instant::now() + Duration::from_secs(5),
                    },
                );
                Vec::new()
            }
        } else {
            let mut guard = self.a_cache.write().unwrap_or_else(|e| e.into_inner());
            if guard.len() > 4000 {
                guard.clear();
            }
            guard.insert(
                host,
                CacheEntry {
                    value: Vec::new(),
                    expires_at: Instant::now() + Duration::from_secs(5),
                },
            );
            Vec::new()
        };
        drop(sf_guard);
        result
    }

    pub async fn resolve_aaaa(&self, hostname: &str, force_refresh: bool) -> Vec<Ipv6Addr> {
        let Some(host) = normalize_host_for_match(hostname) else {
            return Vec::new();
        };

        if !force_refresh {
            let guard = self.aaaa_cache.read().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = guard.get(&host) {
                if Instant::now() < entry.expires_at {
                    return entry.value.clone();
                }
            }
        }

        let sf_key = format!("AAAA:{}", host);
        let sf_guard = if !force_refresh {
            match self.acquire_singleflight(&sf_key).await {
                Some(g) => Some(g),
                None => {
                    let guard = self.aaaa_cache.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(entry) = guard.get(&host) {
                        if Instant::now() < entry.expires_at {
                            return entry.value.clone();
                        }
                    }
                    None
                }
            }
        } else {
            None
        };

        let Some(query) = try_build_dns_query(&host, 28) else {
            return Vec::new();
        };
        let result = if let Some(resp) = self.exchange_raw_uncached(&query).await {
            let (ips, ttl) = parse_aaaa_records(&resp);
            let mut guard = self.aaaa_cache.write().unwrap_or_else(|e| e.into_inner());
            if guard.len() > 4000 {
                guard.clear();
            }
            if !ips.is_empty() {
                let clamped = ttl.clamp(60, 3600);
                guard.insert(
                    host,
                    CacheEntry {
                        value: ips.clone(),
                        expires_at: Instant::now() + Duration::from_secs(clamped as u64),
                    },
                );
                ips
            } else {
                guard.insert(
                    host,
                    CacheEntry {
                        value: Vec::new(),
                        expires_at: Instant::now() + Duration::from_secs(5),
                    },
                );
                Vec::new()
            }
        } else {
            let mut guard = self.aaaa_cache.write().unwrap_or_else(|e| e.into_inner());
            if guard.len() > 4000 {
                guard.clear();
            }
            guard.insert(
                host,
                CacheEntry {
                    value: Vec::new(),
                    expires_at: Instant::now() + Duration::from_secs(5),
                },
            );
            Vec::new()
        };
        drop(sf_guard);
        result
    }

    pub async fn exchange_raw(&self, query: &[u8], cache_key: Option<&str>) -> Option<Vec<u8>> {
        if query.len() < 12 {
            return None;
        }
        if let Some(key) = cache_key {
            let guard = self.raw_cache.read().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = guard.get(key) {
                if Instant::now() < entry.expires_at {
                    let mut out = entry.value.clone();
                    if out.len() >= 2 {
                        out[0] = query[0];
                        out[1] = query[1];
                    }
                    return Some(out);
                }
            }
        }

        let sf_guard = if let Some(key) = cache_key {
            let sf_key = format!("RAW:{}", key);
            match self.acquire_singleflight(&sf_key).await {
                Some(g) => Some(g),
                None => {
                    let guard = self.raw_cache.read().unwrap_or_else(|e| e.into_inner());
                    if let Some(entry) = guard.get(key) {
                        if Instant::now() < entry.expires_at {
                            let mut out = entry.value.clone();
                            if out.len() >= 2 {
                                out[0] = query[0];
                                out[1] = query[1];
                            }
                            return Some(out);
                        }
                    }
                    None
                }
            }
        } else {
            None
        };

        // RFC 8484 recommends Transaction ID = 0x0000 for HTTP cacheability
        let mut norm = query.to_vec();
        norm[0] = 0;
        norm[1] = 0;

        let resp_opt = self.exchange_raw_uncached(&norm).await;
        if let (Some(key), Some(resp)) = (cache_key, resp_opt.as_ref()) {
            let rcode = resp.get(3).map(|b| b & 0x0F).unwrap_or(2);
            if let Some(ttl) = cache_ttl_for_doh_rcode(rcode, extract_min_ttl(resp)) {
                let mut guard = self.raw_cache.write().unwrap_or_else(|e| e.into_inner());
                if guard.len() > 4000 {
                    guard.clear();
                }
                guard.insert(
                    key.to_string(),
                    CacheEntry {
                        value: resp.clone(),
                        expires_at: Instant::now() + Duration::from_secs(ttl as u64),
                    },
                );
            }
        }
        drop(sf_guard);

        let mut out = resp_opt?;
        if out.len() >= 2 {
            out[0] = query[0];
            out[1] = query[1];
        }
        Some(out)
    }

    async fn bootstrap_resolve_host(&self, host: &str) -> Option<IpAddr> {
        let clean = host.trim_matches(|c| c == '[' || c == ']').trim_end_matches('.');
        if let Ok(ip) = clean.parse::<IpAddr>() {
            return is_public_routable_ip(ip).then_some(ip);
        }
        let query = try_build_dns_query(clean, 1)?;
        let mut v4_jobs = Vec::new();
        for &ep in AUTO_ENDPOINTS {
            v4_jobs.push(self.bootstrap_query(ep, &query, false));
        }
        if let Some(ip) = crate::stagger::first(v4_jobs, Duration::from_millis(220)).await {
            return Some(ip);
        }
        // IPv6-only network: the IPv4 resolvers are unreachable, and so is an IPv4 answer.
        let query = try_build_dns_query(clean, 28)?;
        let mut v6_jobs = Vec::new();
        for &ep in AUTO_ENDPOINTS_IPV6 {
            v6_jobs.push(self.bootstrap_query(ep, &query, true));
        }
        crate::stagger::first(v6_jobs, Duration::from_millis(220)).await
    }

    async fn bootstrap_query(&self, endpoint: &str, query: &[u8], v6: bool) -> Option<IpAddr> {
        let bytes = self.post_doh(endpoint, query).await.ok()?;
        if v6 {
            parse_aaaa_records(&bytes).0.first().copied().map(IpAddr::V6)
        } else {
            parse_a_records(&bytes).0.first().copied().map(IpAddr::V4)
        }
    }

    async fn post_custom_doh(&self, url_str: &str, payload: &[u8]) -> Result<Vec<u8>, ()> {
        let parsed = reqwest::Url::parse(url_str).map_err(|_| ())?;
        let host = parsed.host_str().ok_or(())?.trim_matches(|c| c == '[' || c == ']');
        if let Ok(ip) = host.parse::<IpAddr>() {
            if !is_public_routable_ip(ip) {
                return Err(());
            }
            return self.post_doh(url_str, payload).await.map_err(|_| ());
        }
        // Bootstrap hostname via IP-based AUTO_ENDPOINTS so OS DNS never loops or leaks!
        let ip = self.bootstrap_resolve_host(host).await.ok_or(())?;
        match self.post_custom_doh_reqwest(url_str, host, ip, payload).await {
            Err(()) if crate::net_protect::has_socket_protector() => {
                self.post_doh_protected_at(url_str, ip, payload).await.ok_or(())
            }
            res => res,
        }
    }

    async fn post_custom_doh_reqwest(
        &self,
        url_str: &str,
        host: &str,
        ip: IpAddr,
        payload: &[u8],
    ) -> Result<Vec<u8>, ()> {
        let parsed = reqwest::Url::parse(url_str).map_err(|_| ())?;
        let port = parsed.port_or_known_default().unwrap_or(443);
        let client = reqwest::Client::builder()
            .no_proxy()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .resolve(host, SocketAddr::new(ip, port))
            .connect_timeout(Duration::from_millis(3000))
            .timeout(Duration::from_millis(3500))
            .user_agent("Sieve/1.0")
            .build()
            .map_err(|_| ())?;
        let mut resp = client
            .post(url_str)
            .header("Content-Type", "application/dns-message")
            .header("Accept", "application/dns-message")
            .body(payload.to_vec())
            .send()
            .await
            .map_err(|_| ())?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|_| ())? {
            if out.len().saturating_add(chunk.len()) > 65536 {
                return Ok(Vec::new());
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }

    async fn exchange_raw_uncached(&self, payload: &[u8]) -> Option<Vec<u8>> {
        if payload.len() < 12 {
            return None;
        }
        let selected = self.provider();
        let mut fallback_err: Option<Vec<u8>> = None;

        // Custom DoH (https://) or DoT (tls:// / dot://): NEVER fall back to unchosen providers!
        if selected == DohProvider::Custom {
            let custom = self
                .custom_url
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if custom.starts_with("https://") {
                if let Ok(bytes) = self.post_custom_doh(&custom, payload).await {
                    if bytes.len() >= 12 && (bytes[2] & 0x80) != 0 {
                        // Respect REFUSED (RCODE=5) policy responses from user-selected Custom DNS.
                        return Some(bytes);
                    }
                }
            } else if let Some((addr_port, sni)) = parse_custom_dot_url(&custom) {
                let target_addr = if let Ok(sa) = addr_port.parse::<SocketAddr>() {
                    if !is_public_routable_ip(sa.ip()) {
                        return None;
                    }
                    Some(sa.to_string())
                } else if let Some((h, p_str)) = addr_port.rsplit_once(':') {
                    let h_clean = h.trim_matches(|c| c == '[' || c == ']');
                    let port = p_str.parse::<u16>().unwrap_or(853);
                    self.bootstrap_resolve_host(h_clean)
                        .await
                        .map(|ip| SocketAddr::new(ip, port).to_string())
                } else {
                    None
                };
                if let Some(resolved_addr) = target_addr {
                    if let Some(bytes) = self.exchange_dot(&resolved_addr, &sni, payload).await {
                        return Some(bytes);
                    }
                }
            }
            return None;
        }

        let eps = self.candidate_endpoints();
        let respect_refused = matches!(selected, DohProvider::AdGuardAdBlock | DohProvider::OpenDns);
        // Keep explicit custom/filtering providers strictly bound to themselves.
        let adaptive = selected == DohProvider::Auto
            || (self.gsb.load(Ordering::Relaxed)
                && matches!(
                    selected,
                    DohProvider::Google | DohProvider::Cloudflare | DohProvider::AdGuard
                ));
        if adaptive {
            let eps = self.adaptive_endpoints(selected, &eps);
            let start = self.good_idx.load(Ordering::Relaxed) % eps.len();
            let jobs = (0..eps.len())
                .map(|offset| {
                    let idx = (start + offset) % eps.len();
                    let endpoint = eps[idx];
                    async move {
                        let bytes = self.exchange_endpoint(endpoint, payload).await?;
                        if bytes.len() < 12 || bytes[2] & 0x80 == 0 || matches!(bytes[3] & 15, 2 | 5) {
                            return None;
                        }
                        Some((idx, bytes))
                    }
                })
                .collect::<Vec<_>>();
            if let Some((idx, bytes)) = crate::stagger::first(jobs, Duration::from_millis(220)).await {
                self.good_idx.store(idx, Ordering::Relaxed);
                return Some(bytes);
            }
        } else {
            for endpoint in eps {
                if let Ok(bytes) = self.post_doh(endpoint, payload).await {
                    if bytes.len() >= 12 && (bytes[2] & 0x80) != 0 {
                        let rcode = bytes[3] & 0x0F;
                        if rcode != 2 && (rcode != 5 || respect_refused) {
                            return Some(bytes);
                        }
                        fallback_err.get_or_insert(bytes);
                    }
                }
            }
        }

        // If AdGuard / AdGuardAdBlock / OpenDNS completely failed (ISP throttles or drops it,
        // e.g. Kablonet / TurkNet / GSB / Eduroam), fall back to general IP-based DoH endpoints
        // so encrypted DNS never dies (local AdBlocker still filters ads).
        if fallback_err.is_none()
            && matches!(
                selected,
                DohProvider::AdGuard | DohProvider::AdGuardAdBlock | DohProvider::OpenDns
            )
        {
            log_provider_fallback(selected);
            let fb_jobs = AUTO_ENDPOINTS
                .iter()
                .take(4)
                .map(|&ep| async move {
                    let bytes = self.post_doh(ep, payload).await.ok()?;
                    if bytes.len() < 12 || (bytes[2] & 0x80) == 0 || matches!(bytes[3] & 0x0F, 2 | 5)
                    {
                        return None;
                    }
                    Some(bytes)
                })
                .collect::<Vec<_>>();
            if let Some(bytes) = crate::stagger::first(fb_jobs, Duration::from_millis(200)).await {
                return Some(bytes);
            }
        }

        // IPv6 DoH fallback (essential on IPv6-only / NAT64 mobile networks such as Vodafone TR 4.5G/5G)
        let v6_eps: &[&str] = match selected {
            DohProvider::Auto
            | DohProvider::AdGuard
            | DohProvider::AdGuardAdBlock
            | DohProvider::OpenDns => AUTO_ENDPOINTS_IPV6,
            DohProvider::Cloudflare => &[
                "https://[2606:4700:4700::1111]/dns-query",
                "https://[2606:4700:4700::1001]/dns-query",
            ],
            DohProvider::Google => &[
                "https://[2001:4860:4860::8888]/dns-query",
                "https://[2001:4860:4860::8844]/dns-query",
            ],
            _ => &[],
        };
        if !v6_eps.is_empty() {
            let v6_jobs = v6_eps
                .iter()
                .map(|&ep| async move {
                    let bytes = self.post_doh(ep, payload).await.ok()?;
                    if bytes.len() < 12 || (bytes[2] & 0x80) == 0 || matches!(bytes[3] & 0x0F, 2 | 5)
                    {
                        return None;
                    }
                    Some(bytes)
                })
                .collect::<Vec<_>>();
            if let Some(bytes) = crate::stagger::first(v6_jobs, Duration::from_millis(200)).await {
                return Some(bytes);
            }
        }

        // RFC 7858 DNS-over-TLS (:853) fallback scoped to Auto or the selected provider's own DoT endpoint.
        if self.enable_dot_fallback.load(Ordering::Relaxed) {
            let mut dot_candidates: Vec<(&str, &str)> = match selected {
                DohProvider::Auto => DOT_ENDPOINTS.to_vec(),
                DohProvider::Cloudflare => DOT_ENDPOINTS[0..1].to_vec(),
                DohProvider::Google => DOT_ENDPOINTS[1..2].to_vec(),
                DohProvider::AdGuard => DOT_ENDPOINTS[2..3].to_vec(),
                _ => Vec::new(),
            };
            match selected {
                DohProvider::Auto => dot_candidates.extend_from_slice(DOT_ENDPOINTS_IPV6),
                DohProvider::Cloudflare => dot_candidates.push(DOT_ENDPOINTS_IPV6[0]),
                DohProvider::Google => dot_candidates.push(DOT_ENDPOINTS_IPV6[1]),
                _ => {}
            }
            for (addr_port, sni) in dot_candidates {
                if let Some(bytes) = self.exchange_dot(addr_port, sni, payload).await {
                    let rcode = bytes[3] & 0x0F;
                    if rcode != 2 && rcode != 5 {
                        return Some(bytes);
                    }
                    if fallback_err.is_none() {
                        fallback_err = Some(bytes);
                    }
                }
            }
        }

        fallback_err
    }

    /// Native RFC 7858 DNS-over-TLS exchange over port 853 (pure `tokio-rustls` + `ring`, zero shells).
    pub async fn exchange_dot(&self, addr_port: &str, sni: &str, payload: &[u8]) -> Option<Vec<u8>> {
        if payload.len() < 12 || payload.len() > u16::MAX as usize {
            return None;
        }
        let server_name = ServerName::try_from(sni.to_string()).ok()?;
        let tcp = if let Ok(sa) = addr_port.parse::<SocketAddr>() {
            crate::net_protect::connect_protected_tcp(sa, Duration::from_millis(2500))
                .await
                .ok()?
        } else {
            tokio::time::timeout(Duration::from_millis(2500), TcpStream::connect(addr_port))
                .await
                .ok()?
                .ok()?
        };
        let _ = tcp.set_nodelay(true);
        let mut tls = tokio::time::timeout(
            Duration::from_millis(2500),
            self.tls_connector.connect(server_name, tcp),
        )
        .await
        .ok()?
        .ok()?;

        let len_prefix = (payload.len() as u16).to_be_bytes();
        tokio::time::timeout(Duration::from_millis(2500), async {
            tls.write_all(&len_prefix).await?;
            tls.write_all(payload).await?;
            tls.flush().await
        })
        .await
        .ok()?
        .ok()?;

        let mut resp_len_buf = [0u8; 2];
        tokio::time::timeout(Duration::from_millis(3000), tls.read_exact(&mut resp_len_buf))
            .await
            .ok()?
            .ok()?;
        let resp_len = u16::from_be_bytes(resp_len_buf) as usize;
        if !(12..=65535).contains(&resp_len) {
            return None;
        }
        let mut resp = vec![0u8; resp_len];
        tokio::time::timeout(Duration::from_millis(3000), tls.read_exact(&mut resp))
            .await
            .ok()?
            .ok()?;
        if (resp[2] & 0x80) != 0 {
            Some(resp)
        } else {
            None
        }
    }

    pub async fn ping_dot_endpoints(self: &Arc<Self>) -> Vec<DohPingResult> {
        let query = Arc::new(build_dns_query("example.com", 1));
        let mut handles = Vec::new();
        for &(addr_port, sni) in DOT_ENDPOINTS {
            let me = Arc::clone(self);
            let q = Arc::clone(&query);
            handles.push(tokio::spawn(async move {
                let sw = Instant::now();
                let ok = me
                    .exchange_dot(addr_port, sni, &q)
                    .await
                    .map(|b| b.len() >= 12 && (b[3] & 0x0F) == 0)
                    .unwrap_or(false);
                DohPingResult {
                    provider: DohProvider::Custom,
                    name: format!("DoT {}", sni),
                    endpoint: format!("tls://{}", addr_port),
                    latency_ms: sw.elapsed().as_millis() as u64,
                    ok,
                }
            }));
        }
        let mut out = Vec::new();
        for h in handles {
            if let Ok(r) = h.await {
                out.push(r);
            }
        }
        out.sort_by_key(|r| (!r.ok, r.latency_ms));
        out
    }

    pub(crate) async fn post_doh(&self, endpoint: &str, payload: &[u8]) -> Result<Vec<u8>, reqwest::Error> {
        let has_protector = crate::net_protect::has_socket_protector();
        if has_protector && self.prefer_protected_doh.load(Ordering::Relaxed) {
            if let Some(bytes) = self.post_doh_protected(endpoint, payload).await {
                return Ok(bytes);
            }
            // Fall through to reqwest in case network changed back
        }

        match self.post_doh_reqwest(endpoint, payload).await {
            Ok(bytes) if !bytes.is_empty() => Ok(bytes),
            res => {
                if has_protector {
                    if let Some(bytes) = self.post_doh_protected(endpoint, payload).await {
                        if !bytes.is_empty() {
                            self.prefer_protected_doh.store(true, Ordering::Relaxed);
                            return Ok(bytes);
                        }
                    }
                }
                res
            }
        }
    }

    async fn post_doh_reqwest(&self, endpoint: &str, payload: &[u8]) -> Result<Vec<u8>, reqwest::Error> {
        let mut resp = self
            .client
            .post(endpoint)
            .header("Content-Type", "application/dns-message")
            .header("Accept", "application/dns-message")
            .body(payload.to_vec())
            .send()
            .await?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        while let Some(chunk) = resp.chunk().await? {
            if out.len().saturating_add(chunk.len()) > 65536 {
                return Ok(Vec::new());
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }

    /// Protected HTTP/1.1-over-TLS RFC 8484 DoH POST using `connect_protected_tcp` (`VpnService.protect(fd)`).
    /// Ensures DoH works even on Android 15 Lockdown / ColorOS / carrier IPv6-only networks.
    async fn post_doh_protected(&self, endpoint: &str, payload: &[u8]) -> Option<Vec<u8>> {
        let parsed = reqwest::Url::parse(endpoint).ok()?;
        let ip = parsed.host_str()?.trim_matches(|c| c == '[' || c == ']').parse().ok()?;
        self.post_doh_protected_at(endpoint, ip, payload).await
    }

    /// `ip` is where to connect; the certificate is checked against the host in `endpoint`.
    async fn post_doh_protected_at(&self, endpoint: &str, ip: IpAddr, payload: &[u8]) -> Option<Vec<u8>> {
        let parsed = reqwest::Url::parse(endpoint).ok()?;
        let host = parsed.host_str()?;
        let port = parsed.port_or_known_default().unwrap_or(443);
        let path = if let Some(q) = parsed.query() {
            format!("{}?{}", parsed.path(), q)
        } else {
            parsed.path().to_string()
        };
        let host_header = match parsed.port() {
            Some(p) => format!("{host}:{p}"),
            None => host.to_string(),
        };
        let bare_host = host.trim_matches(|c| c == '[' || c == ']').to_string();
        let server_name = ServerName::try_from(bare_host).ok()?;
        let tcp = crate::net_protect::connect_protected_tcp(
            SocketAddr::new(ip, port),
            Duration::from_millis(2500),
        )
        .await
        .ok()?;
        let _ = tcp.set_nodelay(true);
        let mut tls = tokio::time::timeout(
            Duration::from_millis(2500),
            self.tls_connector.connect(server_name, tcp),
        )
        .await
        .ok()?
        .ok()?;

        let req_head = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Sieve/1.0\r\nContent-Type: application/dns-message\r\nAccept: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            path,
            host_header,
            payload.len()
        );
        tokio::time::timeout(Duration::from_millis(2500), async {
            tls.write_all(req_head.as_bytes()).await?;
            tls.write_all(payload).await?;
            tls.flush().await
        })
        .await
        .ok()?
        .ok()?;

        let mut raw = Vec::with_capacity(1024);
        let mut buf = [0u8; 4096];
        let deadline = Instant::now() + Duration::from_millis(3000);
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                break;
            }
            match tokio::time::timeout(rem, tls.read(&mut buf)).await {
                Ok(Ok(0)) => break,
                Ok(Ok(n)) => {
                    if raw.len().saturating_add(n) > 70000 {
                        return None;
                    }
                    raw.extend_from_slice(&buf[..n]);
                }
                _ => break,
            }
        }

        let hdr_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head_str = std::str::from_utf8(&raw[..hdr_end]).ok()?;
        let status_line = head_str.lines().next()?;
        let status_code = status_line.split_whitespace().nth(1)?.parse::<u16>().ok()?;
        if !(200..300).contains(&status_code) {
            return None;
        }
        let body = &raw[hdr_end + 4..];
        let is_chunked = head_str.lines().any(|l| {
            let lower = l.to_ascii_lowercase();
            lower.starts_with("transfer-encoding:") && lower.contains("chunked")
        });
        if is_chunked {
            decode_http_chunked(body)
        } else {
            Some(body.to_vec())
        }
    }

    pub async fn ping_all_providers(self: &Arc<Self>) -> Vec<DohPingResult> {
        let providers = [
            DohProvider::Cloudflare,
            DohProvider::Google,
            DohProvider::AdGuard,
            DohProvider::AdGuardAdBlock,
            DohProvider::OpenDns,
        ];
        let query = Arc::new(build_dns_query("example.com", 1));
        let mut handles = Vec::new();

        for prov in providers {
            let ep = endpoints_for_provider(prov)[0];
            let me = Arc::clone(self);
            let q = Arc::clone(&query);
            handles.push(tokio::spawn(async move {
                let sw = Instant::now();
                let ok = me
                    .post_doh(ep, &q)
                    .await
                    .map(|b| b.len() >= 12 && (b[3] & 0x0F) == 0)
                    .unwrap_or(false);
                DohPingResult {
                    provider: prov,
                    name: prov.label().to_string(),
                    endpoint: ep.to_string(),
                    latency_ms: sw.elapsed().as_millis() as u64,
                    ok,
                }
            }));
        }

        let mut results = Vec::new();
        for h in handles {
            if let Ok(r) = h.await {
                results.push(r);
            }
        }
        results.sort_by_key(|r| (!r.ok, r.latency_ms));
        results
    }
}

fn decode_http_chunked(body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < body.len() {
        let rel_crlf = body[pos..].windows(2).position(|w| w == b"\r\n")?;
        let line = std::str::from_utf8(&body[pos..pos + rel_crlf]).ok()?;
        let hex = line.split(';').next()?.trim();
        let size = usize::from_str_radix(hex, 16).ok()?;
        pos += rel_crlf + 2;
        if size == 0 {
            return Some(out);
        }
        if pos + size + 2 > body.len() || out.len().saturating_add(size) > 65536 {
            return None;
        }
        out.extend_from_slice(&body[pos..pos + size]);
        pos += size + 2;
    }
    Some(out)
}

pub fn try_build_dns_query(host: &str, qtype: u16) -> Option<Vec<u8>> {
    let trimmed = host.trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > 253 {
        return None;
    }
    let mut buf = Vec::with_capacity(trimmed.len() + 18);
    // Transaction ID = 0x0000 (RFC 8484)
    buf.extend_from_slice(&[0x00, 0x00]);
    // Flags: RD=1 (0x0100)
    buf.extend_from_slice(&[0x01, 0x00]);
    // QDCOUNT = 1, ANCOUNT/NSCOUNT/ARCOUNT = 0
    buf.extend_from_slice(&[0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        buf.push(label.len() as u8);
        buf.extend_from_slice(label.as_bytes());
    }
    buf.push(0x00);
    if buf.len() - 12 > 255 {
        return None;
    }
    buf.extend_from_slice(&qtype.to_be_bytes());
    buf.extend_from_slice(&[0x00, 0x01]); // QCLASS = IN
    Some(buf)
}

pub fn build_dns_query(host: &str, qtype: u16) -> Vec<u8> {
    try_build_dns_query(host, qtype).unwrap_or_default()
}

pub fn parse_a_records(data: &[u8]) -> (Vec<Ipv4Addr>, u32) {
    let mut ips = Vec::new();
    let mut min_ttl: Option<u32> = None;
    if data.len() < 12 {
        return (ips, 300);
    }

    let qd_count = u16::from_be_bytes([data[4], data[5]]) as usize;
    let an_count = u16::from_be_bytes([data[6], data[7]]) as usize;
    let mut pos = 12usize;

    for _ in 0..qd_count {
        if !skip_dns_name(data, &mut pos) {
            return (ips, 300);
        }
        pos += 4;
        if pos > data.len() {
            return (ips, 300);
        }
    }

    for _ in 0..an_count {
        if !skip_dns_name(data, &mut pos) || pos + 10 > data.len() {
            break;
        }
        let rtype = u16::from_be_bytes([data[pos], data[pos + 1]]);
        let rclass = u16::from_be_bytes([data[pos + 2], data[pos + 3]]);
        let ttl = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        let rdlen = u16::from_be_bytes([data[pos + 8], data[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > data.len() {
            break;
        }

        if rtype == 1 && rclass == 1 && rdlen == 4 {
            let ip = Ipv4Addr::new(data[pos], data[pos + 1], data[pos + 2], data[pos + 3]);
            if is_public_routable_ipv4(ip) {
                ips.push(ip);
                min_ttl = Some(min_ttl.map_or(ttl, |m| m.min(ttl)));
            }
        }
        pos += rdlen;
    }

    (ips, min_ttl.unwrap_or(300))
}

pub fn parse_a_records_unfiltered(data: &[u8]) -> Vec<Ipv4Addr> {
    let mut ips = Vec::new();
    if data.len() < 12 {
        return ips;
    }
    let qd_count = u16::from_be_bytes([data[4], data[5]]) as usize;
    let an_count = u16::from_be_bytes([data[6], data[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qd_count {
        if !skip_dns_name(data, &mut pos) || pos + 4 > data.len() {
            return ips;
        }
        pos += 4;
    }
    for _ in 0..an_count {
        if !skip_dns_name(data, &mut pos) || pos + 10 > data.len() {
            break;
        }
        let rtype = u16::from_be_bytes([data[pos], data[pos + 1]]);
        let rclass = u16::from_be_bytes([data[pos + 2], data[pos + 3]]);
        let rdlen = u16::from_be_bytes([data[pos + 8], data[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > data.len() {
            break;
        }
        if rtype == 1 && rclass == 1 && rdlen == 4 {
            ips.push(Ipv4Addr::new(data[pos], data[pos + 1], data[pos + 2], data[pos + 3]));
        }
        pos += rdlen;
    }
    ips
}

pub fn parse_aaaa_records(data: &[u8]) -> (Vec<Ipv6Addr>, u32) {
    let mut ips = Vec::new();
    let mut min_ttl: Option<u32> = None;
    if data.len() < 12 {
        return (ips, 300);
    }

    let qd_count = u16::from_be_bytes([data[4], data[5]]) as usize;
    let an_count = u16::from_be_bytes([data[6], data[7]]) as usize;
    let mut pos = 12usize;

    for _ in 0..qd_count {
        if !skip_dns_name(data, &mut pos) {
            return (ips, 300);
        }
        pos += 4;
        if pos > data.len() {
            return (ips, 300);
        }
    }

    for _ in 0..an_count {
        if !skip_dns_name(data, &mut pos) || pos + 10 > data.len() {
            break;
        }
        let rtype = u16::from_be_bytes([data[pos], data[pos + 1]]);
        let rclass = u16::from_be_bytes([data[pos + 2], data[pos + 3]]);
        let ttl = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        let rdlen = u16::from_be_bytes([data[pos + 8], data[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > data.len() {
            break;
        }

        if rtype == 28 && rclass == 1 && rdlen == 16 {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&data[pos..pos + 16]);
            let ip = Ipv6Addr::from(octets);
            if is_public_routable_ipv6(ip) {
                ips.push(ip);
                min_ttl = Some(min_ttl.map_or(ttl, |m| m.min(ttl)));
            }
        }
        pos += rdlen;
    }

    (ips, min_ttl.unwrap_or(300))
}

pub fn parse_aaaa_records_unfiltered(data: &[u8]) -> Vec<Ipv6Addr> {
    let mut ips = Vec::new();
    if data.len() < 12 {
        return ips;
    }
    let qd_count = u16::from_be_bytes([data[4], data[5]]) as usize;
    let an_count = u16::from_be_bytes([data[6], data[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qd_count {
        if !skip_dns_name(data, &mut pos) || pos + 4 > data.len() {
            return ips;
        }
        pos += 4;
    }
    for _ in 0..an_count {
        if !skip_dns_name(data, &mut pos) || pos + 10 > data.len() {
            break;
        }
        let rtype = u16::from_be_bytes([data[pos], data[pos + 1]]);
        let rclass = u16::from_be_bytes([data[pos + 2], data[pos + 3]]);
        let rdlen = u16::from_be_bytes([data[pos + 8], data[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > data.len() {
            break;
        }
        if rtype == 28 && rclass == 1 && rdlen == 16 {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&data[pos..pos + 16]);
            ips.push(Ipv6Addr::from(octets));
        }
        pos += rdlen;
    }
    ips
}

fn extract_min_ttl(data: &[u8]) -> Option<u32> {
    if data.len() < 12 {
        return None;
    }
    let qd_count = u16::from_be_bytes([data[4], data[5]]) as usize;
    let an_count = u16::from_be_bytes([data[6], data[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qd_count {
        if !skip_dns_name(data, &mut pos) || pos + 4 > data.len() {
            return None;
        }
        pos += 4;
    }
    let mut min_ttl: Option<u32> = None;
    for _ in 0..an_count {
        if !skip_dns_name(data, &mut pos) || pos + 10 > data.len() {
            break;
        }
        let ttl = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        let rdlen = u16::from_be_bytes([data[pos + 8], data[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > data.len() {
            break;
        }
        min_ttl = Some(min_ttl.map_or(ttl, |m| m.min(ttl)));
        pos += rdlen;
    }
    min_ttl
}

pub fn skip_dns_name(data: &[u8], pos: &mut usize) -> bool {
    let mut jumps = 0usize;
    while *pos < data.len() {
        let len = data[*pos];
        if len == 0 {
            *pos += 1;
            return true;
        }
        if (len & 0xC0) == 0xC0 {
            if *pos + 1 >= data.len() {
                return false;
            }
            *pos += 2;
            return true;
        }
        if (len & 0xC0) != 0 {
            return false;
        }
        *pos += 1 + len as usize;
        jumps += 1;
        if jumps > 64 {
            return false;
        }
    }
    false
}

/// Strict SSRF filter blocking private, loopback, link-local, CGNAT, benchmarking, documentation, and multicast IPv4s.
pub fn is_public_routable_ipv4(ip: Ipv4Addr) -> bool {
    let [b0, b1, b2, _b3] = ip.octets();
    if b0 == 0 {
        return false; // 0.0.0.0/8
    }
    if b0 == 10 {
        return false; // 10.0.0.0/8
    }
    if b0 == 100 && (64..=127).contains(&b1) {
        return false; // CGNAT 100.64.0.0/10
    }
    if b0 == 127 {
        return false; // Loopback 127.0.0.0/8
    }
    if b0 == 169 && b1 == 254 {
        return false; // Link-local 169.254.0.0/16
    }
    if b0 == 172 && (16..=31).contains(&b1) {
        return false; // RFC1918 172.16.0.0/12
    }
    if b0 == 192 && b1 == 0 && b2 == 0 {
        return false; // IETF Protocol Assignments 192.0.0.0/24
    }
    if b0 == 192 && b1 == 0 && b2 == 2 {
        return false; // TEST-NET-1 192.0.2.0/24
    }
    if b0 == 192 && b1 == 88 && b2 == 99 {
        return false; // Deprecated 6to4 relay anycast 192.88.99.0/24
    }
    if b0 == 192 && b1 == 168 {
        return false; // RFC1918 192.168.0.0/16
    }
    if b0 == 198 && (b1 == 18 || b1 == 19) {
        return false; // Benchmarking 198.18.0.0/15
    }
    if b0 == 198 && b1 == 51 && b2 == 100 {
        return false; // TEST-NET-2 198.51.100.0/24
    }
    if b0 == 203 && b1 == 0 && b2 == 113 {
        return false; // TEST-NET-3 203.0.113.0/24
    }
    if b0 >= 224 {
        return false; // Multicast & Reserved
    }
    true
}

/// Strict SSRF whitelist for IPv6: permits ONLY global unicast `2000::/3` minus documentation, Teredo, 6to4, and ORCHID ranges.
pub fn is_public_routable_ipv6(ip: Ipv6Addr) -> bool {
    let seg = ip.segments();
    if (seg[0] & 0xE000) != 0x2000 {
        return false;
    }
    if seg[0] == 0x2001 && seg[1] == 0x0DB8 {
        return false;
    }
    if seg[0] == 0x2001 && seg[1] == 0x0000 {
        return false;
    }
    if seg[0] == 0x2002 {
        return false;
    }
    if seg[0] == 0x2001 && seg[1] == 0x0002 && seg[2] == 0x0000 {
        return false; // Benchmarking 2001:2::/48
    }
    if seg[0] == 0x3FFF && seg[1] <= 0x0FFF {
        return false; // Documentation 3fff::/20 (RFC 9637)
    }
    if seg[0] == 0x2001 && ((seg[1] & 0xFFF0) == 0x0010 || (seg[1] & 0xFFF0) == 0x0020) {
        return false;
    }
    true
}

pub fn is_public_routable_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_routable_ipv4(v4),
        IpAddr::V6(v6) => is_public_routable_ipv6(v6),
    }
}

fn cache_ttl_for_doh_rcode(rcode: u8, extracted_ttl: Option<u32>) -> Option<u32> {
    if rcode == 0 {
        Some(extracted_ttl.unwrap_or(60).clamp(30, 600))
    } else if rcode == 3 {
        Some(extracted_ttl.unwrap_or(15).clamp(5, 15))
    } else {
        None
    }
}

fn parse_custom_dot_url(raw: &str) -> Option<(String, String)> {
    let stripped = raw
        .trim()
        .strip_prefix("tls://")
        .or_else(|| raw.trim().strip_prefix("dot://"))?;
    let (hostport, sni_override) = match stripped.split_once('#') {
        Some((hp, s)) if !s.trim().is_empty() => (hp.trim(), Some(s.trim().to_string())),
        _ => (stripped.trim(), None),
    };
    let hostport = hostport.trim_end_matches('/');
    if hostport.is_empty() {
        return None;
    }
    let (host, addr_port) = if hostport.starts_with('[') {
        let end = hostport.find(']')?;
        let h = &hostport[1..end];
        if hostport[end + 1..].starts_with(':') {
            (h.to_string(), hostport.to_string())
        } else {
            (h.to_string(), format!("{}:853", hostport))
        }
    } else if let Some((h, _p)) = hostport.rsplit_once(':') {
        (h.to_string(), hostport.to_string())
    } else {
        (hostport.to_string(), format!("{}:853", hostport))
    };
    let sni = sni_override.unwrap_or(host);
    Some((addr_port, sni))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssrf_filter_blocks_all_reserved_and_private_blocks() {
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(192, 168, 137, 1)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(10, 0, 0, 5)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(100, 64, 0, 1)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(198, 18, 0, 1)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(198, 51, 100, 4)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(203, 0, 113, 9)));
        assert!(!is_public_routable_ipv4(Ipv4Addr::new(224, 0, 0, 1)));
        assert!(is_public_routable_ipv4(Ipv4Addr::new(1, 1, 1, 1)));
        assert!(is_public_routable_ipv4(Ipv4Addr::new(162, 159, 135, 234)));

        assert!(!is_public_routable_ipv6(Ipv6Addr::LOCALHOST));
        assert!(!is_public_routable_ipv6("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!is_public_routable_ipv6("64:ff9b::127.0.0.1".parse().unwrap()));
        assert!(!is_public_routable_ipv6("2002:7f00:0001::".parse().unwrap()));
        assert!(!is_public_routable_ipv6("2001::1".parse().unwrap()));
        assert!(!is_public_routable_ipv6("fec0::1".parse().unwrap()));
        assert!(!is_public_routable_ipv6("fe80::1".parse().unwrap()));
        assert!(!is_public_routable_ipv6("fc00::1".parse().unwrap()));
        assert!(is_public_routable_ipv6("2606:4700:4700::1111".parse().unwrap()));
    }

    #[tokio::test]
    async fn cancelled_owner_releases_dns_waiters_and_key() {
        let doh = DohClient::default();
        let guard = doh.acquire_singleflight("A:test").await.unwrap();
        let follower = doh.acquire_singleflight("A:test");
        tokio::pin!(follower);
        assert!(futures_util::poll!(&mut follower).is_pending());
        drop(guard);
        assert!(follower.await.is_none());
        assert!(doh.acquire_singleflight("A:test").await.is_some());
    }

    #[tokio::test]
    async fn singleflight_avoids_lost_wakeup_when_owner_drops_before_follower_poll() {
        let doh = std::sync::Arc::new(DohClient::default());
        let guard = doh.acquire_singleflight("A:wakeup").await.unwrap();
        let doh_f = std::sync::Arc::clone(&doh);
        let notify_ready = std::sync::Arc::new(Notify::new());
        let _ = notify_ready;
        // Release guard immediately after follower enables its waiter via acquire_singleflight.
        let waiter = tokio::spawn(async move {
            let res = tokio::time::timeout(
                Duration::from_millis(250),
                doh_f.acquire_singleflight("A:wakeup"),
            )
            .await;
            res.map(|opt| opt.is_none())
        });
        tokio::task::yield_now().await;
        drop(guard);
        assert!(waiter.await.unwrap().unwrap());
    }

    #[test]
    fn auto_endpoints_never_contain_quad9() {
        assert!(!AUTO_ENDPOINTS.iter().any(|e| e.contains("9.9.9.9")));
    }

    #[test]
    fn measured_gsb_transport_is_first_only_for_its_provider() {
        use crate::gsb::Transport;
        let client = DohClient::new(DohProvider::Google);
        client.gsb.store(true, Ordering::Relaxed);
        let urls = endpoints_for_provider(DohProvider::Google);
        for (transport, expected) in [
            (Transport::Secondary, Endpoint::Https("https://8.8.4.4/dns-query")),
            (Transport::Dot, Endpoint::Tls("8.8.8.8:853", "dns.google")),
        ] {
            client.set_gsb_preference(Some(DnsChoice { provider: DohProvider::Google, transport }));
            let eps = client.adaptive_endpoints(DohProvider::Google, urls);
            assert_eq!(eps[0], expected);
            assert_eq!(eps.iter().filter(|e| **e == expected).count(), 1);
            let cf = endpoints_for_provider(DohProvider::Cloudflare);
            assert_eq!(client.adaptive_endpoints(DohProvider::Cloudflare, cf)[0], Endpoint::Https(cf[0]));
        }
        client.set_dot_fallback(false);
        assert_eq!(client.adaptive_endpoints(DohProvider::Google, urls)[0], Endpoint::Https(urls[0]));
    }

    #[test]
    fn doh_cache_skips_servfail_refused_and_caps_nxdomain() {
        assert_eq!(cache_ttl_for_doh_rcode(0, Some(120)), Some(120));
        assert_eq!(cache_ttl_for_doh_rcode(0, None), Some(60));
        assert_eq!(cache_ttl_for_doh_rcode(3, Some(300)), Some(15));
        assert_eq!(cache_ttl_for_doh_rcode(3, None), Some(15));
        assert_eq!(cache_ttl_for_doh_rcode(1, Some(60)), None); // FORMERR
        assert_eq!(cache_ttl_for_doh_rcode(2, Some(60)), None); // SERVFAIL
        assert_eq!(cache_ttl_for_doh_rcode(5, Some(60)), None); // REFUSED
    }

    #[test]
    fn try_build_dns_query_rejects_invalid_labels_and_new_ssrf_ranges() {
        let too_long = format!("{}.com", "a".repeat(64));
        assert!(try_build_dns_query(&too_long, 1).is_none());
        assert!(try_build_dns_query("a..b.com", 1).is_none());
        assert!(try_build_dns_query("", 1).is_none());
        assert!(try_build_dns_query("example.com", 1).is_some());

        assert!(!is_public_routable_ipv4(Ipv4Addr::new(192, 88, 99, 1)));
        assert!(!is_public_routable_ipv6("2001:2::1".parse().unwrap()));
        assert!(!is_public_routable_ipv6("3fff::1".parse().unwrap()));
    }

    #[tokio::test]
    async fn custom_doh_and_dot_reject_private_and_loopback_ips() {
        let doh = DohClient::new(DohProvider::Custom);
        let q = build_dns_query("example.com", 1);
        assert!(doh.post_custom_doh("https://127.0.0.1/dns-query", &q).await.is_err());
        assert!(doh.post_custom_doh("https://192.168.1.1/dns-query", &q).await.is_err());
        assert!(doh.post_custom_doh("https://[::1]/dns-query", &q).await.is_err());
        doh.set_custom_url("tls://127.0.0.1:853");
        assert!(doh.exchange_raw_uncached(&q).await.is_none());
        doh.set_custom_url("tls://10.0.0.1:853");
        assert!(doh.exchange_raw_uncached(&q).await.is_none());
    }
}
