use futures_util::stream::{FuturesUnordered, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Semaphore};

use crate::config::{normalize_test_host, BypassMode, FallbackRelayConfig, IspPreset, RelayRoutingMode};
use crate::connect_proxy::relay_via_fallback;
use crate::doh::DohClient;
use crate::log_bus::log_line;
use crate::matcher::{DomainMatcher, ExclusionShield};
use crate::process_tracker::ProcessTracker;
use crate::strategies::{StrategyStore, HTTP_STRATEGIES};
use crate::tls_parser::{
    build_tls13_client_hello, is_hello_retry_request, parse_client_hello_sni,
    read_full_client_hello, read_post_hrr_client_hello, wrap_tls_record, PostHrrResult,
    MAX_CLIENT_HELLO_BYTES,
};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(3000);
const REPLY_TIMEOUT: Duration = Duration::from_millis(2500);
const BLACKHOLE_CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const HAPPY_EYEBALLS_STAGGER: Duration = Duration::from_millis(150);
const MAX_RECENT_FAILURES: usize = 200;
const FAILURE_WINDOW: Duration = Duration::from_secs(45);
const MAX_CONCURRENT_CONNS: usize = 512;
const MAX_CONNS_PER_REMOTE_PEER: usize = 64;

/// Sanitizes untrusted hostnames (SNI / HTTP Host) before writing into logs or diagnostic bundles.
pub fn sanitize_log_host(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        .take(253)
        .collect()
}

pub(crate) struct RemotePeerGuard {
    map: Arc<Mutex<HashMap<IpAddr, usize>>>,
    ip: IpAddr,
}

impl Drop for RemotePeerGuard {
    fn drop(&mut self) {
        let mut g = self.map.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = g.get_mut(&self.ip) {
            if *c <= 1 {
                g.remove(&self.ip);
            } else {
                *c -= 1;
            }
        }
    }
}

pub(crate) fn try_acquire_remote_peer(
    map: &Arc<Mutex<HashMap<IpAddr, usize>>>,
    ip: IpAddr,
) -> Option<RemotePeerGuard> {
    if ip.is_loopback() {
        return None;
    }
    let mut g = map.lock().unwrap_or_else(|e| e.into_inner());
    let entry = g.entry(ip).or_insert(0);
    if *entry >= MAX_CONNS_PER_REMOTE_PEER {
        return None;
    }
    *entry += 1;
    Some(RemotePeerGuard {
        map: Arc::clone(map),
        ip,
    })
}

fn has_remote_peer_slot(map: &Arc<Mutex<HashMap<IpAddr, usize>>>, ip: IpAddr) -> Option<Option<RemotePeerGuard>> {
    if ip.is_loopback() {
        return Some(None);
    }
    try_acquire_remote_peer(map, ip).map(Some)
}

fn map_offset_into_wrapped_tls(raw_offset: usize) -> usize {
    let rel = raw_offset.saturating_sub(5);
    rel + 5 * ((rel / 16384) + 1)
}

#[derive(Debug, Clone, Copy)]
pub struct IpSubnet {
    pub addr: Ipv4Addr,
    pub prefix_len: u8,
}

