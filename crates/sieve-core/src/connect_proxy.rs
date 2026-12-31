use base64::Engine as _;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Semaphore};

use crate::adblock::AdBlocker;
use crate::config::{FallbackRelayConfig, OperationMode, RelayRoutingMode};
use crate::doh::{is_public_routable_ip, DohClient};
use crate::log_bus::log_line;
use crate::matcher::{DomainMatcher, ExclusionShield};
use crate::sni_proxy::{
    connect_with_timeout, find_header_end, force_http_connection_close,
    http_request_needs_streaming, is_isp_http_block_response, sanitize_log_host,
    send_client_hello, send_http_with_strategy, try_acquire_remote_peer, try_extract_http_host,
    try_strategy_on_ips, IpSubnet, SniProxy, StrategyOutcome,
};
use crate::strategies::HTTP_STRATEGIES;
use crate::tls_parser::{
    is_hello_retry_request, parse_client_hello_sni, read_full_client_hello,
    read_post_hrr_client_hello, wrap_tls_record, PostHrrResult, MAX_CLIENT_HELLO_BYTES,
};

const DIRECT_CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const SMART_DIRECT_PROBE_TIMEOUT: Duration = Duration::from_millis(1500);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_CONCURRENT_CONNS: usize = 512;
const MAX_UDP_ASSOCS: usize = 16;
const TLS_PORTS: &[u16] = &[443, 8443, 2053, 2083, 2087, 2096];
const LAN_ALLOWED_PORTS: &[u16] = &[80, 443, 8443, 2053, 2083, 2087, 2096];

pub struct ConnectProxy {
    matcher: Arc<DomainMatcher>,
    shield: Arc<ExclusionShield>,
    doh: Arc<DohClient>,
    sni_proxy: Arc<SniProxy>,
    ad_blocker: RwLock<Option<Arc<AdBlocker>>>,
    port: RwLock<u16>,
    operation_mode: RwLock<OperationMode>,
    share_subnets: RwLock<Vec<IpSubnet>>,
    split_suffixes: RwLock<Vec<String>>,
    direct_cache: RwLock<HashMap<String, Instant>>,
    conn_sem: Arc<Semaphore>,
    udp_assoc_sem: Arc<Semaphore>,
    remote_peers: Arc<Mutex<HashMap<IpAddr, usize>>>,
    running: AtomicBool,
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
}

impl ConnectProxy {
    pub fn new(
        matcher: Arc<DomainMatcher>,
        shield: Arc<ExclusionShield>,
        doh: Arc<DohClient>,
        sni_proxy: Arc<SniProxy>,
        port: u16,
    ) -> Self {
        Self {
            matcher,
            shield,
            doh,
            sni_proxy,
            ad_blocker: RwLock::new(None),
            port: RwLock::new(port),
            operation_mode: RwLock::new(OperationMode::SmartAuto),
            share_subnets: RwLock::new(Vec::new()),
            split_suffixes: RwLock::new(Vec::new()),
            direct_cache: RwLock::new(HashMap::new()),
            conn_sem: Arc::new(Semaphore::new(MAX_CONCURRENT_CONNS)),
            udp_assoc_sem: Arc::new(Semaphore::new(MAX_UDP_ASSOCS)),
            remote_peers: Arc::new(Mutex::new(HashMap::new())),
            running: AtomicBool::new(false),
            stop_tx: Mutex::new(None),
        }
    }

    pub fn attach_ad_blocker(&self, ab: Arc<AdBlocker>) {
        *self.ad_blocker.write().unwrap_or_else(|e| e.into_inner()) = Some(ab);
    }