impl IpSubnet {
    pub fn contains(self, ip: Ipv4Addr) -> bool {
        let p = self.prefix_len.min(32);
        if p == 0 {
            return true;
        }
        let mask = u32::MAX << (32 - p);
        (u32::from(self.addr) & mask) == (u32::from(ip) & mask)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnoseResult {
    pub input: String,
    pub domain: Option<String>,
    pub success: bool,
    pub status: String,
    pub strategy: Option<String>,
    pub resolved_ip: Option<String>,
    pub latency_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProxyMetrics {
    pub active_connections: usize,
    pub total_bypassed: u64,
    pub avg_latency_ms: u64,
    pub http_active: bool,
}

pub struct UpstreamAttemptResult {
    pub stream: TcpStream,
    pub first_reply: Vec<u8>,
    pub ip: IpAddr,
    pub strategy: String,
    pub latency_ms: u64,
}

pub enum StrategyOutcome {
    Connected(UpstreamAttemptResult),
    TcpConnectFailed,
    DpiBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassFailureReason {
    DnsEmpty,
    TcpConnectFailed,
    DpiBlocked,
    Blackholed,
}

impl BypassFailureReason {
    pub fn as_tag(self) -> &'static str {
        match self {
            Self::DnsEmpty => "fail_dns",
            Self::TcpConnectFailed => "fail_tcp",
            Self::DpiBlocked => "fail_dpi",
            Self::Blackholed => "fail_blackhole",
        }
    }
}

fn is_twitter_x_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    h == "x.com"
        || h.ends_with(".x.com")
        || h == "twitter.com"
        || h.ends_with(".twitter.com")
        || h == "twimg.com"
        || h.ends_with(".twimg.com")
        || h == "t.co"
}

type ClientHitStore = Arc<RwLock<HashMap<String, u64>>>;

pub struct SniProxy {
    matcher: Arc<DomainMatcher>,
    shield: Arc<ExclusionShield>,
    doh: Arc<DohClient>,
    strategies: Arc<StrategyStore>,
    https_port: u16,
    http_port: u16,
    enable_http: AtomicBool,
    isp_preset: RwLock<IspPreset>,
    bypass_mode: RwLock<BypassMode>,
    hotspot_subnet: RwLock<Option<IpSubnet>>,
    fallback_relay: RwLock<Option<FallbackRelayConfig>>,

    active_connections: AtomicUsize,
    total_bypassed: AtomicU64,
    latency_sum_ms: AtomicU64,
    latency_count: AtomicU64,
    http_active: AtomicBool,
    hotspot_https_bound: AtomicBool,
    recent_failures: Mutex<VecDeque<(String, Instant)>>,
    blackhole_cache: RwLock<HashMap<String, Instant>>,
    process_tracker: RwLock<Option<Arc<ProcessTracker>>>,
    always_relay: RwLock<Option<Arc<DomainMatcher>>>,
    hotspot_client_hits: RwLock<Option<ClientHitStore>>,
    conn_sem: Arc<Semaphore>,
    remote_peers: Arc<Mutex<HashMap<IpAddr, usize>>>,

    running: AtomicBool,
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
}

impl SniProxy {
    pub fn new(
        matcher: Arc<DomainMatcher>,
        shield: Arc<ExclusionShield>,
        doh: Arc<DohClient>,
        strategies: Arc<StrategyStore>,
        https_port: u16,
        http_port: u16,
        enable_http: bool,
    ) -> Self {
        Self {
            matcher,
            shield,
            doh,
            strategies,
            https_port,
            http_port,
            enable_http: AtomicBool::new(enable_http),
            isp_preset: RwLock::new(IspPreset::Auto),
            bypass_mode: RwLock::new(BypassMode::Balanced),
            hotspot_subnet: RwLock::new(None),
            fallback_relay: RwLock::new(None),
            active_connections: AtomicUsize::new(0),
            total_bypassed: AtomicU64::new(0),
            latency_sum_ms: AtomicU64::new(0),
            latency_count: AtomicU64::new(0),
            http_active: AtomicBool::new(false),
            hotspot_https_bound: AtomicBool::new(false),
            recent_failures: Mutex::new(VecDeque::with_capacity(MAX_RECENT_FAILURES)),
            blackhole_cache: RwLock::new(HashMap::new()),
            process_tracker: RwLock::new(None),
            always_relay: RwLock::new(None),
            hotspot_client_hits: RwLock::new(None),
            conn_sem: Arc::new(Semaphore::new(MAX_CONCURRENT_CONNS)),
            remote_peers: Arc::new(Mutex::new(HashMap::new())),
            running: AtomicBool::new(false),
            stop_tx: Mutex::new(None),
        }
    }

    pub fn attach_extensions(
        &self,
        tracker: Arc<ProcessTracker>,
        always_relay: Arc<DomainMatcher>,
        client_hits: Arc<RwLock<HashMap<String, u64>>>,
    ) {
        *self.process_tracker.write().unwrap_or_else(|e| e.into_inner()) = Some(tracker);
        *self.always_relay.write().unwrap_or_else(|e| e.into_inner()) = Some(always_relay);
        *self.hotspot_client_hits.write().unwrap_or_else(|e| e.into_inner()) = Some(client_hits);
    }

    pub fn is_blackholed(&self, host: &str) -> bool {
        let key = host.trim().to_ascii_lowercase();
        let guard = self.blackhole_cache.read().unwrap_or_else(|e| e.into_inner());
        guard
            .get(&key)
            .map(|exp| Instant::now() < *exp)
            .unwrap_or(false)
    }

    pub fn mark_blackholed(&self, host: &str) {
        let key = host.trim().to_ascii_lowercase();
        let mut guard = self.blackhole_cache.write().unwrap_or_else(|e| e.into_inner());
        if guard.len() > 2000 {
            guard.clear();
        }
        guard.insert(key, Instant::now() + BLACKHOLE_CACHE_TTL);
    }

    pub fn clear_blackhole_cache(&self) {
        self.blackhole_cache.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn should_always_relay(&self, host: &str) -> bool {
        let opt = self
            .always_relay
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        opt.map(|m| m.is_matched(host)).unwrap_or(false)
    }

    pub fn record_hotspot_hit(&self, peer_ip: IpAddr) {
        if peer_ip.is_loopback() {
            return;
        }
        let opt = self
            .hotspot_client_hits
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(map) = opt {
            let mut guard = map.write().unwrap_or_else(|e| e.into_inner());
            if guard.len() > 256 {
                guard.clear();
            }
            *guard.entry(peer_ip.to_string()).or_insert(0) += 1;
        }
    }

    pub fn process_tracker(&self) -> Option<Arc<ProcessTracker>> {
        self.process_tracker
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn update_settings(
        &self,
        isp: IspPreset,
        mode: BypassMode,
        enable_http: bool,
        hotspot_subnet: Option<IpSubnet>,
        fallback_relay: Option<FallbackRelayConfig>,
    ) {
        *self.isp_preset.write().unwrap_or_else(|e| e.into_inner()) = isp;
        *self.bypass_mode.write().unwrap_or_else(|e| e.into_inner()) = mode;
        self.enable_http.store(enable_http, Ordering::Relaxed);
        *self.hotspot_subnet.write().unwrap_or_else(|e| e.into_inner()) = hotspot_subnet;
        *self.fallback_relay.write().unwrap_or_else(|e| e.into_inner()) = fallback_relay;
    }

    pub fn hotspot_https_bound(&self) -> bool {
        self.hotspot_https_bound.load(Ordering::Relaxed)
    }

    pub fn metrics(&self) -> ProxyMetrics {
        let count = self.latency_count.load(Ordering::Relaxed);
        let avg = self
            .latency_sum_ms
            .load(Ordering::Relaxed)
            .checked_div(count)
            .unwrap_or(0);
        ProxyMetrics {
            active_connections: self.active_connections.load(Ordering::Relaxed),
            total_bypassed: self.total_bypassed.load(Ordering::Relaxed),
            avg_latency_ms: avg,
            http_active: self.http_active.load(Ordering::Relaxed),
        }
    }

    pub fn record_bypass_success(&self, latency_ms: u64) {
        self.total_bypassed.fetch_add(1, Ordering::Relaxed);
        self.latency_sum_ms.fetch_add(latency_ms, Ordering::Relaxed);
        self.latency_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_failure(&self, host: &str) {
        let mut guard = self.recent_failures.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        while let Some((_, at)) = guard.front() {
            if now.saturating_duration_since(*at) > FAILURE_WINDOW
                || guard.len() >= MAX_RECENT_FAILURES
            {
                guard.pop_front();
            } else {
                break;
            }
        }
        guard.push_back((host.to_ascii_lowercase(), now));
    }

    pub fn recent_failed_domains(&self, window_secs: u64) -> Vec<String> {
        let cutoff = Duration::from_secs(window_secs.max(5));
        let now = Instant::now();
        let guard = self.recent_failures.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for (h, at) in guard.iter().rev() {
            if now.saturating_duration_since(*at) <= cutoff && !out.contains(h) {
                out.push(h.clone());
            }
        }
        out
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn isp_preset(&self) -> IspPreset {
        *self.isp_preset.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn preferred_strategy_for(&self, host: &str) -> String {
        if let Some((learned, _)) = self.strategies.get_with_inheritance(host) {
            if crate::strategies::is_valid_tls_strategy(&learned, false) {
                return learned;
            }
        }
        "tlsrec".to_string()
    }

    pub fn bypass_mode(&self) -> BypassMode {
        *self.bypass_mode.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn fallback_relay(&self) -> Option<FallbackRelayConfig> {
        self.fallback_relay.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub async fn start(self: &Arc<Self>) -> std::io::Result<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.hotspot_https_bound.store(false, Ordering::Relaxed);
        let (stop_tx, stop_rx) = watch::channel(false);
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);

        let loopback_https = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.https_port);
        let listener = match TcpListener::bind(loopback_https).await {
            Ok(l) => l,
            Err(e) => {
                self.running.store(false, Ordering::SeqCst);
                return Err(e);
            }
        };
        let me = Arc::clone(self);
        let rx = stop_rx.clone();
        tokio::spawn(async move { me.accept_https_loop(listener, rx).await });
        log_line(format!("SNI Proxy başladı: {}", loopback_https));

        let hs = *self.hotspot_subnet.read().unwrap_or_else(|e| e.into_inner());
        if let Some(sub) = hs {
            let hs_https = SocketAddr::new(IpAddr::V4(sub.addr), self.https_port);
            match TcpListener::bind(hs_https).await {
                Ok(l) => {
                    self.hotspot_https_bound.store(true, Ordering::Relaxed);
                    let me = Arc::clone(self);
                    let rx = stop_rx.clone();
                    tokio::spawn(async move { me.accept_https_loop(l, rx).await });
                    log_line(format!("SNI Proxy Hotspot aktif: {}", hs_https));
                }
                Err(e) => {
                    log_line(format!("Hotspot SNI bind atlandı ({}): {}", hs_https, e));
                }
            }
        }

        if self.enable_http.load(Ordering::Relaxed) && self.http_port > 0 {
            let loopback_http = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.http_port);
            match TcpListener::bind(loopback_http).await {
                Ok(l) => {
                    self.http_active.store(true, Ordering::Relaxed);
                    let me = Arc::clone(self);
                    let rx = stop_rx.clone();
                    tokio::spawn(async move { me.accept_http_loop(l, rx).await });
                    log_line(format!("HTTP Proxy başladı: {}", loopback_http));
                }
                Err(e) => {
                    self.http_active.store(false, Ordering::Relaxed);
                    log_line(format!(
                        "HTTP :{} atlandı (port meşgul olabilir): {}",
                        self.http_port, e
                    ));
                }
            }
            if let Some(sub) = hs {
                let hs_http = SocketAddr::new(IpAddr::V4(sub.addr), self.http_port);
                if let Ok(l) = TcpListener::bind(hs_http).await {
                    let me = Arc::clone(self);
                    let rx = stop_rx.clone();
                    tokio::spawn(async move { me.accept_http_loop(l, rx).await });
                    log_line(format!("HTTP Proxy Hotspot aktif: {}", hs_http));
                }
            }
        }

        Ok(())
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.http_active.store(false, Ordering::Relaxed);
        self.hotspot_https_bound.store(false, Ordering::Relaxed);
        if let Some(tx) = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(true);
        }
    }

    fn is_source_allowed(&self, peer: IpAddr) -> bool {
        if peer.is_loopback() {
            return true;
        }
        if let (IpAddr::V4(p4), Some(sub)) = (peer, *self.hotspot_subnet.read().unwrap_or_else(|e| e.into_inner())) {
            return sub.contains(p4);
        }
        false
    }

    fn is_remote_hotspot_peer(&self, peer: IpAddr) -> bool {
        if peer.is_loopback() {
            return false;
        }
        let hs_self = self
            .hotspot_subnet
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .map(|s| IpAddr::V4(s.addr));
        Some(peer) != hs_self
    }

    async fn accept_https_loop(
        self: Arc<Self>,
        listener: TcpListener,
        mut stop_rx: watch::Receiver<bool>,
    ) {
        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() { break; }
                }
                res = listener.accept() => {
                    match res {
                        Ok((client, peer)) => {
                            if !self.is_source_allowed(peer.ip()) {
                                continue;
                            }
                            let Some(peer_guard) = has_remote_peer_slot(&self.remote_peers, peer.ip()) else {
                                continue;
                            };
                            let Ok(permit) = Arc::clone(&self.conn_sem).try_acquire_owned() else {
                                continue;
                            };
                            let is_hotspot = self.is_remote_hotspot_peer(peer.ip());
                            if is_hotspot {
                                self.record_hotspot_hit(peer.ip());
                            }
                            let me = Arc::clone(&self);
                            tokio::spawn(async move {
                                let _p = permit;
                                let _pg = peer_guard;
                                me.handle_https_client(client, peer, is_hotspot).await;
                            });
                        }
                        Err(_) => {
                            if !self.running.load(Ordering::Relaxed) { break; }
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    }
                }
            }
        }
    }

    async fn accept_http_loop(
        self: Arc<Self>,
        listener: TcpListener,
        mut stop_rx: watch::Receiver<bool>,
    ) {
        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() { break; }
                }
                res = listener.accept() => {
                    match res {
                        Ok((client, peer)) => {
                            if !self.is_source_allowed(peer.ip()) {
                                continue;
                            }
                            let Some(peer_guard) = has_remote_peer_slot(&self.remote_peers, peer.ip()) else {
                                continue;
                            };
                            let Ok(permit) = Arc::clone(&self.conn_sem).try_acquire_owned() else {
                                continue;
                            };
                            let is_hotspot = self.is_remote_hotspot_peer(peer.ip());
                            let me = Arc::clone(&self);
                            tokio::spawn(async move {
                                let _p = permit;
                                let _pg = peer_guard;
                                me.handle_http_client(client, peer, is_hotspot).await;
                            });
                        }
                        Err(_) => {
                            if !self.running.load(Ordering::Relaxed) { break; }
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    }
                }
            }
        }
    }

    async fn handle_https_client(
        self: Arc<Self>,
        mut client: TcpStream,
        peer: SocketAddr,
        is_hotspot: bool,
    ) {
        let _conn_guard = ActiveConnGuard::new(&self.active_connections);
        let _ = client.set_nodelay(true);

        let tracker = self.process_tracker();
        let app_name = if !is_hotspot {
            tracker
                .as_ref()
                .and_then(|t| t.lookup_peer(peer, self.https_port))
        } else {
            None
        };

        let raw = match tokio::time::timeout(
            Duration::from_secs(5),
            read_full_client_hello(&mut client, MAX_CLIENT_HELLO_BYTES),
        )
        .await
        {
            Ok(Ok(buf)) => buf,
            _ => return,
        };

        let Some(sni) = parse_client_hello_sni(&raw) else {
            return;
        };
        if sni.host.is_empty() || self.shield.is_excluded(&sni.host) {
            return;
        }

        // Per-app .exe Exclusion Shield: pass through unmodified even on shared CDNs!
        if let (Some(ref t), Some(ref app)) = (&tracker, &app_name) {
            if t.is_app_excluded(app) {
                let mut ips: Vec<IpAddr> = self
                    .doh
                    .resolve_a(&sni.host, false)
                    .await
                    .into_iter()
                    .map(IpAddr::V4)
                    .collect();
                if ips.is_empty() {
                    ips = self
                        .doh
                        .resolve_aaaa(&sni.host, false)
                        .await
                        .into_iter()
                        .map(IpAddr::V6)
                        .collect();
                }
                if let Ok((mut up, _)) =
                    connect_happy_eyeballs(&ips, 443, CONNECT_TIMEOUT).await
                {
                    let _ = up.set_nodelay(true);
                    let normalized = wrap_tls_record(raw[1], raw[2], &raw[5..]);
                    if up.write_all(&normalized).await.is_ok() {
                        t.record_event(Some(app), &sni.host, 443, "excluded", ".exe kalkanı");
                        let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                    }
                }
                return;
            }
        }

        if !self.matcher.is_matched(&sni.host) {
            log_line(format!("REDDEDİLDİ (liste dışı): {}", sanitize_log_host(&sni.host)));
            return;
        }

        // Fast-path AllWebExceptShield / Always-Relay / IP-blackhole cache (never exposed to untrusted Hotspot peers!)
        if !is_hotspot {
            if let Some(relay) = self.fallback_relay() {
                let all_web = relay.routing_mode == RelayRoutingMode::AllWebExceptShield;
                if relay.enabled
                    && !relay.url.trim().is_empty()
                    && (all_web || self.should_always_relay(&sni.host) || self.is_blackholed(&sni.host))
                {
                    let normalized = wrap_tls_record(raw[1], raw[2], &raw[5..]);
                    if relay_via_fallback(&mut client, &relay, &sni.host, 443, &normalized, &self.doh, 0).await {
                        if let Some(ref t) = tracker {
                            t.record_event(
                                app_name.as_deref(),
                                &sni.host,
                                443,
                                "relay",
                                if all_web { "Web tüneli" } else { "Hızlı relay" },
                            );
                        }
                        return;
                    }
                }
            }
        }

        let allow_oob = !is_hotspot && self.bypass_mode().allows_oob();
        let Some(attempt) = self
            .establish_tls_bypass(&sni.host, 443, &raw, sni.offset, sni.length, allow_oob)
            .await
        else {
            // Optional last-resort relay on SniProxy (local PC only)
            if !is_hotspot {
                if let Some(relay) = self.fallback_relay() {
                    if relay.enabled && !relay.url.trim().is_empty() {
                        let normalized = wrap_tls_record(raw[1], raw[2], &raw[5..]);
                        if relay_via_fallback(&mut client, &relay, &sni.host, 443, &normalized, &self.doh, 0).await {
                            self.mark_blackholed(&sni.host);
                            if let Some(ref t) = tracker {
                                t.record_event(
                                    app_name.as_deref(),
                                    &sni.host,
                                    443,
                                    "relay",
                                    "Son çare relay",
                                );
                            }
                            return;
                        }
                    }
                }
            }
            self.record_failure(&sni.host);
            if let Some(ref t) = tracker {
                t.record_event(app_name.as_deref(), &sni.host, 443, "failed", "Aşılamadı");
            }
            log_line(format!("Aşılamadı (tüm stratejiler denendi): {}", sanitize_log_host(&sni.host)));
            return;
        };

        self.record_bypass_success(attempt.latency_ms);
        if let Some(ref t) = tracker {
            t.record_event(
                app_name.as_deref(),
                &sni.host,
                443,
                "bypass",
                format!("{} · {} ms", attempt.strategy, attempt.latency_ms),
            );
        }
        log_line(format!(
            "{} -> {} [{} · {} ms{}]",
            sanitize_log_host(&sni.host),
            attempt.ip,
            attempt.strategy,
            attempt.latency_ms,
            if is_hotspot { " · hotspot" } else { "" }
        ));

        let mut upstream = attempt.stream;
        if client.write_all(&attempt.first_reply).await.is_err() {
            return;
        }
        let _ = client.flush().await;

        if is_hello_retry_request(&attempt.first_reply) {
            match tokio::time::timeout(
                Duration::from_secs(5),
                read_post_hrr_client_hello(&mut client, &mut upstream, MAX_CLIENT_HELLO_BYTES),
            )
            .await
            {
                Ok(Ok(PostHrrResult::SecondHello(hello2))) => {
                    if let Some(sni2) = parse_client_hello_sni(&hello2) {
                        if send_client_hello(
                            &mut upstream,
                            &hello2,
                            sni2.offset,
                            sni2.length,
                            &attempt.strategy,
                        )
                        .await
                        .is_err()
                        {
                            return;
                        }
                    } else {
                        let normalized2 = wrap_tls_record(hello2[1], hello2[2], &hello2[5..]);
                        if upstream.write_all(&normalized2).await.is_err() {
                            return;
                        }
                    }
                }
                Ok(Ok(PostHrrResult::PassThrough)) => {}
                _ => return,
            }
        }

        let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut upstream, 16384, 65536).await;
    }

    /// Connects to `host:port` via DoH + fast-path learned strategy + auto-decay circuit breaker
    /// + IPv4/IPv6 interleaved RFC 8305 Happy Eyeballs + parallel strategy racing.
    pub async fn establish_tls_bypass(
        &self,
        host: &str,
        port: u16,
        raw_hello: &[u8],
        sni_offset: usize,
        sni_length: usize,
        allow_oob: bool,
    ) -> Option<UpstreamAttemptResult> {
        self.establish_tls_bypass_with_fallback_ip(
            host,
            port,
            raw_hello,
            sni_offset,
            sni_length,
            allow_oob,
            false,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn establish_tls_bypass_ex(
        &self,
        host: &str,
        port: u16,
        raw_hello: &[u8],
        sni_offset: usize,
        sni_length: usize,
        allow_oob: bool,
        skip_first: bool,
    ) -> Option<UpstreamAttemptResult> {
        self.establish_tls_bypass_with_fallback_ip(
            host,
            port,
            raw_hello,
            sni_offset,
            sni_length,
            allow_oob,
            skip_first,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn establish_tls_bypass_with_fallback_ip(
        &self,
        host: &str,
        port: u16,
        raw_hello: &[u8],
        sni_offset: usize,
        sni_length: usize,
        allow_oob: bool,
        skip_first: bool,
        fallback_ip: Option<IpAddr>,
    ) -> Option<UpstreamAttemptResult> {
        self.establish_tls_bypass_detailed(
            host,
            port,
            raw_hello,
            sni_offset,
            sni_length,
            allow_oob,
            skip_first,
            fallback_ip,
        )
        .await
        .ok()
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn establish_tls_bypass_detailed(
        &self,
        host: &str,
        port: u16,
        raw_hello: &[u8],
        sni_offset: usize,
        sni_length: usize,
        allow_oob: bool,
        skip_first: bool,
        fallback_ip: Option<IpAddr>,
    ) -> Result<UpstreamAttemptResult, BypassFailureReason> {
        let mut ips_v4: Vec<IpAddr> = self
            .doh
            .resolve_a(host, false)
            .await
            .into_iter()
            .map(IpAddr::V4)
            .collect();
        let mut ips_v6: Vec<IpAddr> = Vec::new();
        if ips_v4.is_empty() {
            ips_v6 = self
                .doh
                .resolve_aaaa(host, false)
                .await
                .into_iter()
                .map(IpAddr::V6)
                .collect();
        }
        let mut initial_ips = interleave_ips(&ips_v4, &ips_v6, 4);
        if let Some(fb) = fallback_ip {
            let is_safe_fb = match fb {
                IpAddr::V4(v4) => crate::doh::is_public_routable_ipv4(v4),
                IpAddr::V6(v6) => crate::doh::is_public_routable_ipv6(v6),
            };
            if is_safe_fb && !initial_ips.contains(&fb) && initial_ips.len() < 4 {
                initial_ips.push(fb);
            }
        }
        if initial_ips.is_empty() {
            return Err(BypassFailureReason::DnsEmpty);
        }

        let candidates =
            self.strategies
                .build_candidates(host, self.isp_preset(), self.bypass_mode(), allow_oob);
        if candidates.is_empty() {
            return Err(BypassFailureReason::DpiBlocked);
        }

        let learned_key = self
            .strategies
            .get_with_inheritance_key(host)
            .map(|(_s, k, _inh)| k);
        let first_idx = if skip_first && candidates.len() > 1 { 1 } else { 0 };
        let first_strat = candidates[first_idx].clone();
        match try_strategy_on_ips(&initial_ips, port, raw_hello, sni_offset, sni_length, &first_strat).await {
            StrategyOutcome::Connected(hit) => {
                self.strategies.set(host, &hit.strategy);
                self.strategies.record_success(host);
                return Ok(hit);
            }
            StrategyOutcome::TcpConnectFailed => {
                // Fast fail to refreshed DoH + IPv6 AAAA before giving up (don't waste 30s on IP-blackholed IPv4!)
                ips_v4 = self
                    .doh
                    .resolve_a(host, true)
                    .await
                    .into_iter()
                    .map(IpAddr::V4)
                    .collect();
                ips_v6 = self
                    .doh
                    .resolve_aaaa(host, false)
                    .await
                    .into_iter()
                    .map(IpAddr::V6)
                    .collect();
                let retry_ips = interleave_ips(&ips_v4, &ips_v6, 4);
                if retry_ips.is_empty() {
                    self.mark_blackholed(host);
                    return Err(BypassFailureReason::Blackholed);
                }
                match try_strategy_on_ips(&retry_ips, port, raw_hello, sni_offset, sni_length, &first_strat).await {
                    StrategyOutcome::Connected(hit) => {
                        self.strategies.set(host, &hit.strategy);
                        self.strategies.record_success(host);
                        return Ok(hit);
                    }
                    StrategyOutcome::DpiBlocked => {
                        initial_ips = retry_ips;
                    }
                    StrategyOutcome::TcpConnectFailed => {
                        if !ips_v6.is_empty() {
                            match try_strategy_on_ips(&ips_v6, port, raw_hello, sni_offset, sni_length, &first_strat).await {
                                StrategyOutcome::Connected(hit) => {
                                    self.strategies.set(host, &hit.strategy);
                                    self.strategies.record_success(host);
                                    return Ok(hit);
                                }
                                StrategyOutcome::DpiBlocked => {
                                    initial_ips = ips_v6;
                                }
                                StrategyOutcome::TcpConnectFailed => {
                                    self.mark_blackholed(host);
                                    return Err(BypassFailureReason::TcpConnectFailed);
                                }
                            }
                        } else {
                            self.mark_blackholed(host);
                            return Err(BypassFailureReason::TcpConnectFailed);
                        }
                    }
                }
            }
            StrategyOutcome::DpiBlocked => {
                if let Some(ref lkey) = learned_key {
                    if self.strategies.record_strategy_failure(lkey) {
                        log_line(format!(
                            "Strateji otomatik yenileniyor (circuit breaker): {} [eski={}]",
                            sanitize_log_host(lkey),
                            first_strat
                        ));
                    }
                }
                // Refresh DoH + interleave IPv4 & IPv6
                ips_v4 = self
                    .doh
                    .resolve_a(host, true)
                    .await
                    .into_iter()
                    .map(IpAddr::V4)
                    .collect();
                ips_v6 = self
                    .doh
                    .resolve_aaaa(host, false)
                    .await
                    .into_iter()
                    .map(IpAddr::V6)
                    .collect();
                let refreshed = interleave_ips(&ips_v4, &ips_v6, 4);
                if !refreshed.is_empty() {
                    initial_ips = refreshed;
                }
            }
        }

        // Happy Eyeballs parallel racing in batches of 2 remaining strategies
        for chunk in candidates[first_idx + 1..].chunks(2) {
            let mut race = FuturesUnordered::new();
            for strat in chunk {
                let s_owned = strat.clone();
                let ip_list = initial_ips.clone();
                let hello = raw_hello.to_vec();
                race.push(async move {
                    try_strategy_on_ips(&ip_list, port, &hello, sni_offset, sni_length, &s_owned).await
                });
            }
            while let Some(res) = race.next().await {
                match res {
                    StrategyOutcome::Connected(hit) => {
                        self.strategies.set(host, &hit.strategy);
                        self.strategies.record_success(host);
                        return Ok(hit);
                    }
                    StrategyOutcome::DpiBlocked | StrategyOutcome::TcpConnectFailed => {}
                }
            }
        }

        // Last-resort aggressive DPI fallback (helps on strict Kablonet/TurkNet/TT video CDNs
        // where standard tlsrec strategies get RST, without touching Twitter/X or normal sites).
        // Reaching this point means the first strategy connected and was then blocked by DPI.
        if !is_twitter_x_host(host) {
            let mut last_resort: Vec<&str> = Vec::new();
            for s in ["tlsrec_delay", "tlsrec_multi_delay", "oob"] {
                // Urgent data stays limited to Strong mode and local (non-hotspot) traffic.
                if s == "oob" && !(allow_oob && self.bypass_mode().allows_oob()) {
                    continue;
                }
                if !candidates.iter().any(|c| c == s) {
                    last_resort.push(s);
                }
            }
            if !last_resort.is_empty() {
                let mut race = FuturesUnordered::new();
                for strat in last_resort {
                    let s_owned = strat.to_string();
                    let ip_list = initial_ips.clone();
                    let hello = raw_hello.to_vec();
                    race.push(async move {
                        try_strategy_on_ips(&ip_list, port, &hello, sni_offset, sni_length, &s_owned).await
                    });
                }
                while let Some(res) = race.next().await {
                    if let StrategyOutcome::Connected(hit) = res {
                        self.strategies.set(host, &hit.strategy);
                        self.strategies.record_success(host);
                        return Ok(hit);
                    }
                }
            }
        }

        Err(BypassFailureReason::DpiBlocked)
    }

    async fn handle_http_client(
        self: Arc<Self>,
        mut client: TcpStream,
        peer: SocketAddr,
        is_hotspot: bool,
    ) {
        let _conn_guard = ActiveConnGuard::new(&self.active_connections);
        let _ = client.set_nodelay(true);

        let tracker = self.process_tracker();
        let app_name = if !is_hotspot {
            tracker
                .as_ref()
                .and_then(|t| t.lookup_peer(peer, self.http_port))
        } else {
            None
        };

        let mut buf = vec![0u8; 8192];
        let mut total = 0usize;
        let header_end = match tokio::time::timeout(Duration::from_secs(4), async {
            while total < buf.len() {
                let n = client.read(&mut buf[total..]).await?;
                if n == 0 {
                    return Ok::<Option<usize>, std::io::Error>(None);
                }
                total += n;
                if let Some(end) = find_header_end(&buf[..total]) {
                    return Ok(Some(end));
                }
            }
            Ok(None)
        })
        .await
        {
            Ok(Ok(Some(end))) => end,
            _ => return,
        };

        let Some((host, val_off, val_len)) = try_extract_http_host(&buf[..header_end]) else {
            return;
        };
        if self.shield.is_excluded(&host) || !self.matcher.is_matched(&host) {
            log_line(format!("HTTP REDDEDİLDİ (liste dışı): {}", sanitize_log_host(&host)));
            return;
        }

        let mut ips: Vec<IpAddr> = self
            .doh
            .resolve_a(&host, false)
            .await
            .into_iter()
            .map(IpAddr::V4)
            .collect();
        if ips.is_empty() {
            ips = self
                .doh
                .resolve_aaaa(&host, false)
                .await
                .into_iter()
                .map(IpAddr::V6)
                .collect();
        }
        if ips.is_empty() {
            return;
        }

        let req_bytes = force_http_connection_close(&buf[..total], header_end);
        // Per-app .exe Exclusion Shield: forward unmodified on plain HTTP too.
        if let (Some(ref t), Some(ref app)) = (&tracker, &app_name) {
            if t.is_app_excluded(app) {
                for ip in ips.iter().take(2) {
                    if let Ok(mut up) = connect_with_timeout(*ip, 80, CONNECT_TIMEOUT).await {
                        let _ = up.set_nodelay(true);
                        if up.write_all(&req_bytes).await.is_ok() {
                            t.record_event(Some(app), &host, 80, "excluded", ".exe kalkanı");
                            let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                            return;
                        }
                    }
                }
                return;
            }
        }

        // Try multiple HTTP strategies and reject ISP-injected BTK 302 block pages!
        let has_unread_body = http_request_needs_streaming(&buf[..total], header_end);
        let new_hdr_end = find_header_end(&req_bytes).unwrap_or(req_bytes.len());
        let Some((_h, adj_off, adj_len)) = try_extract_http_host(&req_bytes[..new_hdr_end]) else {
            let _ = (val_off, val_len);
            return;
        };

        if has_unread_body {
            // Non-idempotent or partial body: send once with primary HTTP strategy and stream directly!
            for ip in ips.iter().take(2) {
                if let Ok(mut upstream) =
                    connect_with_timeout(*ip, 80, CONNECT_TIMEOUT).await
                {
                    let _ = upstream.set_nodelay(true);
                    if send_http_with_strategy(
                        &mut upstream,
                        &req_bytes,
                        adj_off,
                        adj_len,
                        HTTP_STRATEGIES[0],
                    )
                    .await
                    .is_ok()
                    {
                        log_line(format!("HTTP {} -> [{} · stream]", sanitize_log_host(&host), HTTP_STRATEGIES[0]));
                        let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut upstream, 16384, 65536).await;
                        return;
                    }
                }
            }
            return;
        }

        for strat in HTTP_STRATEGIES {
            let mut upstream = None;
            for ip in ips.iter().take(2) {
                if let Ok(s) = connect_with_timeout(*ip, 80, CONNECT_TIMEOUT).await {
                    upstream = Some(s);
                    break;
                }
            }
            let Some(mut upstream) = upstream else {
                continue;
            };
            let _ = upstream.set_nodelay(true);
            if send_http_with_strategy(&mut upstream, &req_bytes, adj_off, adj_len, strat)
                .await
                .is_err()
            {
                continue;
            }
            let mut first = vec![0u8; 1024];
            match tokio::time::timeout(Duration::from_millis(2000), upstream.read(&mut first)).await {
                Ok(Ok(n)) if n > 0 && !is_isp_http_block_response(&first[..n]) => {
                    log_line(format!("HTTP {} -> [{}]", sanitize_log_host(&host), strat));
                    if client.write_all(&first[..n]).await.is_ok() {
                        let _ = client.flush().await;
                        let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut upstream, 16384, 65536).await;
                    }
                    return;
                }
                _ => continue,
            }
        }
    }

    /// Read-only live DPI diagnostic. Preserves `www.`, uses TLS 1.3 probe, tries IPv6 fallback,
    /// and strictly treats ONLY `0x16` (TLS ServerHello) as success!
    pub async fn test_domain(&self, raw_input: &str) -> DiagnoseResult {
        let Some(domain) = normalize_test_host(raw_input) else {
            return DiagnoseResult {
                input: raw_input.to_string(),
                domain: None,
                success: false,
                status: "Geçersiz alan adı".into(),
                strategy: None,
                resolved_ip: None,
                latency_ms: 0,
                detail: "Örnek: gofile.io veya https://www.mediafire.com".into(),
            };
        };

        let ips_v4: Vec<IpAddr> = self
            .doh
            .resolve_a(&domain, true)
            .await
            .into_iter()
            .map(IpAddr::V4)
            .collect();
        let ips_v6: Vec<IpAddr> = self
            .doh
            .resolve_aaaa(&domain, true)
            .await
            .into_iter()
            .map(IpAddr::V6)
            .collect();
        let ips = interleave_ips(&ips_v4, &ips_v6, 4);

        if ips.is_empty() {
            return DiagnoseResult {
                input: raw_input.to_string(),
                domain: Some(domain),
                success: false,
                status: "DNS Hatası".into(),
                strategy: None,
                resolved_ip: None,
                latency_ms: 0,
                detail: "DoH üzerinden IP adresi çözülemedi.".into(),
            };
        }

        let mut any_connected = false;

        for ip in ips.iter().take(3) {
            let (probe, _sni_off, _sni_len) = build_tls13_client_hello(&domain);
            let sw = Instant::now();
            let Ok(mut s) = connect_with_timeout(*ip, 443, CONNECT_TIMEOUT).await else {
                continue;
            };
            any_connected = true;
            let _ = s.set_nodelay(true);
            if s.write_all(&probe).await.is_ok() {
                let mut reply = [0u8; 512];
                if let Ok(Ok(n)) =
                    tokio::time::timeout(Duration::from_millis(2000), s.read(&mut reply)).await
                {
                    if n > 0 && reply[0] == 0x16 {
                        let mut got = n;
                        let deadline = Instant::now() + Duration::from_millis(400);
                        while got < 43 {
                            let rem = deadline.saturating_duration_since(Instant::now());
                            if rem.is_zero() {
                                break;
                            }
                            match tokio::time::timeout(rem, s.read(&mut reply[got..])).await {
                                Ok(Ok(extra)) if extra > 0 => got += extra,
                                _ => break,
                            }
                        }
                        if got >= 43 && reply[1] == 0x03 && reply[5] == 0x02 {
                            return DiagnoseResult {
                                input: raw_input.to_string(),
                                domain: Some(domain),
                                success: true,
                                status: "Açık (Engel Yok)".into(),
                                strategy: Some("plain".into()),
                                resolved_ip: Some(ip.to_string()),
                                latency_ms: sw.elapsed().as_millis() as u64,
                                detail: "Bu sitede doğrudan bağlantı çalışıyor.".into(),
                            };
                        }
                    }
                }
            }
        }

        if !any_connected {
            return DiagnoseResult {
                input: raw_input.to_string(),
                domain: Some(domain),
                success: false,
                status: "IP Engelli / Ulaşılamıyor".into(),
                strategy: None,
                resolved_ip: Some(ips[0].to_string()),
                latency_ms: 0,
                detail: "TCP 443 bağlantısı kurulamadı. IP kara deliğe alınmış olabilir (son çare relay gerekir).".into(),
            };
        }

        let allow_oob = self.bypass_mode().allows_oob();
        let candidates =
            self.strategies
                .build_candidates(&domain, self.isp_preset(), self.bypass_mode(), allow_oob);
        let probe_ips: Vec<IpAddr> = ips.iter().copied().take(2).collect();
        let deadline = Instant::now() + Duration::from_secs(15);

        // Race strategies in parallel batches of 3 with a 15s overall deadline so timeout-dropping DPI
        // never exceeds the 30s IPC timeout!
        for chunk in candidates.chunks(3) {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                break;
            }
            let mut race = FuturesUnordered::new();
            for strat in chunk {
                let s_owned = strat.clone();
                let ip_list = probe_ips.clone();
                let (hello, sni_off, sni_len) = build_tls13_client_hello(&domain);
                race.push(async move {
                    try_strategy_on_ips(&ip_list, 443, &hello, sni_off, sni_len, &s_owned).await
                });
            }
            let batch_res = tokio::time::timeout(rem, async {
                while let Some(res) = race.next().await {
                    if let StrategyOutcome::Connected(hit) = res {
                        return Some(hit);
                    }
                }
                None
            })
            .await;
            if let Ok(Some(hit)) = batch_res {
                self.strategies.set(&domain, &hit.strategy);
                return DiagnoseResult {
                    input: raw_input.to_string(),
                    domain: Some(domain),
                    success: true,
                    status: "Açıldı".into(),
                    strategy: Some(hit.strategy.clone()),
                    resolved_ip: Some(hit.ip.to_string()),
                    latency_ms: hit.latency_ms,
                    detail: format!(
                        "Gerçek TLS ServerHello (0x16) alındı ({} · {} ms).",
                        hit.strategy, hit.latency_ms
                    ),
                };
            }
        }

        DiagnoseResult {
            input: raw_input.to_string(),
            domain: Some(domain),
            success: false,
            status: "TLS doğrulanamadı".into(),
            strategy: None,
            resolved_ip: Some(ips[0].to_string()),
            latency_ms: 0,
            detail: "Kısa TLS testinde ServerHello alınamadı. Site erişimi için GSBWiFi profilindeki HTTPS testini kullanın.".into(),
        }
    }
}

fn interleave_ips(v4: &[IpAddr], v6: &[IpAddr], max_total: usize) -> Vec<IpAddr> {
    let mut out = Vec::with_capacity(max_total);
    let mut i = 0usize;
    while out.len() < max_total && (i < v4.len() || i < v6.len()) {
        if i < v4.len() && out.len() < max_total {
            out.push(v4[i]);
        }
        if i < v6.len() && out.len() < max_total {
            out.push(v6[i]);
        }
        i += 1;
    }
    out
}

struct ActiveConnGuard<'a>(&'a AtomicUsize);