    fn is_ad_blocked(&self, host: &str) -> bool {
        if self.shield.is_excluded(host) {
            return false;
        }
        self.ad_blocker
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|ab| ab.check_and_count(host))
            .unwrap_or(false)
    }

    pub fn set_operation_mode(&self, mode: OperationMode) {
        *self.operation_mode.write().unwrap_or_else(|e| e.into_inner()) = mode;
    }

    pub fn set_port(&self, port: u16) {
        if port >= 1024 {
            *self.port.write().unwrap_or_else(|e| e.into_inner()) = port;
        }
    }

    pub fn set_share_subnets(&self, subnets: Vec<IpSubnet>) {
        *self.share_subnets.write().unwrap_or_else(|e| e.into_inner()) = subnets;
    }

    pub fn set_split_suffixes(&self, suffixes: &[String]) {
        let clean: Vec<String> = suffixes
            .iter()
            .map(|s| s.trim().trim_matches('.').to_ascii_lowercase())
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && s.split('.').all(|lbl| {
                        !lbl.is_empty()
                            && lbl
                                .bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    })
            })
            .collect();
        *self.split_suffixes.write().unwrap_or_else(|e| e.into_inner()) = clean;
    }

    pub fn clear_direct_cache(&self) {
        self.direct_cache.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn port(&self) -> u16 {
        *self.port.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn pac_script_for_host(&self, proxy_ip: &str) -> String {
        let mode = *self.operation_mode.read().unwrap_or_else(|e| e.into_inner());
        let excluded = self.shield.snapshot();
        let matched = self.matcher.snapshot_rules();
        let split = self
            .split_suffixes
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        build_pac_script_with_suffixes(proxy_ip, self.port(), mode, &excluded, &matched, &split)
    }

    pub async fn start(self: &Arc<Self>) -> std::io::Result<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let port = self.port();
        let (stop_tx, stop_rx) = watch::channel(false);
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);

        let loopback = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let listener = match TcpListener::bind(loopback).await {
            Ok(l) => l,
            Err(e) => {
                self.running.store(false, Ordering::SeqCst);
                return Err(e);
            }
        };
        let me = Arc::clone(self);
        let rx = stop_rx.clone();
        tokio::spawn(async move { me.accept_loop(listener, rx).await });
        log_line(format!(
            "CONNECT/SOCKS5/PAC Proxy başladı: http://{}/sieve.pac",
            loopback
        ));

        let extras = self
            .share_subnets
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for sub in extras {
            if sub.addr.is_loopback() || sub.addr.is_unspecified() {
                continue;
            }
            let addr = SocketAddr::new(IpAddr::V4(sub.addr), port);
            match TcpListener::bind(addr).await {
                Ok(l) => {
                    let me = Arc::clone(self);
                    let rx = stop_rx.clone();
                    tokio::spawn(async move { me.accept_loop(l, rx).await });
                    log_line(format!("Paylaşım Proxy aktif: http://{}/setup", addr));
                }
                Err(e) => {
                    log_line(format!("Paylaşım Proxy bind atlandı ({}): {}", addr, e));
                }
            }
        }
        Ok(())
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(tx) = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(true);
        }
    }

    fn is_source_allowed(&self, peer: IpAddr) -> bool {
        if peer.is_loopback() {
            return true;
        }
        let IpAddr::V4(p4) = peer else {
            return false;
        };
        let extras = self.share_subnets.read().unwrap_or_else(|e| e.into_inner());
        extras.iter().any(|sub| sub.contains(p4))
    }

    fn is_remote_lan_peer(&self, peer: IpAddr) -> bool {
        if peer.is_loopback() {
            return false;
        }
        let extras = self.share_subnets.read().unwrap_or_else(|e| e.into_inner());
        !extras.iter().any(|sub| IpAddr::V4(sub.addr) == peer)
    }

    async fn accept_loop(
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
                        Ok((stream, peer)) => {
                            if !self.is_source_allowed(peer.ip()) {
                                continue;
                            }
                            let peer_guard = if peer.ip().is_loopback() {
                                None
                            } else {
                                let Some(pg) = try_acquire_remote_peer(&self.remote_peers, peer.ip()) else {
                                    continue;
                                };
                                Some(pg)
                            };
                            let Ok(permit) = Arc::clone(&self.conn_sem).try_acquire_owned() else {
                                continue;
                            };
                            let is_lan = self.is_remote_lan_peer(peer.ip());
                            if is_lan {
                                self.sni_proxy.record_hotspot_hit(peer.ip());
                            }
                            let me = Arc::clone(&self);
                            tokio::spawn(async move {
                                let _p = permit;
                                let _pg = peer_guard;
                                me.handle_connection(stream, peer, is_lan).await;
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

    async fn handle_connection(
        self: Arc<Self>,
        client: TcpStream,
        peer: SocketAddr,
        is_lan: bool,
    ) {
        let _ = client.set_nodelay(true);
        let mut first = [0u8; 1];
        match tokio::time::timeout(Duration::from_secs(5), client.peek(&mut first)).await {
            Ok(Ok(1)) => {}
            _ => return,
        }

        if first[0] == 0x05 {
            self.handle_socks5(client, peer, is_lan).await;
        } else {
            self.handle_http_or_connect(client, peer, is_lan).await;
        }
    }

    async fn handle_http_or_connect(
        self: Arc<Self>,
        mut client: TcpStream,
        peer: SocketAddr,
        is_lan: bool,
    ) {
        let mut buf = vec![0u8; 8192];
        let mut total = 0usize;
        let header_end = match tokio::time::timeout(Duration::from_secs(5), async {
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

        let header_text = String::from_utf8_lossy(&buf[..header_end]);
        let first_line = header_text.lines().next().unwrap_or("");
        let mut parts = first_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");

        let local_ip = client
            .local_addr()
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = self.port();

        // 1. Dynamic PAC script (Host + Sec-Fetch/Origin XSSI & DNS-rebinding defense)
        if method.eq_ignore_ascii_case("GET")
            && (target == "/sieve.pac" || target.starts_with("/sieve.pac?"))
        {
            if !validate_local_endpoint_request(&header_text, &local_ip, port, false) {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nX-Content-Type-Options: nosniff\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
                return;
            }
            let pac = self.pac_script_for_host(&local_ip);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                pac.len(),
                pac
            );
            let _ = client.write_all(resp.as_bytes()).await;
            let _ = client.flush().await;
            return;
        }

        // 2. Mobile Setup Portal (/setup)
        if method.eq_ignore_ascii_case("GET")
            && (target == "/setup" || target == "/" || target.starts_with("/setup?"))
        {
            if !validate_local_endpoint_request(&header_text, &local_ip, port, true) {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nX-Content-Type-Options: nosniff\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
                return;
            }
            let html = build_mobile_setup_html(&local_ip, port);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = client.write_all(resp.as_bytes()).await;
            let _ = client.flush().await;
            return;
        }

        // 3. iOS/iPadOS Configuration Profile (.mobileconfig)
        if method.eq_ignore_ascii_case("GET") && target == "/sieve.mobileconfig" {
            if !validate_local_endpoint_request(&header_text, &local_ip, port, true) {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nX-Content-Type-Options: nosniff\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
                return;
            }
            let xml = build_ios_mobileconfig(&local_ip, port);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-apple-aspen-config\r\nX-Content-Type-Options: nosniff\r\nContent-Disposition: attachment; filename=\"sieve.mobileconfig\"\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                xml.len(),
                xml
            );
            let _ = client.write_all(resp.as_bytes()).await;
            let _ = client.flush().await;
            return;
        }

        // 4. Health endpoint (same-origin only — prevent arbitrary websites fingerprinting local Sieve)
        if method.eq_ignore_ascii_case("GET") && target == "/health" {
            if !validate_local_endpoint_request(&header_text, &local_ip, port, false) {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nX-Content-Type-Options: nosniff\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
                return;
            }
            let body = "{\"ok\":true,\"service\":\"sieve-proxy\"}";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = client.write_all(resp.as_bytes()).await;
            return;
        }

        // 5. HTTPS tunnel: CONNECT host:port
        if method.eq_ignore_ascii_case("CONNECT") {
            let Some((host, dst_port)) = parse_host_port(target, 443) else {
                let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").await;
                return;
            };
            if is_ssrf_target(&host)
                || !is_safe_hostname_syntax(&host)
                || (is_lan && !LAN_ALLOWED_PORTS.contains(&dst_port))
                || self.is_ad_blocked(&host)
            {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    .await;
                return;
            }
            if client
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .await
                .is_err()
            {
                return;
            }
            let _ = client.flush().await;
            self.tunnel_stream(client, peer, &host, dst_port, is_lan).await;
            return;
        }

        // 6. Plain HTTP proxy request (byte-safe rewrite + forced Connection: close to prevent cross-host keep-alive leak!)
        if let Some((host, dst_port, rewritten)) = rewrite_proxy_http_request(&buf[..total], header_end) {
            if is_ssrf_target(&host)
                || !is_safe_hostname_syntax(&host)
                || (is_lan && !LAN_ALLOWED_PORTS.contains(&dst_port))
                || self.is_ad_blocked(&host)
            {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    .await;
                return;
            }
            let tracker = self.sni_proxy.process_tracker();
            let app_name = if !is_lan {
                tracker.as_ref().and_then(|t| t.lookup_peer(peer, port))
            } else {
                None
            };
            let app_excluded = tracker
                .as_ref()
                .zip(app_name.as_ref())
                .map(|(t, a)| t.is_app_excluded(a))
                .unwrap_or(false);
            if !app_excluded && !is_lan && !self.shield.is_excluded(&host) {
                if let Some(relay) = self.sni_proxy.fallback_relay() {
                    if relay.enabled
                        && !relay.url.trim().is_empty()
                        && relay.routing_mode == RelayRoutingMode::AllWebExceptShield
                        && relay_via_fallback(
                            &mut client,
                            &relay,
                            &host,
                            dst_port,
                            &rewritten,
                            &self.doh,
                            port,
                        )
                        .await
                    {
                        return;
                    }
                }
            }
            let ips = self.resolve_ips(&host).await;
            if ips.is_empty() {
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
                return;
            }
            let should_bypass =
                !app_excluded && !self.shield.is_excluded(&host) && self.matcher.is_matched(&host);
            if is_lan
                && !should_bypass
                && *self.operation_mode.read().unwrap_or_else(|e| e.into_inner())
                    == OperationMode::WhitelistOnly
            {
                let _ = client
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    .await;
                return;
            }

            if !should_bypass {
                for ip in ips.iter().take(2) {
                    if let Ok(mut up) =
                        connect_with_timeout(*ip, dst_port, Duration::from_millis(3000)).await
                    {
                        let _ = up.set_nodelay(true);
                        if up.write_all(&rewritten).await.is_ok() {
                            let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                            return;
                        }
                    }
                }
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
                return;
            }

            let new_hdr_end = find_header_end(&rewritten).unwrap_or(rewritten.len());
            let has_unread_body = http_request_needs_streaming(&rewritten, new_hdr_end);
            if let Some((_h, off, len)) = try_extract_http_host(&rewritten[..new_hdr_end]) {
                if has_unread_body {
                    for ip in ips.iter().take(2) {
                        if let Ok(mut up) =
                            connect_with_timeout(*ip, dst_port, Duration::from_millis(3000)).await
                        {
                            let _ = up.set_nodelay(true);
                            if send_http_with_strategy(
                                &mut up,
                                &rewritten,
                                off,
                                len,
                                HTTP_STRATEGIES[0],
                            )
                            .await
                            .is_ok()
                            {
                                let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                                return;
                            }
                        }
                    }
                    let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
                    return;
                }
                for strat in HTTP_STRATEGIES {
                    for ip in ips.iter().take(2) {
                        if let Ok(mut up) =
                            connect_with_timeout(*ip, dst_port, Duration::from_millis(3000)).await
                        {
                            let _ = up.set_nodelay(true);
                            if send_http_with_strategy(&mut up, &rewritten, off, len, strat)
                                .await
                                .is_err()
                            {
                                continue;
                            }
                            let mut first = vec![0u8; 1024];
                            if let Ok(Ok(n)) =
                                tokio::time::timeout(Duration::from_millis(2000), up.read(&mut first))
                                    .await
                            {
                                if n > 0 && !is_isp_http_block_response(&first[..n]) {
                                    if client.write_all(&first[..n]).await.is_ok() {
                                        let _ = client.flush().await;
                                        let _ =
                                            tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536)
                                                .await;
                                    }
                                    return;
                                }
                            }
                        }
                    }
                }
            }
            let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
        }
    }

    async fn handle_socks5(
        self: Arc<Self>,
        mut client: TcpStream,
        peer: SocketAddr,
        is_lan: bool,
    ) {
        let peer_ip = peer.ip();
        let mut hdr = [0u8; 2];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut hdr)).await,
            Ok(Ok(_))
        ) || hdr[0] != 0x05
        {
            return;
        }
        let n_methods = hdr[1] as usize;
        let mut methods = vec![0u8; n_methods];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut methods)).await,
            Ok(Ok(_))
        ) {
            return;
        }
        if !methods.contains(&0x00) {
            let _ = client.write_all(&[0x05, 0xFF]).await;
            return;
        }
        if client.write_all(&[0x05, 0x00]).await.is_err() {
            return;
        }

        let mut req = [0u8; 4];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut req)).await,
            Ok(Ok(_))
        ) || req[0] != 0x05
        {
            return;
        }
        let cmd = req[1];
        if cmd != 0x01 && cmd != 0x03 {
            let _ = client
                .write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
            return;
        }

        let host = match req[3] {
            0x01 => {
                let mut ip = [0u8; 4];
                if !matches!(
                    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut ip)).await,
                    Ok(Ok(_))
                ) {
                    return;
                }
                let addr = Ipv4Addr::from(ip);
                if cmd == 0x01 && !is_public_routable_ip(IpAddr::V4(addr)) {
                    let _ = client
                        .write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                        .await;
                    return;
                }
                addr.to_string()
            }
            0x03 => {
                let mut len = [0u8; 1];
                if !matches!(
                    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut len)).await,
                    Ok(Ok(_))
                ) {
                    return;
                }
                let mut name = vec![0u8; len[0] as usize];
                if !matches!(
                    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut name)).await,
                    Ok(Ok(_))
                ) {
                    return;
                }
                let s = String::from_utf8_lossy(&name).to_ascii_lowercase();
                if !is_safe_hostname_syntax(&s) {
                    let _ = client
                        .write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                        .await;
                    return;
                }
                s
            }
            0x04 => {
                let mut ip = [0u8; 16];
                if !matches!(
                    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut ip)).await,
                    Ok(Ok(_))
                ) {
                    return;
                }
                let addr = Ipv6Addr::from(ip);
                if cmd == 0x01 && !is_public_routable_ip(IpAddr::V6(addr)) {
                    let _ = client
                        .write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                        .await;
                    return;
                }
                addr.to_string()
            }
            _ => return,
        };

        let mut port_buf = [0u8; 2];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut port_buf)).await,
            Ok(Ok(_))
        ) {
            return;
        }
        let port = u16::from_be_bytes(port_buf);

        // SOCKS5 UDP ASSOCIATE (cmd 0x03) — loopback only (blocked for untrusted LAN/Hotspot peers)
        if cmd == 0x03 {
            if is_lan {
                let _ = client
                    .write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                    .await;
                return;
            }
            self.handle_socks5_udp_associate(client, peer_ip).await;
            return;
        }

        if port == 0 || is_ssrf_target(&host) || !is_safe_hostname_syntax(&host)
            || (is_lan && !LAN_ALLOWED_PORTS.contains(&port))
            || self.is_ad_blocked(&host)
        {
            let _ = client
                .write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
            return;
        }

        if client
            .write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
            .await
            .is_err()
        {
            return;
        }
        self.tunnel_stream(client, peer, &host, port, is_lan).await;
    }

    async fn handle_socks5_udp_associate(&self, mut ctrl: TcpStream, peer_ip: IpAddr) {
        let Ok(_udp_permit) = Arc::clone(&self.udp_assoc_sem).try_acquire_owned() else {
            let _ = ctrl
                .write_all(&[0x05, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
            return;
        };
        let local_ip = ctrl
            .local_addr()
            .map(|a| a.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let Ok(client_sock) =
            crate::dns_server::bind_udp_no_connreset(SocketAddr::new(local_ip, 0))
        else {
            let _ = ctrl
                .write_all(&[0x05, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
            return;
        };
        let Ok(upstream_v4) =
            crate::dns_server::bind_udp_no_connreset(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
        else {
            return;
        };
        let upstream_v6 = crate::dns_server::bind_udp_no_connreset(SocketAddr::new(
            IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            0,
        ))
        .ok();
        let Ok(bind_addr) = client_sock.local_addr() else {
            return;
        };

        let mut reply = vec![0x05, 0x00, 0x00];
        match bind_addr.ip() {
            IpAddr::V4(v4) => {
                reply.push(0x01);
                reply.extend_from_slice(&v4.octets());
            }
            IpAddr::V6(v6) => {
                reply.push(0x04);
                reply.extend_from_slice(&v6.octets());
            }
        }
        reply.extend_from_slice(&bind_addr.port().to_be_bytes());
        if ctrl.write_all(&reply).await.is_err() {
            return;
        }

        let mut c_buf = vec![0u8; 16384];
        let mut u4_buf = vec![0u8; 16384];
        let mut u6_buf = vec![0u8; 16384];
        let mut ctrl_buf = [0u8; 16];
        let mut last_client: Option<SocketAddr> = None;
        let mut allowed_remotes: std::collections::HashSet<SocketAddr> = std::collections::HashSet::new();
        let mut idle_deadline = Instant::now() + Duration::from_secs(60);

        loop {
            let rem = idle_deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                break;
            }
            tokio::select! {
                _ = tokio::time::sleep(rem) => break,
                res = ctrl.read(&mut ctrl_buf) => {
                    if !matches!(res, Ok(n) if n > 0) { break; }
                }
                res = client_sock.recv_from(&mut c_buf) => {
                    match res {
                        Ok((n, src)) => {
                            if src.ip() != peer_ip { continue; }
                            last_client = Some(src);
                            if let Some((dst_host, dst_port, payload)) = parse_socks5_udp_packet(&c_buf[..n]) {
                                if dst_port == 0 || !is_safe_hostname_syntax(&dst_host) {
                                    continue;
                                }
                                let target_ip = if let Ok(ip) = dst_host.parse::<IpAddr>() {
                                    is_public_routable_ip(ip).then_some(ip)
                                } else if !is_ssrf_target(&dst_host) {
                                    if let Some(v4) = self.doh.resolve_a(&dst_host, false).await.first().copied() {
                                        is_public_routable_ip(IpAddr::V4(v4)).then_some(IpAddr::V4(v4))
                                    } else {
                                        self.doh
                                            .resolve_aaaa(&dst_host, false)
                                            .await
                                            .first()
                                            .copied()
                                            .filter(|v6| is_public_routable_ip(IpAddr::V6(*v6)))
                                            .map(IpAddr::V6)
                                    }
                                } else {
                                    None
                                };
                                if let Some(ip) = target_ip {
                                    let dst = SocketAddr::new(ip, dst_port);
                                    if allowed_remotes.len() < 256 || allowed_remotes.contains(&dst) {
                                        allowed_remotes.insert(dst);
                                        idle_deadline = Instant::now() + Duration::from_secs(60);
                                        if ip.is_ipv4() {
                                            let _ = upstream_v4.send_to(payload, dst).await;
                                        } else if let Some(ref u6) = upstream_v6 {
                                            let _ = u6.send_to(payload, dst).await;
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                        _ => break,
                    }
                }
                res = upstream_v4.recv_from(&mut u4_buf) => {
                    match res {
                        Ok((n, remote)) => {
                            if allowed_remotes.contains(&remote) {
                                if let Some(cli_addr) = last_client {
                                    idle_deadline = Instant::now() + Duration::from_secs(60);
                                    let pkt = build_socks5_udp_packet(remote, &u4_buf[..n]);
                                    let _ = client_sock.send_to(&pkt, cli_addr).await;
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                        Err(_) => break,
                    }
                }
                res = async {
                    match upstream_v6.as_ref() {
                        Some(u6) => u6.recv_from(&mut u6_buf).await,
                        None => std::future::pending().await,
                    }
                } => {
                    match res {
                        Ok((n, remote)) => {
                            if allowed_remotes.contains(&remote) {
                                if let Some(cli_addr) = last_client {
                                    idle_deadline = Instant::now() + Duration::from_secs(60);
                                    let pkt = build_socks5_udp_packet(remote, &u6_buf[..n]);
                                    let _ = client_sock.send_to(&pkt, cli_addr).await;
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                        Err(_) => break,
                    }
                }
            }
        }
    }

    async fn tunnel_stream(
        self: Arc<Self>,
        mut client: TcpStream,
        peer: SocketAddr,
        host: &str,
        port: u16,
        is_lan: bool,
    ) {
        let tracker = self.sni_proxy.process_tracker();
        let app_name = if !is_lan {
            tracker
                .as_ref()
                .and_then(|t| t.lookup_peer(peer, self.port()))
        } else {
            None
        };

        // Per-app .exe Exclusion Shield: pass straight through unmodified (even on shared CDNs!)
        if let (Some(ref t), Some(ref app)) = (&tracker, &app_name) {
            if t.is_app_excluded(app) {
                let ips = self.resolve_ips(host).await;
                for ip in ips.iter().take(2) {
                    if let Ok(mut up) =
                        connect_with_timeout(*ip, port, Duration::from_millis(3000)).await
                    {
                        let _ = up.set_nodelay(true);
                        t.record_event(Some(app), host, port, "excluded", ".exe kalkanı");
                        let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                        return;
                    }
                }
                return;
            }
        }

        let host_is_ip = host.parse::<IpAddr>().is_ok();
        let excluded = !host_is_ip && self.shield.is_excluded(host);
        let smart_auto = *self.operation_mode.read().unwrap_or_else(|e| e.into_inner())
            == OperationMode::SmartAuto;

        // Explicitly excluded hosts go straight through unmodified
        if excluded {
            let ips = self.resolve_ips(host).await;
            for ip in ips.iter().take(2) {
                if let Ok(mut up) =
                    connect_with_timeout(*ip, port, Duration::from_millis(3000)).await
                {
                    let _ = up.set_nodelay(true);
                    if let Some(ref t) = tracker {
                        t.record_event(
                            app_name.as_deref(),
                            host,
                            port,
                            "excluded",
                            "Oyun/Kalkan muafiyeti",
                        );
                    }
                    let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                    return;
                }
            }
            return;
        }

        // Peek first byte so non-TLS protocols (e.g., ssh.github.com:443) pass straight through!
        let mut peek = [0u8; 1];
        if !matches!(
            tokio::time::timeout(Duration::from_secs(6), client.peek(&mut peek)).await,
            Ok(Ok(1))
        ) {
            return;
        }
        if peek[0] != 0x16 {
            if !is_lan {
                if let Some(relay) = self.sni_proxy.fallback_relay() {
                    if relay.enabled
                        && !relay.url.trim().is_empty()
                        && relay.routing_mode == RelayRoutingMode::AllWebExceptShield
                        && relay_via_fallback(
                            &mut client,
                            &relay,
                            host,
                            port,
                            &[],
                            &self.doh,
                            self.port(),
                        )
                        .await
                    {
                        if let Some(ref t) = tracker {
                            t.record_event(
                                app_name.as_deref(),
                                host,
                                port,
                                "relay",
                                "Web tüneli",
                            );
                        }
                        return;
                    }
                }
            }
            if is_lan && !smart_auto && !self.matcher.is_matched(host) {
                return;
            }
            let ips = self.resolve_ips(host).await;
            for ip in ips.iter().take(2) {
                if let Ok(mut up) =
                    connect_with_timeout(*ip, port, Duration::from_millis(3000)).await
                {
                    let _ = up.set_nodelay(true);
                    let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                    return;
                }
            }
            return;
        }

        let raw = match tokio::time::timeout(
            Duration::from_secs(6),
            read_full_client_hello(&mut client, MAX_CLIENT_HELLO_BYTES),
        )
        .await
        {
            Ok(Ok(buf)) => buf,
            _ => return,
        };

        let sni_info = parse_client_hello_sni(&raw);
        let target_host = host.trim_end_matches('.').to_ascii_lowercase();
        let effective_host = match sni_info.as_ref().map(|s| s.host.as_str()) {
            Some(sni_host)
                if !sni_host.is_empty()
                    && !is_ech_outer_sni(sni_host)
                    && host_is_ip
                    && is_strict_rfc_domain(sni_host)
                    && !is_ssrf_target(sni_host)
                    && self.matcher.is_matched(sni_host) =>
            {
                sni_host.to_string()
            }
            _ => target_host,
        };

        if self.shield.is_excluded(&effective_host) && effective_host.parse::<IpAddr>().is_err() {
            if let Some(ref t) = tracker {
                t.record_event(
                    app_name.as_deref(),
                    &effective_host,
                    port,
                    "excluded",
                    "Oyun/Kalkan muafiyeti",
                );
            }
            let _ = self
                .relay_direct_passthrough(&mut client, &effective_host, port, &raw)
                .await;
            return;
        }

        // Alt-port TLS support: bypass on TLS_PORTS OR any port carrying a valid TLS ClientHello with SNI!
        let tls_eligible = TLS_PORTS.contains(&port) || sni_info.is_some();
        if !tls_eligible {
            let _ = self
                .relay_direct_passthrough(&mut client, &effective_host, port, &raw)
                .await;
            return;
        }

        // Fast-path AllWebExceptShield / Always-Relay / IP-blackhole cache (local PC only!)
        if !is_lan {
            if let Some(relay) = self.sni_proxy.fallback_relay() {
                let all_web = relay.routing_mode == RelayRoutingMode::AllWebExceptShield;
                if relay.enabled
                    && !relay.url.trim().is_empty()
                    && (all_web
                        || self.sni_proxy.should_always_relay(&effective_host)
                        || self.sni_proxy.is_blackholed(&effective_host))
                {
                    let normalized = wrap_tls_record(raw[1], raw[2], &raw[5..]);
                    if relay_via_fallback(
                        &mut client,
                        &relay,
                        &effective_host,
                        port,
                        &normalized,
                        &self.doh,
                        self.port(),
                    )
                    .await
                    {
                        if let Some(ref t) = tracker {
                            t.record_event(
                                app_name.as_deref(),
                                &effective_host,
                                port,
                                "relay",
                                if all_web { "Web tüneli" } else { "Hızlı relay" },
                            );
                        }
                        return;
                    }
                }
            }
        }

        let known_blocked = self.matcher.is_matched(&effective_host);
        let allow_oob = !is_lan && self.sni_proxy.bypass_mode().allows_oob();

        // Fast path: known-blocked domain on ANY TLS port
        if known_blocked {
            if let Some(sni) = sni_info {
                if let Some(attempt) = self
                    .sni_proxy
                    .establish_tls_bypass(
                        &effective_host,
                        port,
                        &raw,
                        sni.offset,
                        sni.length,
                        allow_oob,
                    )
                    .await
                {
                    self.sni_proxy.record_bypass_success(attempt.latency_ms);
                    if let Some(ref t) = tracker {
                        t.record_event(
                            app_name.as_deref(),
                            &effective_host,
                            port,
                            "bypass",
                            format!("{} · {} ms", attempt.strategy, attempt.latency_ms),
                        );
                    }
                    log_line(format!(
                        "PAC {}:{} -> {} [{} · {} ms{}]",
                        sanitize_log_host(&effective_host),
                        port,
                        attempt.ip,
                        attempt.strategy,
                        attempt.latency_ms,
                        if is_lan { " · paylaşım" } else { "" }
                    ));
                    self.finish_tls_relay(&mut client, attempt, is_lan).await;
                    return;
                }
            }
            if !is_lan {
                if let Some(relay) = self.sni_proxy.fallback_relay() {
                    if relay.enabled && !relay.url.trim().is_empty() {
                        let normalized = wrap_tls_record(raw[1], raw[2], &raw[5..]);
                        if relay_via_fallback(
                            &mut client,
                            &relay,
                            &effective_host,
                            port,
                            &normalized,
                            &self.doh,
                            self.port(),
                        )
                        .await
                        {
                            self.sni_proxy.mark_blackholed(&effective_host);
                            if let Some(ref t) = tracker {
                                t.record_event(
                                    app_name.as_deref(),
                                    &effective_host,
                                    port,
                                    "relay",
                                    "Son çare relay",
                                );
                            }
                            return;
                        }
                    }
                }
            }
            if let Some(ref t) = tracker {
                t.record_event(app_name.as_deref(), &effective_host, port, "failed", "Aşılamadı");
            }
            self.sni_proxy.record_failure(&effective_host);
            return;
        }

        if !smart_auto {
            if is_lan {
                return;
            }
            let _ = self
                .relay_direct_passthrough(&mut client, &effective_host, port, &raw)
                .await;
            return;
        }

        // SmartAuto (Fail-Open): check 30m direct cache, verifying ServerHello so DPI resets DO evict stale entries!
        let mut bypass_attempted = false;
        if self.is_direct_cached(&effective_host) {
            if self
                .relay_direct(&mut client, &effective_host, port, &raw)
                .await
            {
                return;
            }
            self.direct_cache
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&effective_host);
        } else if self.sni_proxy.isp_preset() == crate::config::IspPreset::GsbWifi {
            // Avoid poisoning ClientHello.random with a plain RST before splitting on FortiGate/GSBWiFi.
            let ips = self.resolve_ips(&effective_host).await;
            if let Some(ref sni) = sni_info {
                let fast_strat = self.sni_proxy.preferred_strategy_for(&effective_host);
                if let StrategyOutcome::Connected(attempt) =
                    try_strategy_on_ips(&ips, port, &raw, sni.offset, sni.length, &fast_strat).await
                {
                    self.sni_proxy.record_bypass_success(attempt.latency_ms);
                    if let Some(ref t) = tracker {
                        t.record_event(
                            app_name.as_deref(),
                            &effective_host,
                            port,
                            "bypass",
                            format!("gsb · {} · {} ms", attempt.strategy, attempt.latency_ms),
                        );
                    }
                    self.finish_tls_relay(&mut client, attempt, is_lan).await;
                    return;
                }
                bypass_attempted = true;
                // Skip candidate[0] because `fast_strat` was just tried above.
                if let Some(attempt) = self
                    .sni_proxy
                    .establish_tls_bypass_ex(
                        &effective_host,
                        port,
                        &raw,
                        sni.offset,
                        sni.length,
                        allow_oob,
                        true,
                    )
                    .await
                {
                    self.matcher.add_session_domain(&effective_host);
                    self.sni_proxy.record_bypass_success(attempt.latency_ms);
                    if let Some(ref t) = tracker {
                        t.record_event(
                            app_name.as_deref(),
                            &effective_host,
                            port,
                            "bypass",
                            format!("oto · {} · {} ms", attempt.strategy, attempt.latency_ms),
                        );
                    }
                    log_line(format!(
                        "OTOMATİK AŞILDI {}:{} -> {} [{} · {} ms{}]",
                        sanitize_log_host(&effective_host),
                        port,
                        attempt.ip,
                        attempt.strategy,
                        attempt.latency_ms,
                        if is_lan { " · paylaşım" } else { "" }
                    ));
                    self.finish_tls_relay(&mut client, attempt, is_lan).await;
                    return;
                }
            }
            if let Some((mut up, first_reply)) =
                try_direct_tls(&ips, port, &raw, SMART_DIRECT_PROBE_TIMEOUT).await
            {
                self.mark_direct_cached(&effective_host);
                if client.write_all(&first_reply).await.is_ok() {
                    let _ = client.flush().await;
                    let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                }
                return;
            }
        } else {
            // Fast direct probe (skipped on stale cache miss so we don't probe the same IPs twice!)
            let ips = self.resolve_ips(&effective_host).await;
            if let Some((mut up, first_reply)) =
                try_direct_tls(&ips, port, &raw, SMART_DIRECT_PROBE_TIMEOUT).await
            {
                self.mark_direct_cached(&effective_host);
                if client.write_all(&first_reply).await.is_ok() {
                    let _ = client.flush().await;
                    let _ = tokio::io::copy_bidirectional_with_sizes(&mut client, &mut up, 16384, 65536).await;
                }
                return;
            }
        }

        // Direct failed (DPI RST / timeout) -> seamless DPI bypass + auto-learn on ANY TLS port!
        if !bypass_attempted {
            if let Some(sni) = sni_info {
                if let Some(attempt) = self
                    .sni_proxy
                    .establish_tls_bypass(
                        &effective_host,
                        port,
                        &raw,
                        sni.offset,
                        sni.length,
                        allow_oob,
                    )
                    .await
                {
                    self.matcher.add_session_domain(&effective_host);
                    self.sni_proxy.record_bypass_success(attempt.latency_ms);
                    if let Some(ref t) = tracker {
                        t.record_event(
                            app_name.as_deref(),
                            &effective_host,
                            port,
                            "bypass",
                            format!("oto · {} · {} ms", attempt.strategy, attempt.latency_ms),
                        );
                    }
                    log_line(format!(
                        "OTOMATİK AŞILDI {}:{} -> {} [{} · {} ms{}]",
                        sanitize_log_host(&effective_host),
                        port,
                        attempt.ip,
                        attempt.strategy,
                        attempt.latency_ms,
                        if is_lan { " · paylaşım" } else { "" }
                    ));
                    self.finish_tls_relay(&mut client, attempt, is_lan).await;
                    return;
                }
            }
        }

        if !is_lan {
            if let Some(relay) = self.sni_proxy.fallback_relay() {
                if relay.enabled && !relay.url.trim().is_empty() {
                    let normalized = wrap_tls_record(raw[1], raw[2], &raw[5..]);
                    if relay_via_fallback(
                        &mut client,
                        &relay,
                        &effective_host,
                        port,
                        &normalized,
                        &self.doh,
                        self.port(),
                    )
                    .await
                    {
                        self.sni_proxy.mark_blackholed(&effective_host);
                        if let Some(ref t) = tracker {
                            t.record_event(
                                app_name.as_deref(),
                                &effective_host,
                                port,
                                "relay",
                                "Son çare relay",
                            );
                        }
                        return;
                    }
                }
            }
        }

        if let Some(ref t) = tracker {
            t.record_event(app_name.as_deref(), &effective_host, port, "failed", "Aşılamadı");
        }
        self.sni_proxy.record_failure(&effective_host);
    }

    async fn finish_tls_relay(
        &self,
        client: &mut TcpStream,
        attempt: crate::sni_proxy::UpstreamAttemptResult,
        _is_lan: bool,
    ) {
        let mut up = attempt.stream;
        if client.write_all(&attempt.first_reply).await.is_err() {
            return;
        }
        let _ = client.flush().await;
        if is_hello_retry_request(&attempt.first_reply) {
            match tokio::time::timeout(
                Duration::from_secs(5),
                read_post_hrr_client_hello(client, &mut up, MAX_CLIENT_HELLO_BYTES),
            )
            .await
            {
                Ok(Ok(PostHrrResult::SecondHello(hello2))) => {
                    if let Some(sni2) = parse_client_hello_sni(&hello2) {
                        if send_client_hello(&mut up, &hello2, sni2.offset, sni2.length, &attempt.strategy)
                            .await
                            .is_err()
                        {
                            return;
                        }
                    } else {
                        let normalized2 = wrap_tls_record(hello2[1], hello2[2], &hello2[5..]);
                        if up.write_all(&normalized2).await.is_err() {
                            return;
                        }
                    }
                }
                Ok(Ok(PostHrrResult::PassThrough)) => {}
                _ => return,
            }
        }
        let _ = tokio::io::copy_bidirectional_with_sizes(client, &mut up, 16384, 65536).await;
    }

    async fn resolve_ips(&self, host: &str) -> Vec<IpAddr> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return if is_public_routable_ip(ip) {
                vec![ip]
            } else {
                Vec::new()
            };
        }
        let mut ips: Vec<IpAddr> = self
            .doh
            .resolve_a(host, false)
            .await
            .into_iter()
            .map(IpAddr::V4)
            .collect();
        if ips.is_empty() {
            ips = self
                .doh
                .resolve_aaaa(host, false)
                .await
                .into_iter()
                .map(IpAddr::V6)
                .collect();
        }
        ips
    }

    /// Transparent passthrough with NO 1.5s `0x16`-only probe (safe for banks, anti-cheat, mTLS alerts, alt TLS ports).
    async fn relay_direct_passthrough(
        &self,
        client: &mut TcpStream,
        host: &str,
        port: u16,
        raw_hello: &[u8],
    ) -> bool {
        let ips = self.resolve_ips(host).await;
        let normalized = wrap_tls_record(raw_hello[1], raw_hello[2], &raw_hello[5..]);
        for ip in ips.iter().take(2) {
            if let Ok(mut up) = connect_with_timeout(*ip, port, Duration::from_millis(3000)).await {
                let _ = up.set_nodelay(true);
                if up.write_all(&normalized).await.is_ok() {
                    let _ = tokio::io::copy_bidirectional_with_sizes(client, &mut up, 16384, 65536).await;
                    return true;
                }
            }
        }
        false
    }

    /// Sends normalized ClientHello directly AND verifies ServerHello (`0x16`) before returning `true`,
    /// so DPI RSTs properly evict stale `direct_cache` entries!
    async fn relay_direct(
        &self,
        client: &mut TcpStream,
        host: &str,
        port: u16,
        raw_hello: &[u8],
    ) -> bool {
        let ips = self.resolve_ips(host).await;
        if let Some((mut up, first_reply)) =
            try_direct_tls(&ips, port, raw_hello, SMART_DIRECT_PROBE_TIMEOUT).await
        {
            if client.write_all(&first_reply).await.is_ok() {
                let _ = client.flush().await;
                let _ = tokio::io::copy_bidirectional_with_sizes(client, &mut up, 16384, 65536).await;
                return true;
            }
        }
        false
    }

    fn is_direct_cached(&self, host: &str) -> bool {
        let guard = self.direct_cache.read().unwrap_or_else(|e| e.into_inner());
        guard
            .get(host)
            .map(|exp| Instant::now() < *exp)
            .unwrap_or(false)
    }

    fn mark_direct_cached(&self, host: &str) {
        let mut guard = self.direct_cache.write().unwrap_or_else(|e| e.into_inner());
        if guard.len() > 4000 {
            guard.clear();
        }
        guard.insert(host.to_string(), Instant::now() + DIRECT_CACHE_TTL);
    }
}

/// Shared hardened fallback relay (supports HTTP Basic auth, SOCKS5 RFC 1928/1929 auth,
/// self-loop guard, DNS-rebinding public-IP check, variable-length ATYP replies, strict timeouts).
pub async fn relay_via_fallback<S>(
    client: &mut S,
    relay: &FallbackRelayConfig,
    target_host: &str,
    target_port: u16,
    initial_bytes: &[u8],
    doh: &DohClient,
    self_proxy_port: u16,
) -> bool
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    if !is_safe_hostname_syntax(target_host) || is_ssrf_target(target_host) || target_port == 0 {
        return false;
    }
    // Block DNS rebinding into private/loopback networks via fallback relay.
    if target_host.parse::<IpAddr>().is_err() {
        let v4 = doh.resolve_a(target_host, false).await;
        if v4.is_empty() {
            let v6 = doh.resolve_aaaa(target_host, false).await;
            if v6.is_empty() {
                return false;
            }
        }
    }
    let url = relay.url.trim();
    if url.starts_with("vless://") {
        return crate::upstream_tunnel::relay_via_vless(
            client,
            url,
            target_host,
            target_port,
            initial_bytes,
            doh,
            self_proxy_port,
        )
        .await;
    }
    if url.starts_with("https://") {
        return crate::upstream_tunnel::relay_via_https_proxy(
            client,
            url,
            target_host,
            target_port,
            initial_bytes,
            doh,
            self_proxy_port,
        )
        .await;
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let (auth, hostport) = split_user_pass(rest.trim_end_matches('/'));
        let Some((rhost, rport)) = parse_host_port(hostport, 8080) else {
            return false;
        };
        if rhost.chars().any(|c| c.is_control() || c.is_whitespace())
            || is_self_proxy_target(&rhost, rport, self_proxy_port)
        {
            return false;
        }
        let Some(mut up) = crate::upstream_tunnel::connect_upstream_tcp(&rhost, rport, doh).await
        else {
            return false;
        };
        let formatted_host = if target_host.contains(':') && !target_host.starts_with('[') {
            format!("[{}]", target_host)
        } else {
            target_host.to_string()
        };
        let mut req = format!(
            "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\n",
            formatted_host, target_port, formatted_host, target_port
        );
        if let Some((user, pass)) = auth {
            let u = percent_decode_simple(user);
            let p = percent_decode_simple(pass);
            let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", u, p));
            req.push_str(&format!("Proxy-Authorization: Basic {}\r\n", token));
        }
        req.push_str("\r\n");
        if up.write_all(req.as_bytes()).await.is_err() {
            return false;
        }
        // Read full HTTP response header until \r\n\r\n so leftover bytes never leak into TLS stream
        let mut hdr = Vec::with_capacity(512);
        let mut byte = [0u8; 1];
        let ok_hdr = tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
            while hdr.len() < 4096 {
                let n = up.read(&mut byte).await?;
                if n == 0 {
                    return Ok::<bool, std::io::Error>(false);
                }
                hdr.push(byte[0]);
                if hdr.ends_with(b"\r\n\r\n") {
                    return Ok(true);
                }
            }
            Ok(false)
        })
        .await;
        if !matches!(ok_hdr, Ok(Ok(true))) {
            return false;
        }
        let text = String::from_utf8_lossy(&hdr);
        if !text.starts_with("HTTP/1.1 200") && !text.starts_with("HTTP/1.0 200") {
            return false;
        }
        if up.write_all(initial_bytes).await.is_err() {
            return false;
        }
        log_line(format!("SON ÇARE RELAY (HTTP): {}", sanitize_log_host(target_host)));
        let _ = tokio::io::copy_bidirectional_with_sizes(client, &mut up, 16384, 65536).await;
        return true;
    }

    if let Some(rest) = url.strip_prefix("socks5://") {
        let (auth, hostport) = split_user_pass(rest.trim_end_matches('/'));
        let Some((rhost, rport)) = parse_host_port(hostport, 1080) else {
            return false;
        };
        if rhost.chars().any(|c| c.is_control() || c.is_whitespace())
            || is_self_proxy_target(&rhost, rport, self_proxy_port)
        {
            return false;
        }
        let Some(mut up) = crate::upstream_tunnel::connect_upstream_tcp(&rhost, rport, doh).await
        else {
            return false;
        };

        let greet: &[u8] = if auth.is_some() {
            &[0x05, 0x02, 0x00, 0x02]
        } else {
            &[0x05, 0x01, 0x00]
        };
        if up.write_all(greet).await.is_err() {
            return false;
        }
        let mut choice = [0u8; 2];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, up.read_exact(&mut choice)).await,
            Ok(Ok(_))
        ) || choice[0] != 0x05
        {
            return false;
        }
        if choice[1] == 0x02 {
            let Some((user, pass)) = auth else {
                return false;
            };
            let u = percent_decode_simple(user);
            let p = percent_decode_simple(pass);
            let ub = u.as_bytes();
            let pb = p.as_bytes();
            if ub.len() > 255 || pb.len() > 255 {
                return false;
            }
            let mut msg = Vec::with_capacity(3 + ub.len() + pb.len());
            msg.push(0x01);
            msg.push(ub.len() as u8);
            msg.extend_from_slice(ub);
            msg.push(pb.len() as u8);
            msg.extend_from_slice(pb);
            if up.write_all(&msg).await.is_err() {
                return false;
            }
            let mut ack = [0u8; 2];
            if !matches!(
                tokio::time::timeout(HANDSHAKE_TIMEOUT, up.read_exact(&mut ack)).await,
                Ok(Ok(_))
            ) || ack[1] != 0x00
            {
                return false;
            }
        } else if choice[1] != 0x00 {
            return false;
        }

        let mut req = Vec::with_capacity(24);
        if let Ok(ip) = target_host.parse::<IpAddr>() {
            match ip {
                IpAddr::V4(v4) => {
                    req.extend_from_slice(&[0x05, 0x01, 0x00, 0x01]);
                    req.extend_from_slice(&v4.octets());
                }
                IpAddr::V6(v6) => {
                    req.extend_from_slice(&[0x05, 0x01, 0x00, 0x04]);
                    req.extend_from_slice(&v6.octets());
                }
            }
        } else {
            let hb = target_host.as_bytes();
            if hb.len() > 255 {
                return false;
            }
            req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, hb.len() as u8]);
            req.extend_from_slice(hb);
        }
        req.extend_from_slice(&target_port.to_be_bytes());
        if up.write_all(&req).await.is_err() {
            return false;
        }

        // RFC 1928 variable-length reply parsing (handles IPv4, Domain, AND IPv6 cleanly!)
        let mut rep = [0u8; 4];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, up.read_exact(&mut rep)).await,
            Ok(Ok(_))
        ) || rep[0] != 0x05
            || rep[1] != 0x00
        {
            return false;
        }
        let skip_len = match rep[3] {
            0x01 => 4 + 2,
            0x04 => 16 + 2,
            0x03 => {
                let mut dl = [0u8; 1];
                if !matches!(
                    tokio::time::timeout(HANDSHAKE_TIMEOUT, up.read_exact(&mut dl)).await,
                    Ok(Ok(_))
                ) {
                    return false;
                }
                dl[0] as usize + 2
            }
            _ => return false,
        };
        let mut skip = vec![0u8; skip_len];
        if !matches!(
            tokio::time::timeout(HANDSHAKE_TIMEOUT, up.read_exact(&mut skip)).await,
            Ok(Ok(_))
        ) {
            return false;
        }

        if up.write_all(initial_bytes).await.is_err() {
            return false;
        }
        log_line(format!("SON ÇARE RELAY (SOCKS5): {}", sanitize_log_host(target_host)));
        let _ = tokio::io::copy_bidirectional_with_sizes(client, &mut up, 16384, 65536).await;
        return true;
    }
    false
}

fn split_user_pass(authority: &str) -> (Option<(&str, &str)>, &str) {
    if let Some((creds, host)) = authority.rsplit_once('@') {
        if let Some((u, p)) = creds.split_once(':') {
            return (Some((u, p)), host);
        }
    }
    (None, authority)
}

fn percent_decode_simple(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn try_direct_tls(
    ips: &[IpAddr],
    port: u16,
    raw_hello: &[u8],
    timeout: Duration,
) -> Option<(TcpStream, Vec<u8>)> {
    let normalized = wrap_tls_record(*raw_hello.get(1)?, *raw_hello.get(2)?, raw_hello.get(5..)?);
    let jobs = ips.iter().take(2).map(|&ip| {
        let hello = &normalized;
        async move {
            let mut sock = connect_with_timeout(ip, port, Duration::from_millis(1800)).await.ok()?;
            let _ = sock.set_nodelay(true);
            let mut reply = vec![0u8; 4096];
            let mut n = tokio::time::timeout(timeout, async {
                sock.write_all(hello).await?;
                sock.read(&mut reply).await
            }).await.ok()?.ok()?;
            if n == 0 || reply[0] != 0x16 { return None; }
            let deadline = Instant::now() + Duration::from_millis(400);
            while n < 43 {
                let rem = deadline.saturating_duration_since(Instant::now());
                if rem.is_zero() { return None; }
                match tokio::time::timeout(rem, sock.read(&mut reply[n..])).await {
                    Ok(Ok(extra)) if extra > 0 => n += extra,
                    _ => return None,
                }
            }
            if reply[1] != 0x03 || reply[5] != 0x02 { return None; }
            reply.truncate(n);
            Some((sock, reply))
        }
    }).collect::<Vec<_>>();
    crate::stagger::first(jobs, Duration::from_millis(180)).await
}

fn is_ech_outer_sni(sni: &str) -> bool {
    let s = sni.trim().trim_end_matches('.').to_ascii_lowercase();
    s == "cloudflare-ech.com" || s.ends_with(".ech.arpa") || s.contains("-ech.")
}

fn is_self_proxy_target(rhost: &str, rport: u16, self_proxy_port: u16) -> bool {
    let h = rhost.trim().trim_matches(|c| c == '[' || c == ']').trim_end_matches('.').to_ascii_lowercase();
    let is_local = h == "localhost"
        || h.ends_with(".localhost")
        || h.parse::<IpAddr>()
            .map(|ip| ip.is_loopback() || ip.is_unspecified())
            .unwrap_or(false);
    is_local && ((self_proxy_port > 0 && rport == self_proxy_port) || matches!(rport, 53 | 80 | 443))
}

fn validate_local_endpoint_request(
    header_text: &str,
    local_ip: &str,
    port: u16,
    allow_cross_site_nav: bool,
) -> bool {
    let expected_host_port = if local_ip.contains(':') {
        format!("[{}]:{}", local_ip, port)
    } else {
        format!("{}:{}", local_ip, port)
    };
    let expected_origin = format!("http://{}", expected_host_port);
    let mut host_ok = false;

    for line in header_text.lines().skip(1) {
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        let n = name.trim();
        let v = val.trim();
        if n.eq_ignore_ascii_case("Host") {
            let vl = v.to_ascii_lowercase();
            host_ok = vl == expected_host_port.to_ascii_lowercase()
                || vl == local_ip.to_ascii_lowercase()
                || (local_ip == "127.0.0.1" && (vl == format!("localhost:{port}") || vl == "localhost"));
        } else if n.eq_ignore_ascii_case("Sec-Fetch-Dest") {
            if v.eq_ignore_ascii_case("script") {
                return false;
            }
        } else if n.eq_ignore_ascii_case("Sec-Fetch-Site") {
            if !allow_cross_site_nav && v.eq_ignore_ascii_case("cross-site") {
                return false;
            }
        } else if n.eq_ignore_ascii_case("Origin")
            && !v.eq_ignore_ascii_case(&expected_origin)
            && !(local_ip == "127.0.0.1"
                && v.eq_ignore_ascii_case(&format!("http://localhost:{port}")))
        {
            return false;
        }
    }
    host_ok
}

fn is_strict_rfc_domain(host: &str) -> bool {
    let h = host.trim_end_matches('.');
    if h.is_empty() || h.len() > 253 {
        return false;
    }
    let labels: Vec<&str> = h.split('.').collect();
    if labels.is_empty() {
        return false;
    }
    for lbl in &labels {
        if lbl.is_empty() || lbl.len() > 63 {
            return false;
        }
        let b = lbl.as_bytes();
        if b[0] == b'-' || b[b.len() - 1] == b'-' {
            return false;
        }
        if !b
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
        {
            return false;
        }
    }
    let tld = labels[labels.len() - 1];
    // Reject numeric/octal/hex TLD forms such as 127.1, 0177.0.0.1, 0x7f.0.0.1, 2130706433.
    tld.len() >= 2
        && (tld.bytes().all(|c| c.is_ascii_lowercase())
            || (tld.starts_with("xn--") && tld.len() > 4))
}

fn parse_host_port(target: &str, default_port: u16) -> Option<(String, u16)> {
    let t = target.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(rest) = t.strip_prefix('[') {
        let end = rest.find(']')?;
        let host = rest[..end].to_string();
        if host.is_empty() || host.contains('%') {
            return None;
        }
        let tail = &rest[end + 1..];
        let port = if tail.is_empty() {
            default_port
        } else {
            let p_str = tail.strip_prefix(':')?;
            let p = p_str.parse::<u16>().ok()?;
            if p == 0 {
                return None;
            }
            p
        };
        return Some((host, port));
    }
    if let Some(idx) = t.rfind(':') {
        let host = t[..idx].trim().to_ascii_lowercase();
        // Reject unbracketed multi-colon malformed strings like "127.0.0.1:80:443".
        if host.is_empty() || host.contains(':') {
            return None;
        }
        let p = t[idx + 1..].parse::<u16>().ok()?;
        if p == 0 {
            return None;
        }
        Some((host, p))
    } else {
        Some((t.to_ascii_lowercase(), default_port))
    }
}

fn is_safe_hostname_syntax(host: &str) -> bool {
    let h = host.trim_end_matches('.');
    if h.is_empty() || h.len() > 253 {
        return false;
    }
    if h.parse::<IpAddr>().is_ok() {
        return true;
    }
    is_strict_rfc_domain(&h.to_ascii_lowercase())
}

pub fn is_ssrf_target(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty()
        || h.contains('[')
        || h.contains(']')
        || h.contains('%')
        || h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".lan")
        || h.ends_with(".internal")
        || h.ends_with(".home.arpa")
    {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return !is_public_routable_ip(ip);
    }
    !is_strict_rfc_domain(&h)
}

/// Byte-safe HTTP proxy request rewrite (no UTF-8 lossy index panic!) + forced `Connection: close`.
pub fn rewrite_proxy_http_request(buf: &[u8], header_end: usize) -> Option<(String, u16, Vec<u8>)> {
    let line_end = buf.windows(2).position(|w| w == b"\r\n")?;
    let first_line = &buf[..line_end];
    let mut parts = first_line.split(|&b| b == b' ');
    let method = parts.next()?;
    let url = parts.next()?;
    let version = parts.next().unwrap_or(b"HTTP/1.1");

    let url_str = std::str::from_utf8(url).ok()?;
    let rest = url_str.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = parse_host_port(authority, 80)?;

    let mut out = Vec::with_capacity(buf.len() + 24);
    out.extend_from_slice(method);
    out.push(b' ');
    out.extend_from_slice(path.as_bytes());
    out.push(b' ');
    out.extend_from_slice(version);
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(&buf[line_end + 2..]);

    let new_header_end = find_header_end(&out).unwrap_or(header_end.min(out.len()));
    let closed = force_http_connection_close(&out, new_header_end);
    // Always strip Proxy-Authorization even when Upgrade skips Connection rewriting.
    let stripped = strip_proxy_headers(&closed);
    Some((host, port, stripped))
}

fn strip_proxy_headers(raw: &[u8]) -> Vec<u8> {
    let Some(end) = find_header_end(raw) else {
        return raw.to_vec();
    };
    let headers = &raw[..end - 4];
    let body = &raw[end..];
    let mut out = Vec::with_capacity(raw.len());
    for (idx, line) in headers.split(|&b| b == b'\n').enumerate() {
        let trimmed = line.strip_suffix(b"\r").unwrap_or(line);
        if idx > 0
            && ((trimmed.len() >= 20
                && trimmed[..20].eq_ignore_ascii_case(b"proxy-authorization:"))
                || (trimmed.len() >= 17
                    && trimmed[..17].eq_ignore_ascii_case(b"proxy-connection:")))
        {
            continue;
        }
        out.extend_from_slice(trimmed);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(body);
    out
}

fn parse_socks5_udp_packet(pkt: &[u8]) -> Option<(String, u16, &[u8])> {
    if pkt.len() < 7 || pkt[0] != 0x00 || pkt[1] != 0x00 || pkt[2] != 0x00 {
        return None; // Invalid RSV or unsupported fragmentation
    }
    match pkt[3] {
        0x01 if pkt.len() >= 10 => {
            let ip = Ipv4Addr::new(pkt[4], pkt[5], pkt[6], pkt[7]);
            let port = u16::from_be_bytes([pkt[8], pkt[9]]);
            Some((ip.to_string(), port, &pkt[10..]))
        }
        0x04 if pkt.len() >= 22 => {
            let mut oct = [0u8; 16];
            oct.copy_from_slice(&pkt[4..20]);
            let ip = Ipv6Addr::from(oct);
            let port = u16::from_be_bytes([pkt[20], pkt[21]]);
            Some((ip.to_string(), port, &pkt[22..]))
        }
        0x03 if pkt.len() >= 5 => {
            let len = pkt[4] as usize;
            if pkt.len() < 5 + len + 2 {
                return None;
            }
            let host = String::from_utf8_lossy(&pkt[5..5 + len]).to_ascii_lowercase();
            let port = u16::from_be_bytes([pkt[5 + len], pkt[6 + len]]);
            Some((host, port, &pkt[7 + len..]))
        }
        _ => None,
    }
}

fn build_socks5_udp_packet(remote: SocketAddr, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(22 + payload.len());
    out.extend_from_slice(&[0x00, 0x00, 0x00]);
    match remote.ip() {
        IpAddr::V4(v4) => {
            out.push(0x01);
            out.extend_from_slice(&v4.octets());
        }
        IpAddr::V6(v6) => {
            out.push(0x04);
            out.extend_from_slice(&v6.octets());
        }
    }
    out.extend_from_slice(&remote.port().to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Generates a PAC script with ZERO `isInNet()` / `dnsResolve()` calls (fixes Hotspot ProxyOnly & PC relay bug!).
pub fn build_pac_script(
    proxy_ip: &str,
    port: u16,
    mode: OperationMode,
    excluded_domains: &[String],
    matched_domains: &[String],
) -> String {
    build_pac_script_with_suffixes(proxy_ip, port, mode, excluded_domains, matched_domains, &[])
}

pub fn build_pac_script_with_suffixes(
    proxy_ip: &str,
    port: u16,
    mode: OperationMode,
    excluded_domains: &[String],
    matched_domains: &[String],
    split_suffixes: &[String],
) -> String {
    let mut excl_js = String::new();
    for d in excluded_domains {
        let escaped = d.replace(['\\', '"'], "");
        excl_js.push_str(&format!("    \"{}\",\n", escaped));
    }
    let mut extra_suffix_checks = String::new();
    for sfx in split_suffixes {
        let escaped = sfx.trim().trim_matches('.').to_ascii_lowercase();
        let valid = !escaped.is_empty()
            && escaped.len() <= 128
            && escaped.split('.').all(|lbl| {
                !lbl.is_empty()
                    && lbl
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            });
        if valid {
            extra_suffix_checks.push_str(&format!(
                "      shExpMatch(host, \"*.{}\") ||\n",
                escaped
            ));
        }
    }

    if mode == OperationMode::SmartAuto {
        format!(
            r#"function FindProxyForURL(url, host) {{
  host = host.toLowerCase().replace(/\.$/, "");
  if (isPlainHostName(host) ||
      host === "localhost" ||
      shExpMatch(host, "*.localhost") ||
      shExpMatch(host, "*.local") ||
      shExpMatch(host, "*.lan") ||
      shExpMatch(host, "*.internal") ||
      shExpMatch(host, "*.home.arpa") ||
{}      /^(0\.|127\.|10\.|192\.168\.|169\.254\.|100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.|172\.(1[6-9]|2[0-9]|3[01])\.)/.test(host) ||
      /^(?:\[)?(?:fe80:|fc|fd|::1(?:\]|$)|::ffff:)/i.test(host)) {{
    return "DIRECT";
  }}
  var excluded = [
{}  ];
  for (var i = 0; i < excluded.length; i++) {{
    var d = excluded[i];
    if (host === d || dnsDomainIs(host, "." + d)) {{
      return "DIRECT";
    }}
  }}
  return "PROXY {}:{}; DIRECT";
}}
"#,
            extra_suffix_checks, excl_js, proxy_ip, port
        )
    } else {
        let mut match_js = String::new();
        for d in matched_domains {
            let escaped = d.replace(['\\', '"'], "");
            match_js.push_str(&format!("    \"{}\",\n", escaped));
        }
        format!(
            r#"function FindProxyForURL(url, host) {{
  host = host.toLowerCase().replace(/\.$/, "");
  if (isPlainHostName(host) || host === "localhost" || shExpMatch(host, "*.localhost") || shExpMatch(host, "*.local") || shExpMatch(host, "*.lan") || shExpMatch(host, "*.internal") || shExpMatch(host, "*.home.arpa") ||
{}      false) {{
    return "DIRECT";
  }}
  var excluded = [
{}  ];
  for (var i = 0; i < excluded.length; i++) {{
    var d = excluded[i];
    if (host === d || dnsDomainIs(host, "." + d)) {{
      return "DIRECT";
    }}
  }}
  var included = [
{}  ];
  for (var j = 0; j < included.length; j++) {{
    var r = included[j];
    if (host === r || dnsDomainIs(host, "." + r)) {{
      return "PROXY {}:{}; DIRECT";
    }}
  }}
  return "DIRECT";
}}
"#,
            extra_suffix_checks, excl_js, match_js, proxy_ip, port
        )
    }
}

pub fn build_mobile_setup_html(ip: &str, port: u16) -> String {
    let pac_url = format!("http://{}:{}/sieve.pac", ip, port);
    format!(
        r#"<!DOCTYPE html>
<html lang="tr">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Sieve Mobil Kurulum</title>
<style>
  body{{background:#0b0e14;color:#f1f5f9;font-family:system-ui,sans-serif;margin:0;padding:20px;line-height:1.5}}
  .card{{max-width:460px;margin:0 auto 14px;background:#141923;border:1px solid #232b3a;border-radius:14px;padding:18px}}
  h1{{font-size:20px;margin:0 0 6px}} p{{color:#94a3b8;font-size:13.5px;margin:0 0 12px}}
  .box{{background:#0d1118;border:1px solid #232b3a;border-radius:9px;padding:10px 12px;font-family:monospace;font-size:13px;word-break:break-all;margin-bottom:10px}}
  .btn{{display:block;width:100%;text-align:center;background:#3b82f6;color:#fff;text-decoration:none;border:0;border-radius:10px;padding:12px;font-size:14px;font-weight:600;cursor:pointer;box-sizing:border-box;margin-bottom:8px}}
  .btn.sec{{background:#1e293b;border:1px solid #334155}}
  .ok{{color:#22c55e;font-weight:600}}
</style>
</head>
<body>
<div class="card">
  <h1>Sieve Mobil Kurulum</h1>
  <p>Bu cihaza VPN veya uygulama kurmadan Hotspot üzerinden sansürsüz internet bağlantısı.</p>
  <a class="btn" href="/sieve.mobileconfig">iPhone / iPad Profilini İndir (.mobileconfig)</a>
  <div class="box" id="pac">{pac}</div>
  <button class="btn sec" onclick="cp('{pac}')">PAC Adresini Kopyala</button>
  <button class="btn sec" onclick="cp('{ip}:{port}')">Manuel Proxy Kopyala ({ip}:{port})</button>
  <button class="btn sec" onclick="testConn()">Bağlantıyı Test Et</button>
  <div id="res" style="font-size:13px;margin-top:6px;"></div>
</div>
<div class="card">
  <b>Android 2 Adımlı Kurulum</b>
  <p style="margin-top:6px">1. Wi-Fi → bağlı Hotspot ağına bas → Düzenle → Gelişmiş.<br>2. Proxy → <b>Otomatik (PAC)</b> seçip yukarıdaki adresi yapıştır.<br><i>Not: Android Özel DNS açıksa bile bu mod %100 çalışır.</i></p>
</div>
<script>
function cp(t){{if(navigator.clipboard)navigator.clipboard.writeText(t);else prompt('Kopyala:',t);document.getElementById('res').innerHTML='<span class="ok">Kopyalandı!</span>';}}
function testConn(){{fetch('/health').then(r=>r.json()).then(()=>document.getElementById('res').innerHTML='<span class="ok">✓ Sieve Proxy aktif ve erişilebilir!</span>').catch(()=>document.getElementById('res').textContent='× Bağlantı kurulamadı.');}}
</script>
</body>
</html>"#,
        pac = pac_url,
        ip = ip,
        port = port
    )
}

pub fn build_ios_mobileconfig(ip: &str, port: u16) -> String {
    let pac_url = format!("http://{}:{}/sieve.pac", ip, port);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>PayloadContent</key>
  <array>
    <dict>
      <key>PayloadDescription</key><string>Sieve Hotspot Otomatik Proxy (PAC)</string>
      <key>PayloadDisplayName</key><string>Sieve Proxy Ayarı</string>
      <key>PayloadIdentifier</key><string>org.sieve.hotspot.pac</string>
      <key>PayloadType</key><string>com.apple.proxy.http.global</string>
      <key>PayloadUUID</key><string>E59C68D0-6B4A-4B4E-9F60-2E31F8A10002</string>
      <key>PayloadVersion</key><integer>1</integer>
      <key>ProxyType</key><string>Auto</string>
      <key>ProxyPACURL</key><string>{}</string>
    </dict>
  </array>
  <key>PayloadDisplayName</key><string>Sieve Hotspot Sansürsüz İnternet</string>
  <key>PayloadIdentifier</key><string>org.sieve.hotspot.profile</string>
  <key>PayloadOrganization</key><string>Sieve Open Source Project</string>
  <key>PayloadType</key><string>Configuration</string>
  <key>PayloadUUID</key><string>E59C68D0-6B4A-4B4E-9F60-2E31F8A10001</string>
  <key>PayloadVersion</key><integer>1</integer>
</dict>
</plist>"#,
        pac_url
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pac_script_has_zero_isinnet_dns_calls() {
        let excluded = vec!["gov.tr".to_string(), "riotgames.com".to_string()];
        let matched = vec!["discord.com".to_string()];
        let pac = build_pac_script("127.0.0.1", 8080, OperationMode::SmartAuto, &excluded, &matched);
        assert!(!pac.contains("isInNet("));
        assert!(!pac.contains("dnsResolve("));
        assert!(pac.contains("*.localhost"));
        assert!(pac.contains("*.internal"));
        assert!(pac.contains("100\\.(6[4-9]"));
        assert!(pac.contains("fe80:"));
        assert!(pac.contains("PROXY 127.0.0.1:8080; DIRECT"));

        let wl = build_pac_script("192.168.137.1", 8080, OperationMode::WhitelistOnly, &excluded, &matched);
        assert!(!wl.contains("isInNet("));
        assert!(wl.contains("*.localhost"));
        assert!(wl.contains("\"discord.com\""));
    }

    #[test]
    fn parse_host_port_rejects_zero_and_non_numeric() {
        assert_eq!(parse_host_port("example.com:443", 80), Some(("example.com".into(), 443)));
        assert_eq!(parse_host_port("[::1]:8443", 443), Some(("::1".into(), 8443)));
        assert_eq!(parse_host_port("example.com:0", 443), None);
        assert_eq!(parse_host_port("example.com:abc", 443), None);
    }

    #[test]
    fn ssrf_target_blocks_trailing_dot_and_home_arpa() {
        assert!(is_ssrf_target("localhost."));
        assert!(is_ssrf_target("app.localhost"));
        assert!(is_ssrf_target("router.home.arpa"));
        assert!(is_ssrf_target("127.0.0.1"));
        assert!(is_ssrf_target("192.168.137.1"));
        assert!(!is_ssrf_target("discord.com"));
    }

    #[test]
    fn rewrite_http_handles_invalid_utf8_without_panic_and_forces_close() {
        let raw = b"GET http://example.com/\xff\xfe HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n";
        let end = find_header_end(raw).unwrap();
        let res = rewrite_proxy_http_request(raw, end);
        // Invalid UTF-8 URL cleanly returns None instead of panicking!
        assert!(res.is_none());

        let valid = b"GET http://example.com/test HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n";
        let (h, p, out) = rewrite_proxy_http_request(valid, find_header_end(valid).unwrap()).unwrap();
        assert_eq!(h, "example.com");
        assert_eq!(p, 80);
        let txt = String::from_utf8_lossy(&out);
        assert!(txt.contains("Connection: close"));
        assert!(!txt.contains("keep-alive"));
    }

    #[test]
    fn mobile_portal_and_ios_profile_generate_cleanly() {
        let html = build_mobile_setup_html("192.168.137.1", 8080);
        assert!(html.contains("/sieve.mobileconfig"));
        let xml = build_ios_mobileconfig("192.168.137.1", 8080);
        assert!(xml.contains("com.apple.proxy.http.global"));
        assert!(xml.contains("http://192.168.137.1:8080/sieve.pac"));
    }

    #[test]
    fn host_port_and_ssrf_bypasses_are_rejected() {
        assert_eq!(parse_host_port("127.0.0.1:80:443", 443), None);
        assert_eq!(parse_host_port("fe80::1%eth0:443", 443), None);
        assert!(is_ssrf_target("::1"));
        assert!(is_ssrf_target("::ffff:127.0.0.1"));
        assert!(is_ssrf_target("127.1"));
        assert!(is_ssrf_target("0177.0.0.1"));
        assert!(is_ssrf_target("0x7f.0.0.1"));
        assert!(!is_ssrf_target("www.example.com"));
        assert!(!is_safe_hostname_syntax("bad host"));
        assert!(!is_safe_hostname_syntax("127.0.0.1%eth0"));
    }

    #[test]
    fn local_endpoint_request_validation_enforces_origin_and_fetch_headers() {
        let valid = "GET /sieve.pac HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nSec-Fetch-Site: same-origin\r\n\r\n";
        assert!(validate_local_endpoint_request(valid, "127.0.0.1", 8080, false));

        let bad_host = "GET /sieve.pac HTTP/1.1\r\nHost: evil.example\r\n\r\n";
        assert!(!validate_local_endpoint_request(bad_host, "127.0.0.1", 8080, false));

        let bad_origin = "GET /sieve.pac HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nOrigin: https://evil.example\r\n\r\n";
        assert!(!validate_local_endpoint_request(bad_origin, "127.0.0.1", 8080, false));

        let script_dest = "GET /sieve.pac HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nSec-Fetch-Dest: script\r\n\r\n";
        assert!(!validate_local_endpoint_request(script_dest, "127.0.0.1", 8080, false));

        let cross_site = "GET /setup HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nSec-Fetch-Site: cross-site\r\n\r\n";
        assert!(!validate_local_endpoint_request(cross_site, "127.0.0.1", 8080, false));
    }

    #[test]
    fn strip_proxy_headers_removes_auth_and_bare_proxy_connection() {
        let raw = b"GET / HTTP/1.1\r\nHost: example.com\r\nProxy-Authorization: Basic abc123\r\nProxy-Connection: keep-alive\r\nProxy-Connection:\r\nConnection: close\r\n\r\n";
        let out = String::from_utf8(strip_proxy_headers(raw)).unwrap();
        assert!(!out.to_ascii_lowercase().contains("proxy-authorization:"));
        assert!(!out.to_ascii_lowercase().contains("proxy-connection:"));
        assert!(out.contains("Host: example.com\r\n"));
        assert!(out.contains("Connection: close\r\n"));
    }
}