impl<'a> ActiveConnGuard<'a> {
    fn new(counter: &'a AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::Relaxed);
        Self(counter)
    }
}

impl<'a> Drop for ActiveConnGuard<'a> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub async fn try_strategy_on_ips(
    ips: &[IpAddr],
    port: u16,
    raw_hello: &[u8],
    sni_offset: usize,
    sni_length: usize,
    strategy: &str,
) -> StrategyOutcome {
    // A successful first connection must not wait for a second TCP handshake.
    // Only seek another address after the preferred route fails its TLS check.
    let Ok((first, first_ip)) = connect_happy_eyeballs(ips, port, CONNECT_TIMEOUT).await else {
        return StrategyOutcome::TcpConnectFailed;
    };
    let mut first = Some(first);
    let mut attempts = 0;
    for ip in std::iter::once(first_ip).chain(ips.iter().copied().take(4).filter(|ip| *ip != first_ip)) {
        let mut sock = if let Some(sock) = first.take() {
            sock
        } else if attempts >= 2 {
            break;
        } else if let Ok(sock) = connect_with_timeout(ip, port, CONNECT_TIMEOUT).await {
            sock
        } else {
            continue;
        };
        attempts += 1;
        let sw = Instant::now();
        let _ = sock.set_nodelay(true);
        if send_client_hello(&mut sock, raw_hello, sni_offset, sni_length, strategy)
            .await
            .is_err()
        {
            continue;
        }
        let mut reply = vec![0u8; 4096];
        match tokio::time::timeout(REPLY_TIMEOUT, sock.read(&mut reply)).await {
            Ok(Ok(mut n)) if n > 0 && reply[0] == 0x16 => {
                let read_deadline = Instant::now() + Duration::from_millis(400);
                let mut valid_sh = true;
                loop {
                    let target_len = if n >= 5 && is_hello_retry_request(&reply[..n]) {
                        let rec_len = u16::from_be_bytes([reply[3], reply[4]]) as usize;
                        (5 + rec_len).min(reply.len())
                    } else {
                        43
                    };
                    if n >= target_len {
                        break;
                    }
                    let rem = read_deadline.saturating_duration_since(Instant::now());
                    if rem.is_zero() {
                        valid_sh = false;
                        break;
                    }
                    match tokio::time::timeout(rem, sock.read(&mut reply[n..])).await {
                        Ok(Ok(extra)) if extra > 0 => n += extra,
                        _ => {
                            valid_sh = false;
                            break;
                        }
                    }
                }
                if !valid_sh || n < 43 || reply[1] != 0x03 || reply[5] != 0x02 {
                    continue;
                }
                reply.truncate(n);
                return StrategyOutcome::Connected(UpstreamAttemptResult {
                    stream: sock,
                    first_reply: reply,
                    ip,
                    strategy: strategy.to_string(),
                    latency_ms: sw.elapsed().as_millis() as u64,
                });
            }
            _ => continue,
        }
    }
    StrategyOutcome::DpiBlocked
}

/// RFC 8305 staggered dual-stack Happy Eyeballs TCP connect (150 ms alternate-family head start).
pub async fn connect_happy_eyeballs(
    ips: &[IpAddr],
    port: u16,
    timeout: Duration,
) -> std::io::Result<(TcpStream, IpAddr)> {
    let first = *ips.first().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "no IP addresses")
    })?;
    let alt = ips.iter().copied().find(|ip| ip.is_ipv4() != first.is_ipv4());

    if let Some(alt_ip) = alt {
        let f1 = connect_with_timeout(first, port, timeout);
        let f2 = async move {
            tokio::time::sleep(HAPPY_EYEBALLS_STAGGER).await;
            connect_with_timeout(alt_ip, port, timeout).await
        };
        tokio::pin!(f1, f2);
        tokio::select! {
            r1 = &mut f1 => {
                if let Ok(s) = r1 {
                    return Ok((s, first));
                }
                if let Ok(s) = f2.await {
                    return Ok((s, alt_ip));
                }
            }
            r2 = &mut f2 => {
                if let Ok(s) = r2 {
                    return Ok((s, alt_ip));
                }
                if let Ok(s) = f1.await {
                    return Ok((s, first));
                }
            }
        }
    } else if let Ok(s) = connect_with_timeout(first, port, timeout).await {
        return Ok((s, first));
    }

    for &ip in ips.iter().skip(1).take(3) {
        if Some(ip) == alt {
            continue;
        }
        if let Ok(s) = connect_with_timeout(ip, port, timeout).await {
            return Ok((s, ip));
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "all upstream connects failed",
    ))
}

pub async fn connect_with_timeout(
    ip: IpAddr,
    port: u16,
    timeout: Duration,
) -> std::io::Result<TcpStream> {
    let addr = SocketAddr::new(ip, port);
    crate::net_protect::connect_protected_tcp(addr, timeout).await
}

/// Sends a TLS ClientHello using the selected driverless DPI evasion strategy.
pub async fn send_client_hello(
    sock: &mut TcpStream,
    raw: &[u8],
    sni_offset: usize,
    sni_length: usize,
    strategy: &str,
) -> std::io::Result<()> {
    if raw.len() < 6 {
        return sock.write_all(raw).await;
    }
    let ver_major = raw[1];
    let ver_minor = raw[2];
    let hs = &raw[5..];
    let hs_len = hs.len();
    let rel_sni = sni_offset.saturating_sub(5);

    match strategy {
        "mss_split" => {
            let normalized = wrap_tls_record(ver_major, ver_minor, hs);
            let mapped_sni = map_offset_into_wrapped_tls(sni_offset);
            let split = if mapped_sni + 1 < normalized.len() {
                mapped_sni + 1
            } else {
                (normalized.len() / 2).max(1)
            };
            sock.write_all(&normalized[..split]).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&normalized[split..]).await?;
        }
        "tlsrec_delay" => {
            // 25 ms pause forces separate Wi-Fi 802.11 AMPDU frames against FortiGate reassembly.
            let split = if rel_sni + 1 > 0 && rel_sni + 1 < hs_len {
                rel_sni + 1
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            tokio::time::sleep(Duration::from_millis(25)).await;
            sock.write_all(&r2).await?;
        }
        "tlsrec_multi_delay" => {
            let sni_start = rel_sni.min(hs_len);
            let c1 = (sni_start + 1).min(hs_len).max(1);
            let c2 = (sni_start + 3).min(hs_len).max(c1);
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..c1]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            if c2 > c1 {
                tokio::time::sleep(Duration::from_millis(15)).await;
                let r2 = wrap_tls_record(ver_major, ver_minor, &hs[c1..c2]);
                sock.write_all(&r2).await?;
                sock.flush().await?;
            }
            if c2 < hs_len {
                tokio::time::sleep(Duration::from_millis(15)).await;
                let r3 = wrap_tls_record(ver_major, ver_minor, &hs[c2..]);
                sock.write_all(&r3).await?;
            }
        }
        "tlsrec" => {
            let split = if rel_sni + 1 > 0 && rel_sni + 1 < hs_len {
                rel_sni + 1
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&r2).await?;
        }
        "tlsrec_mid" => {
            let half = (sni_length / 2).max(1);
            let split = if rel_sni + half > 0 && rel_sni + half < hs_len {
                rel_sni + half
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&r2).await?;
        }
        "tlsrec_hdr" => {
            let split = if rel_sni + 1 > 0 && rel_sni + 1 < hs_len {
                rel_sni + 1
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            if r1.len() > 5 {
                sock.write_all(&r1[..2]).await?;
                sock.flush().await?;
                tokio::task::yield_now().await;
                sock.write_all(&r1[2..5]).await?;
                sock.flush().await?;
                tokio::task::yield_now().await;
                sock.write_all(&r1[5..]).await?;
            } else {
                sock.write_all(&r1).await?;
            }
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&r2).await?;
        }
        "tlsrec_pos0" => {
            let split = if rel_sni > 0 && rel_sni < hs_len {
                rel_sni
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&r2).await?;
        }
        "tlsrec_ver" => {
            let alt_minor = if ver_minor == 0x01 { 0x03 } else { 0x01 };
            let split = if rel_sni + 1 > 0 && rel_sni + 1 < hs_len {
                rel_sni + 1
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, alt_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&r2).await?;
        }
        "recfrag" => {
            // Fast SNI-targeted fragmentation (avoids 15.6 ms Windows timer stall on large ML-KEM hellos!)
            let split = if rel_sni + 1 > 0 && rel_sni + 1 < hs_len {
                rel_sni + 1
            } else {
                (hs_len / 2).max(1)
            };
            let r1 = wrap_tls_record(ver_major, ver_minor, &hs[..split]);
            let r2 = wrap_tls_record(ver_major, ver_minor, &hs[split..]);
            sock.write_all(&r1).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            let sni_end = (5 + sni_length.saturating_sub(1).max(1)).min(r2.len());
            for chunk in r2[..sni_end].chunks(2) {
                sock.write_all(chunk).await?;
                sock.flush().await?;
            }
            if sni_end < r2.len() {
                sock.write_all(&r2[sni_end..]).await?;
            }
        }
        "multi" | "tlsrec_2byte" => {
            let step = if strategy == "tlsrec_2byte" { 2 } else { 3 };
            let sni_start = rel_sni.min(hs_len);
            let sni_end = (rel_sni + sni_length).min(hs_len);
            let mut pos = 0usize;
            let first_cut = (sni_start + 1).min(sni_end);
            if first_cut > pos {
                let r = wrap_tls_record(ver_major, ver_minor, &hs[pos..first_cut]);
                sock.write_all(&r).await?;
                sock.flush().await?;
                tokio::task::yield_now().await;
                pos = first_cut;
            }
            while pos < sni_end {
                let end = (pos + step).min(sni_end);
                let r = wrap_tls_record(ver_major, ver_minor, &hs[pos..end]);
                sock.write_all(&r).await?;
                sock.flush().await?;
                pos = end;
            }
            if pos < hs_len {
                let r = wrap_tls_record(ver_major, ver_minor, &hs[pos..]);
                sock.write_all(&r).await?;
            }
        }
        "frag" => {
            // Write prefix in ONE shot, split ONLY the SNI bytes in 2-byte chunks (zero 3-second stall!)
            let normalized = wrap_tls_record(ver_major, ver_minor, hs);
            let mapped_sni = map_offset_into_wrapped_tls(sni_offset);
            let start = mapped_sni.min(normalized.len());
            let end = (mapped_sni + sni_length).min(normalized.len());
            if start > 0 {
                sock.write_all(&normalized[..start]).await?;
                sock.flush().await?;
            }
            for chunk in normalized[start..end].chunks(2) {
                sock.write_all(chunk).await?;
                sock.flush().await?;
            }
            if end < normalized.len() {
                sock.write_all(&normalized[end..]).await?;
            }
        }
        "oob" | "oob2" => {
            let normalized = wrap_tls_record(ver_major, ver_minor, hs);
            let mapped_sni = map_offset_into_wrapped_tls(sni_offset);
            let split = if strategy == "oob2" {
                1
            } else {
                let s = mapped_sni + 1;
                if s <= 5 || s >= normalized.len() {
                    (normalized.len() / 2).max(1)
                } else {
                    s
                }
            };
            send_with_oob(sock, &normalized, split).await?;
        }
        _ => {
            let normalized = wrap_tls_record(ver_major, ver_minor, hs);
            sock.write_all(&normalized).await?;
        }
    }
    sock.flush().await
}

#[cfg(windows)]
async fn send_with_oob(sock: &mut TcpStream, data: &[u8], split: usize) -> std::io::Result<()> {
    use std::os::windows::io::AsRawSocket;
    use windows::Win32::Networking::WinSock::{send, MSG_OOB, SOCKET};

    sock.write_all(&data[..split]).await?;
    sock.flush().await?;
    let _ = sock.writable().await;
    unsafe {
        let raw = SOCKET(sock.as_raw_socket() as usize);
        let oob_byte: [u8; 1] = [0x00];
        let _ = send(raw, &oob_byte, MSG_OOB);
    }
    sock.write_all(&data[split..]).await
}

#[cfg(unix)]
async fn send_with_oob(sock: &mut TcpStream, data: &[u8], split: usize) -> std::io::Result<()> {
    use std::os::unix::io::AsRawFd;

    sock.write_all(&data[..split]).await?;
    sock.flush().await?;
    let _ = sock.writable().await;
    unsafe {
        let fd = sock.as_raw_fd();
        let oob_byte: [u8; 1] = [0x00];
        // Without MSG_NOSIGNAL a peer reset would raise SIGPIPE and kill the process.
        let sent = libc::send(
            fd,
            oob_byte.as_ptr() as *const libc::c_void,
            1,
            libc::MSG_OOB | libc::MSG_NOSIGNAL,
        );
        if sent < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() != std::io::ErrorKind::WouldBlock {
                return Err(err);
            }
        }
    }
    sock.write_all(&data[split..]).await
}

#[cfg(not(any(windows, unix)))]
async fn send_with_oob(sock: &mut TcpStream, data: &[u8], split: usize) -> std::io::Result<()> {
    sock.write_all(&data[..split]).await?;
    tokio::task::yield_now().await;
    sock.write_all(&data[split..]).await
}

pub async fn send_http_with_strategy(
    sock: &mut TcpStream,
    buf: &[u8],
    host_offset: usize,
    host_len: usize,
    strategy: &str,
) -> std::io::Result<()> {
    match strategy {
        "host_case" => {
            let mut copy = buf.to_vec();
            if host_offset >= 6 {
                let header_region = &mut copy[..host_offset];
                if let Some(pos) = find_subslice_ascii_ci(header_region, b"\r\nhost:") {
                    header_region[pos + 2..pos + 7].copy_from_slice(b"HoSt:");
                }
            }
            sock.write_all(&copy).await
        }
        "host_space" => {
            let mut copy = Vec::with_capacity(buf.len() + 1);
            copy.extend_from_slice(&buf[..host_offset]);
            copy.push(b' ');
            copy.extend_from_slice(&buf[host_offset..]);
            sock.write_all(&copy).await
        }
        "method_split" if buf.len() > 3 => {
            sock.write_all(&buf[..2]).await?;
            sock.flush().await?;
            tokio::task::yield_now().await;
            sock.write_all(&buf[2..]).await
        }
        _ => {
            let split = host_offset + (host_len / 2).max(1);
            if split > 0 && split < buf.len() {
                sock.write_all(&buf[..split]).await?;
                sock.flush().await?;
                tokio::task::yield_now().await;
                sock.write_all(&buf[split..]).await
            } else {
                sock.write_all(buf).await
            }
        }
    }
}

pub fn http_request_needs_streaming(raw: &[u8], header_end: usize) -> bool {
    if header_end == 0 || header_end > raw.len() {
        return false;
    }
    let headers = &raw[..header_end];
    let body_read = raw.len().saturating_sub(header_end);
    let first_line_end = headers
        .windows(2)
        .position(|w| w == b"\r\n")
        .unwrap_or(headers.len());
    let method = headers[..first_line_end]
        .split(|&b| b == b' ')
        .next()
        .unwrap_or(b"");
    let is_idempotent = method.eq_ignore_ascii_case(b"GET")
        || method.eq_ignore_ascii_case(b"HEAD")
        || method.eq_ignore_ascii_case(b"OPTIONS");
    if !is_idempotent {
        return true;
    }
    for line in headers.split(|&b| b == b'\n').skip(1) {
        let t = line.strip_suffix(b"\r").unwrap_or(line);
        if starts_with_ascii_ci(t, b"transfer-encoding:") {
            let val = String::from_utf8_lossy(&t[18..]).to_ascii_lowercase();
            if val.contains("chunked") {
                return true;
            }
        } else if starts_with_ascii_ci(t, b"content-length:") {
            let val = String::from_utf8_lossy(&t[15..]).trim().to_string();
            if let Ok(cl) = val.parse::<usize>() {
                if cl > body_read {
                    return true;
                }
            }
        }
    }
    false
}

pub fn force_http_connection_close(raw: &[u8], header_end: usize) -> Vec<u8> {
    if header_end < 4 || header_end > raw.len() {
        return raw.to_vec();
    }
    let headers = &raw[..header_end - 4];
    let body = &raw[header_end..];
    let has_upgrade = headers.split(|&b| b == b'\n').skip(1).any(|line| {
        let trimmed = line.strip_suffix(b"\r").unwrap_or(line);
        starts_with_ascii_ci(trimmed, b"upgrade:")
    });
    if has_upgrade {
        return raw.to_vec();
    }
    let mut out = Vec::with_capacity(raw.len() + 24);
    for (idx, line) in headers.split(|&b| b == b'\n').enumerate() {
        let trimmed = line.strip_suffix(b"\r").unwrap_or(line);
        if idx > 0
            && (starts_with_ascii_ci(trimmed, b"connection:")
                || starts_with_ascii_ci(trimmed, b"proxy-connection:")
                || starts_with_ascii_ci(trimmed, b"proxy-authorization:"))
        {
            continue;
        }
        out.extend_from_slice(trimmed);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"Connection: close\r\n\r\n");
    out.extend_from_slice(body);
    out
}

pub fn is_isp_http_block_response(resp: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(resp).to_ascii_lowercase();
    let is_redirect = lower.starts_with("http/1.1 301")
        || lower.starts_with("http/1.1 302")
        || lower.starts_with("http/1.0 301")
        || lower.starts_with("http/1.0 302")
        || lower.starts_with("http/1.1 307");
    let has_block_host = lower.contains("btk.gov.tr")
        || lower.contains("internet.btk")
        || lower.contains("engelli.gov.tr");
    if is_redirect && has_block_host {
        return true;
    }
    let is_small_block_page = lower.contains("erisime engellenmistir")
        || lower.contains("erişime engellenmiştir")
        || lower.contains("5651 sayili");
    is_small_block_page && resp.len() < 4096
}

pub fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

pub fn try_extract_http_host(buf: &[u8]) -> Option<(String, usize, usize)> {
    let idx = find_subslice_ascii_ci(buf, b"\r\nhost:")?;
    let mut val_start = idx + 7;
    while val_start < buf.len() && (buf[val_start] == b' ' || buf[val_start] == b'\t') {
        val_start += 1;
    }
    let rel_end = buf[val_start..]
        .windows(2)
        .position(|w| w == b"\r\n")
        .unwrap_or(buf.len() - val_start);
    let mut val_end = val_start + rel_end;
    while val_end > val_start && (buf[val_end - 1] == b' ' || buf[val_end - 1] == b'\t') {
        val_end -= 1;
    }
    if val_end <= val_start {
        return None;
    }
    let mut raw = String::from_utf8_lossy(&buf[val_start..val_end])
        .trim()
        .to_ascii_lowercase();
    if let Some(colon) = raw.find(':') {
        raw.truncate(colon);
    }
    let host = raw.trim_end_matches('.').to_string();
    if host.is_empty() {
        None
    } else {
        Some((host, val_start, val_end - val_start))
    }
}

fn find_subslice_ascii_ci(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
}

fn starts_with_ascii_ci(haystack: &[u8], prefix: &[u8]) -> bool {
    haystack.len() >= prefix.len() && haystack[..prefix.len()].eq_ignore_ascii_case(prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleave_preserves_ipv6_fallback() {
        let v4 = vec!["1.1.1.1".parse().unwrap(), "1.0.0.1".parse().unwrap()];
        let v6 = vec!["2606:4700:4700::1111".parse().unwrap()];
        let res = interleave_ips(&v4, &v6, 4);
        assert!(res.iter().any(|ip| ip.is_ipv6()));
        assert_eq!(res.len(), 3);
    }

    #[test]
    fn ip_subnet_checks_exact_prefix_length() {
        let sub = IpSubnet {
            addr: Ipv4Addr::new(192, 168, 137, 1),
            prefix_len: 28,
        };
        assert!(sub.contains(Ipv4Addr::new(192, 168, 137, 14)));
        assert!(!sub.contains(Ipv4Addr::new(192, 168, 137, 20)));
    }
}
