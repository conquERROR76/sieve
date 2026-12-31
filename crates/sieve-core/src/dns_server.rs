use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{watch, Semaphore};

use crate::adblock::AdBlocker;
use crate::doh::{parse_a_records_unfiltered, DohClient};
use crate::log_bus::log_line;
use crate::matcher::{
    is_anticheat_domain, is_captive_portal_domain, is_udp_passthrough, DomainMatcher,
    ExclusionShield,
};

const MAX_CACHE_ENTRIES: usize = 3000;
const RECENT_QUERY_WINDOW: Duration = Duration::from_secs(30);
const MAX_RECENT_QUERIES: usize = 600;
const MAX_UDP_CONCURRENT: usize = 256;
const MAX_TCP_CONCURRENT: usize = 64;
const FIREFOX_DOH_CANARY: &str = "use-application-dns.net";
const ICLOUD_RELAY_CANARIES: &[&str] = &["mask.icloud.com", "mask-h2.icloud.com"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentDnsEntry {
    pub domain: String,
    pub matched: bool,
    pub excluded: bool,
    pub age_secs: u64,
}

#[derive(Clone)]
struct DnsCacheEntry {
    response: Vec<u8>,
    expires_at: Instant,
}

struct RecentRecord {
    domain: String,
    matched: bool,
    excluded: bool,
    at: Instant,
}

pub struct LocalDnsServer {
    matcher: Arc<DomainMatcher>,
    shield: Arc<ExclusionShield>,
    doh: Arc<DohClient>,
    ad_blocker: RwLock<Option<Arc<AdBlocker>>>,
    port: u16,
    upstreams: RwLock<Vec<Ipv4Addr>>,
    dhcp_upstreams: RwLock<Vec<Ipv4Addr>>,
    doh_fail_streak: AtomicU32,
    fail_open_until: RwLock<Option<Instant>>,
    encrypt_all_dns: AtomicBool,
    auto_detect_poisoning: AtomicBool,
    strip_quic_https: AtomicBool,
    block_icloud_relay: AtomicBool,
    split_suffixes: RwLock<Vec<String>>,
    synthetic_ipv4: RwLock<Ipv4Addr>,
    hotspot_ip: RwLock<Option<Ipv4Addr>>,
    hotspot_subnet: RwLock<Option<crate::sni_proxy::IpSubnet>>,
    bind_ipv6_loopback: AtomicBool,
    cache: RwLock<HashMap<String, DnsCacheEntry>>,
    recent_queries: Mutex<VecDeque<RecentRecord>>,
    udp_sem: Arc<Semaphore>,
    tcp_sem: Arc<Semaphore>,
    running: AtomicBool,
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
}

impl LocalDnsServer {
    pub fn new(
        matcher: Arc<DomainMatcher>,
        shield: Arc<ExclusionShield>,
        doh: Arc<DohClient>,
        port: u16,
    ) -> Self {
        Self {
            matcher,
            shield,
            doh,
            ad_blocker: RwLock::new(None),
            port,
            upstreams: RwLock::new(vec![Ipv4Addr::new(8, 8, 8, 8), Ipv4Addr::new(1, 1, 1, 1)]),
            dhcp_upstreams: RwLock::new(Vec::new()),
            doh_fail_streak: AtomicU32::new(0),
            fail_open_until: RwLock::new(None),
            encrypt_all_dns: AtomicBool::new(true),
            auto_detect_poisoning: AtomicBool::new(true),
            strip_quic_https: AtomicBool::new(true),
            block_icloud_relay: AtomicBool::new(true),
            split_suffixes: RwLock::new(Vec::new()),
            synthetic_ipv4: RwLock::new(Ipv4Addr::LOCALHOST),
            hotspot_ip: RwLock::new(None),
            hotspot_subnet: RwLock::new(None),
            bind_ipv6_loopback: AtomicBool::new(false),
            cache: RwLock::new(HashMap::new()),
            recent_queries: Mutex::new(VecDeque::with_capacity(MAX_RECENT_QUERIES)),
            udp_sem: Arc::new(Semaphore::new(MAX_UDP_CONCURRENT)),
            tcp_sem: Arc::new(Semaphore::new(MAX_TCP_CONCURRENT)),
            running: AtomicBool::new(false),
            stop_tx: Mutex::new(None),
        }
    }

    pub fn attach_ad_blocker(&self, ab: Arc<AdBlocker>) {
        *self.ad_blocker.write().unwrap_or_else(|e| e.into_inner()) = Some(ab);
    }

    pub fn set_upstreams(&self, servers: &[Ipv4Addr]) {
        let hs = *self.hotspot_ip.read().unwrap_or_else(|e| e.into_inner());
        let mut clean = Vec::new();
        for &ip in servers {
            if !ip.is_loopback() && !ip.is_unspecified() && Some(ip) != hs && !clean.contains(&ip) {
                clean.push(ip);
            }
        }
        let g = Ipv4Addr::new(8, 8, 8, 8);
        let c = Ipv4Addr::new(1, 1, 1, 1);
        if !clean.contains(&g) {
            clean.push(g);
        }
        if !clean.contains(&c) {
            clean.push(c);
        }
        *self.upstreams.write().unwrap_or_else(|e| e.into_inner()) = clean;
    }

    pub fn set_dhcp_upstreams(&self, servers: &[Ipv4Addr]) {
        let hs = *self.hotspot_ip.read().unwrap_or_else(|e| e.into_inner());
        let mut clean = Vec::new();
        for &ip in servers {
            if !ip.is_loopback() && !ip.is_unspecified() && Some(ip) != hs && !clean.contains(&ip) {
                clean.push(ip);
            }
        }
        *self.dhcp_upstreams.write().unwrap_or_else(|e| e.into_inner()) = clean;
    }

    pub fn is_doh_fail_open(&self) -> bool {
        self.fail_open_until
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    pub fn set_encrypt_all_dns(&self, enabled: bool) {
        self.encrypt_all_dns.store(enabled, Ordering::Relaxed);
    }

    pub fn set_auto_detect_poisoning(&self, enabled: bool) {
        self.auto_detect_poisoning.store(enabled, Ordering::Relaxed);
    }

    pub fn set_strip_quic_https(&self, enabled: bool) {
        self.strip_quic_https.store(enabled, Ordering::Relaxed);
    }

    pub fn set_block_icloud_relay(&self, enabled: bool) {
        self.block_icloud_relay.store(enabled, Ordering::Relaxed);
    }

    pub fn set_split_suffixes(&self, suffixes: &[String]) {
        let clean: Vec<String> = suffixes
            .iter()
            .map(|s| s.trim().trim_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        *self.split_suffixes.write().unwrap_or_else(|e| e.into_inner()) = clean;
    }

    fn matches_split_suffix(&self, qname: &str) -> bool {
        let guard = self.split_suffixes.read().unwrap_or_else(|e| e.into_inner());
        guard.iter().any(|sfx| {
            qname == sfx.as_str()
                || (qname.len() > sfx.len()
                    && qname.as_bytes()[qname.len() - sfx.len() - 1] == b'.'
                    && qname.ends_with(sfx.as_str()))
        })
    }

    pub fn set_synthetic_ipv4(&self, ip: Ipv4Addr) {
        *self.synthetic_ipv4.write().unwrap_or_else(|e| e.into_inner()) = ip;
        self.clear_cache();
    }

    pub fn set_hotspot_ip(&self, ip: Option<Ipv4Addr>) {
        *self.hotspot_ip.write().unwrap_or_else(|e| e.into_inner()) = ip;
        *self.hotspot_subnet.write().unwrap_or_else(|e| e.into_inner()) =
            ip.map(|addr| crate::sni_proxy::IpSubnet {
                addr,
                prefix_len: 24,
            });
    }

    pub fn set_hotspot_subnet(&self, subnet: Option<crate::sni_proxy::IpSubnet>) {
        *self.hotspot_ip.write().unwrap_or_else(|e| e.into_inner()) = subnet.map(|s| s.addr);
        *self.hotspot_subnet.write().unwrap_or_else(|e| e.into_inner()) = subnet;
    }

    fn is_source_allowed(&self, peer: IpAddr) -> bool {
        if peer.is_loopback() {
            return true;
        }
        if let (IpAddr::V4(p4), Some(sub)) = (
            peer,
            *self.hotspot_subnet.read().unwrap_or_else(|e| e.into_inner()),
        ) {
            return sub.contains(p4);
        }
        false
    }

    pub fn set_bind_ipv6(&self, enabled: bool) {
        self.bind_ipv6_loopback.store(enabled, Ordering::Relaxed);
    }

    pub fn clear_cache(&self) {
        self.cache.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn recent_unmatched_domains(&self, window_secs: u64) -> Vec<RecentDnsEntry> {
        let cutoff = Duration::from_secs(window_secs.max(5));
        let now = Instant::now();
        let guard = self.recent_queries.lock().unwrap_or_else(|e| e.into_inner());
        let mut seen = HashMap::<String, RecentDnsEntry>::new();
        for rec in guard.iter().rev() {
            let age = now.saturating_duration_since(rec.at);
            if age > cutoff || rec.matched || rec.excluded {
                continue;
            }
            seen.entry(rec.domain.clone()).or_insert_with(|| RecentDnsEntry {
                domain: rec.domain.clone(),
                matched: rec.matched,
                excluded: rec.excluded,
                age_secs: age.as_secs(),
            });
        }
        let mut out: Vec<RecentDnsEntry> = seen.into_values().collect();
        out.sort_by_key(|e| e.age_secs);
        out
    }

    pub async fn start(self: &Arc<Self>) -> std::io::Result<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }

        let (stop_tx, stop_rx) = watch::channel(false);
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);

        let mut loopback_synth = *self.synthetic_ipv4.read().unwrap_or_else(|e| e.into_inner());
        let hs_ip_opt = *self.hotspot_ip.read().unwrap_or_else(|e| e.into_inner());
        let mut hs_udp_opt = None;
        let mut hs_tcp_opt = None;

        // Bind Hotspot :53 BEFORE spawning loopback listeners so if Windows ICS (SharedAccess)
        // already owns 192.168.137.1:53 and forwards phone queries to 127.0.0.1:53, we hand out
        // the Hotspot IP instead of 127.0.0.1!
        if let Some(hip) = hs_ip_opt {
            let hs_addr = SocketAddr::new(IpAddr::V4(hip), self.port);
            match bind_udp_no_connreset(hs_addr) {
                Ok(udp_hs) => {
                    hs_udp_opt = Some((udp_hs, hip));
                    log_line(format!("Hotspot DNS aktif: {}", hs_addr));
                }
                Err(e) => {
                    loopback_synth = hip;
                    log_line(format!(
                        "Hotspot DNS :{} ICS tarafından kullanılıyor (yönlendirme IP={}): {}",
                        self.port, hip, e
                    ));
                }
            }
            if let Ok(tcp_hs) = TcpListener::bind(hs_addr).await {
                hs_tcp_opt = Some((tcp_hs, hip));
            }
        }

        let v4_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.port);
        let udp_v4 = match bind_udp_no_connreset(v4_addr) {
            Ok(s) => Arc::new(s),
            Err(e) => {
                self.running.store(false, Ordering::SeqCst);
                return Err(e);
            }
        };

        let me = Arc::clone(self);
        let rx = stop_rx.clone();
        tokio::spawn(async move {
            me.udp_loop(udp_v4, loopback_synth, false, rx).await;
        });

        match TcpListener::bind(v4_addr).await {
            Ok(tcp_v4) => {
                let me = Arc::clone(self);
                let rx = stop_rx.clone();
                tokio::spawn(async move {
                    me.tcp_loop(tcp_v4, loopback_synth, false, rx).await;
                });
            }
            Err(e) => {
                log_line(format!("DNS TCP :{} atlandı: {}", self.port, e));
            }
        }

        if let Some((udp_hs, hip)) = hs_udp_opt {
            let me = Arc::clone(self);
            let rx = stop_rx.clone();
            tokio::spawn(async move {
                me.udp_loop(Arc::new(udp_hs), hip, true, rx).await;
            });
        }
        if let Some((tcp_hs, hip)) = hs_tcp_opt {
            let me = Arc::clone(self);
            let rx = stop_rx.clone();
            tokio::spawn(async move {
                me.tcp_loop(tcp_hs, hip, true, rx).await;
            });
        }

        // Optional IPv6 loopback listener [::1]:<port>
        if self.bind_ipv6_loopback.load(Ordering::Relaxed) {
            let v6_addr = SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), self.port);
            match bind_udp_no_connreset(v6_addr) {
                Ok(udp_v6) => {
                    let me = Arc::clone(self);
                    let rx = stop_rx.clone();
                    tokio::spawn(async move {
                        me.udp_loop(Arc::new(udp_v6), loopback_synth, false, rx).await;
                    });
                    log_line(format!("Yerel DNS IPv6 aktif: [::1]:{}", self.port));
                }
                Err(e) => {
                    log_line(format!("UYARI: Yerel DNS IPv6 [::1]:{} bağlanamadı: {}", self.port, e));
                }
            }
            if let Ok(tcp_v6) = TcpListener::bind(v6_addr).await {
                let me = Arc::clone(self);
                let rx = stop_rx.clone();
                tokio::spawn(async move {
                    me.tcp_loop(tcp_v6, loopback_synth, false, rx).await;
                });
            }
        }

        let mode_label = if self.encrypt_all_dns.load(Ordering::Relaxed) {
            "Şifreli DoH"
        } else {
            "Standart UDP"
        };
        log_line(format!(
            "Yerel DNS başladı: 127.0.0.1:{} (yönlendirme={}, mod={})",
            self.port, loopback_synth, mode_label
        ));
        Ok(())
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(tx) = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(true);
        }
    }

    async fn udp_loop(
        self: Arc<Self>,
        sock: Arc<UdpSocket>,
        synth_ip: Ipv4Addr,
        is_hotspot: bool,
        mut stop_rx: watch::Receiver<bool>,
    ) {
        let mut buf = vec![0u8; 4096];
        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() {
                        break;
                    }
                }
                res = sock.recv_from(&mut buf) => {
                    match res {
                        Ok((len, peer)) if len >= 12 => {
                            if !self.is_source_allowed(peer.ip()) {
                                continue;
                            }
                            let Ok(permit) = Arc::clone(&self.udp_sem).try_acquire_owned() else {
                                continue;
                            };
                            let query = buf[..len].to_vec();
                            let hs_context = is_hotspot || !synth_ip.is_loopback();
                            let max_udp = extract_edns_udp_size(&query);
                            let me = Arc::clone(&self);
                            let s = Arc::clone(&sock);
                            tokio::spawn(async move {
                                let _p = permit;
                                if let Some(resp) = me.process_query_ex(&query, synth_ip, hs_context).await {
                                    if resp.len() >= 12 {
                                        let final_resp = truncate_udp_response(&query, resp, max_udp);
                                        let _ = s.send_to(&final_resp, peer).await;
                                    }
                                }
                            });
                        }
                        Ok(_) => {}
                        Err(_) => {
                            if !self.running.load(Ordering::Relaxed) {
                                break;
                            }
                            tokio::time::sleep(Duration::from_millis(10)).await;
                        }
                    }
                }
            }
        }
    }

    async fn tcp_loop(
        self: Arc<Self>,
        listener: TcpListener,
        synth_ip: Ipv4Addr,
        is_hotspot: bool,
        mut stop_rx: watch::Receiver<bool>,
    ) {
        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() {
                        break;
                    }
                }
                res = listener.accept() => {
                    match res {
                        Ok((stream, peer)) => {
                            if !self.is_source_allowed(peer.ip()) {
                                continue;
                            }
                            let Ok(permit) = Arc::clone(&self.tcp_sem).try_acquire_owned() else {
                                continue;
                            };
                            let hs_context = is_hotspot || !synth_ip.is_loopback();
                            let me = Arc::clone(&self);
                            tokio::spawn(async move {
                                let _p = permit;
                                me.handle_tcp_client(stream, synth_ip, hs_context).await;
                            });
                        }
                        Err(_) => {
                            if !self.running.load(Ordering::Relaxed) {
                                break;
                            }
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    }
                }
            }
        }
    }

    /// Persistent TCP DNS handler (RFC 7766, up to 32 queries per connection, 5s idle timeout).
    async fn handle_tcp_client(
        self: Arc<Self>,
        mut stream: TcpStream,
        synth_ip: Ipv4Addr,
        is_hotspot: bool,
    ) {
        for _ in 0..32 {
            let mut len_buf = [0u8; 2];
            let read_len = tokio::time::timeout(
                Duration::from_secs(5),
                stream.read_exact(&mut len_buf),
            )
            .await;
            if !matches!(read_len, Ok(Ok(_))) {
                break;
            }
            let qlen = u16::from_be_bytes(len_buf) as usize;
            if !(12..=4096).contains(&qlen) {
                break;
            }
            let mut query = vec![0u8; qlen];
            if !matches!(
                tokio::time::timeout(Duration::from_secs(4), stream.read_exact(&mut query)).await,
                Ok(Ok(_))
            ) {
                break;
            }

            if let Some(resp) = self.process_query_ex(&query, synth_ip, is_hotspot).await {
                if resp.len() >= 12 && resp.len() <= u16::MAX as usize {
                    let out_len = (resp.len() as u16).to_be_bytes();
                    let write_res = tokio::time::timeout(Duration::from_secs(4), async {
                        stream.write_all(&out_len).await?;
                        stream.write_all(&resp).await?;
                        stream.flush().await
                    })
                    .await;
                    if !matches!(write_res, Ok(Ok(()))) {
                        break;
                    }
                }
            }
        }
    }

    pub async fn process_query(&self, query: &[u8], synthetic_ipv4: Ipv4Addr) -> Option<Vec<u8>> {
        self.process_query_ex(query, synthetic_ipv4, false).await
    }

    pub async fn process_query_ex(
        &self,
        query: &[u8],
        synthetic_ipv4: Ipv4Addr,
        is_hotspot: bool,
    ) -> Option<Vec<u8>> {
        if query.len() < 12 || (query[2] & 0x80) != 0 {
            // Drop malformed short packets and DNS responses (QR=1) to prevent reflection loops.
            return None;
        }
        let Some((qname, qtype, qclass, q_end)) = try_parse_question(query) else {
            // Never leak unparsed/malformed queries to plaintext ISP DNS!
            return Some(build_rcode_response(query, 1));
        };

        // Firefox DoH canary -> NXDOMAIN so Firefox uses Sieve DNS cleanly
        if qname == FIREFOX_DOH_CANARY {
            return Some(build_nxdomain_response(query, q_end));
        }

        let excluded = self.shield.is_excluded(&qname);
        // Protect UDP voice/STUN/TURN (e.g. *.discord.media) from being redirected to 127.0.0.1!
        let udp_pass = is_udp_passthrough(&qname);

        // Built-in Ad Blocker (NEVER blocks excluded anti-cheat, game, bank, or gov domains!)
        if !excluded && !udp_pass {
            if let Some(ab) = self
                .ad_blocker
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
            {
                if ab.check_and_count(&qname) {
                    return Some(build_nxdomain_response(query, q_end));
                }
            }
        }

        // Apple iCloud Private Relay canary on Hotspot -> NXDOMAIN so iOS/iPadOS stays inside Hotspot protection
        if is_hotspot
            && self.block_icloud_relay.load(Ordering::Relaxed)
            && ICLOUD_RELAY_CANARIES.contains(&qname.as_str())
        {
            return Some(build_nxdomain_response(query, q_end));
        }

        // Split-horizon intranet suffixes NEVER fall back to public DNS (8.8.8.8/1.1.1.1).
        if self.matches_split_suffix(&qname) {
            return Some(
                self.forward_dhcp_upstream_only(query)
                    .await
                    .unwrap_or_else(|| build_rcode_response(query, 2)),
            );
        }

        // GSBWIFI/OS captive portal probes always resolve via interface DHCP DNS
        if is_captive_portal_domain(&qname) {
            return self.forward_dhcp_upstream(query).await;
        }

        // Anti-cheat & game domains (when protected by ExclusionShield): pass straight through to
        // the interface's original DHCP DNS without synthetic IP, QUIC stripping, or DoH rerouting,
        // falling back to DoH only if DHCP upstream is unreachable.
        if excluded && is_anticheat_domain(&qname) {
            if qtype == 1 || qtype == 28 {
                self.record_recent(&qname, false, true);
            }
            if let Some(resp) = self.forward_dhcp_upstream_only(query).await {
                return Some(resp);
            }
            if self.encrypt_all_dns.load(Ordering::Relaxed) {
                if let Some(r) = self.doh.exchange_raw(query, None).await {
                    return Some(r);
                }
            }
            return self.forward_upstream(query).await;
        }

        let matched = !excluded && !udp_pass && qclass == 1 && self.matcher.is_matched(&qname);

        if qtype == 1 || qtype == 28 {
            self.record_recent(&qname, matched, excluded || udp_pass);
        }

        if matched {
            if qtype == 1 {
                return Some(build_synthetic_a_response(query, q_end, synthetic_ipv4, 10));
            }
            if qtype == 28 || qtype == 65 || qtype == 64 {
                return Some(build_empty_noerror_response(query, q_end));
            }
        }

        // Suppress HTTPS(65)/SVCB(64) for non-excluded hosts when QUIC stripping is enabled so browsers avoid slow blocked UDP/443 QUIC
        if !excluded
            && !udp_pass
            && self.strip_quic_https.load(Ordering::Relaxed)
            && qclass == 1
            && (qtype == 65 || qtype == 64)
        {
            return Some(build_empty_noerror_response(query, q_end));
        }

        let has_opt = u16::from_be_bytes([query[10], query[11]]) > 0;
        let cd_bit = (query[3] & 0x10) != 0;
        let do_bit = has_edns_do_bit(query);
        let cache_key = (qclass == 1).then(|| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                qname, qtype, qclass, has_opt as u8, cd_bit as u8, do_bit as u8
            )
        });

        if self.encrypt_all_dns.load(Ordering::Relaxed) {
            // During captive-portal / outage cooldown, bypass dead DoH briefly while still checking poisoning.
            if self.is_doh_fail_open() {
                let fb = self.forward_dhcp_upstream(query).await?;
                if self.auto_detect_poisoning.load(Ordering::Relaxed)
                    && !excluded
                    && !udp_pass
                    && qclass == 1
                    && qtype == 1
                    && looks_poisoned(&fb)
                {
                    return Some(build_rcode_response(query, 2));
                }
                return Some(fb);
            }
            if let Some(r) = self.doh.exchange_raw(query, cache_key.as_deref()).await {
                self.doh_fail_streak.store(0, Ordering::Relaxed);
                let mut fo = self.fail_open_until.write().unwrap_or_else(|e| e.into_inner());
                if fo.take().is_some() {
                    log_line("DoH tekrar erişilebilir; şifreli DNS moduna dönüldü.");
                }
                return Some(r);
            }
            let streak = self.doh_fail_streak.fetch_add(1, Ordering::Relaxed) + 1;
            if streak >= 3 {
                self.doh_fail_streak.store(0, Ordering::Relaxed);
                *self.fail_open_until.write().unwrap_or_else(|e| e.into_inner()) =
                    Some(Instant::now() + Duration::from_secs(25));
                log_line("DoH erişilemiyor (Captive Portal / ağ kesintisi olabilir) -> 25 sn yerel DHCP DNS'e geçildi.");
            }
            let fb = self.forward_dhcp_upstream(query).await?;
            if self.auto_detect_poisoning.load(Ordering::Relaxed)
                && !excluded
                && !udp_pass
                && qclass == 1
                && qtype == 1
                && looks_poisoned(&fb)
            {
                return Some(build_rcode_response(query, 2));
            }
            return Some(fb);
        }

        if let Some(ref key) = cache_key {
            if let Some(cached) = self.get_cached(key, query, q_end) {
                return Some(cached);
            }
        }

        let udp_resp = self.forward_upstream(query).await?;
        if self.auto_detect_poisoning.load(Ordering::Relaxed)
            && !excluded
            && !udp_pass
            && qclass == 1
            && qtype == 1
            && looks_poisoned(&udp_resp)
        {
            let doh_ips = self.doh.resolve_a(&qname, false).await;
            if !doh_ips.is_empty() {
                self.matcher.add_session_domain(&qname);
                log_line(format!(
                    "DNS zehirlenmesi algılandı -> otomatik korumaya alındı: {}",
                    crate::sni_proxy::sanitize_log_host(&qname)
                ));
                return Some(build_synthetic_a_response(query, q_end, synthetic_ipv4, 10));
            }
        }

        if let Some(key) = cache_key {
            if udp_resp.len() >= 12 && (udp_resp[3] & 0x0F) == 0 {
                self.put_cached(key, &udp_resp, 60);
            }
        }
        Some(udp_resp)
    }

    fn record_recent(&self, domain: &str, matched: bool, excluded: bool) {
        // Strictly sanitize recorded DNS labels so unsafe characters can never enter UI/diagnostics
        if domain.is_empty()
            || domain.len() > 253
            || !domain
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        {
            return;
        }
        let mut guard = self.recent_queries.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        while let Some(front) = guard.front() {
            if now.saturating_duration_since(front.at) > RECENT_QUERY_WINDOW
                || guard.len() >= MAX_RECENT_QUERIES
            {
                guard.pop_front();
            } else {
                break;
            }
        }
        guard.push_back(RecentRecord {
            domain: domain.to_string(),
            matched,
            excluded,
            at: now,
        });
    }

    async fn forward_dhcp_upstream_only(&self, query: &[u8]) -> Option<Vec<u8>> {
        if query.len() < 12 {
            return None;
        }
        let txid = [query[0], query[1]];
        let servers = self
            .dhcp_upstreams
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for server in servers {
            let target = SocketAddr::new(IpAddr::V4(server), 53);
            let sock = match UdpSocket::bind("0.0.0.0:0").await {
                Ok(s) => s,
                Err(_) => continue,
            };
            if sock.send_to(query, target).await.is_err() {
                continue;
            }
            if let Some(resp) = recv_matching_dns_reply(&sock, target, txid, Duration::from_millis(800)).await {
                return Some(resp);
            }
        }
        None
    }

    async fn forward_dhcp_upstream(&self, query: &[u8]) -> Option<Vec<u8>> {
        if let Some(resp) = self.forward_dhcp_upstream_only(query).await {
            return Some(resp);
        }
        self.forward_upstream(query).await
    }

    async fn forward_upstream(&self, query: &[u8]) -> Option<Vec<u8>> {
        if query.len() < 12 {
            return None;
        }
        let txid = [query[0], query[1]];
        let servers = self
            .upstreams
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for server in servers {
            let target = SocketAddr::new(IpAddr::V4(server), 53);
            let sock = match UdpSocket::bind("0.0.0.0:0").await {
                Ok(s) => s,
                Err(_) => continue,
            };
            if sock.send_to(query, target).await.is_err() {
                continue;
            }
            if let Some(resp) = recv_matching_dns_reply(&sock, target, txid, Duration::from_millis(1800)).await {
                return Some(resp);
            }
        }
        None
    }

    fn get_cached(&self, key: &str, query: &[u8], q_end: usize) -> Option<Vec<u8>> {
        let guard = self.cache.read().unwrap_or_else(|e| e.into_inner());
        let entry = guard.get(key)?;
        if Instant::now() >= entry.expires_at {
            return None;
        }
        let mut copy = entry.response.clone();
        if copy.len() >= 2 && query.len() >= 2 {
            copy[0] = query[0];
            copy[1] = query[1];
        }
        // Preserve client DNS 0x20 question casing if wire lengths match.
        if q_end > 12 && q_end <= copy.len() && q_end <= query.len() {
            copy[12..q_end].copy_from_slice(&query[12..q_end]);
        }
        Some(copy)
    }

    fn put_cached(&self, key: String, resp: &[u8], ttl_secs: u64) {
        let mut guard = self.cache.write().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_CACHE_ENTRIES {
            guard.clear();
        }
        guard.insert(
            key,
            DnsCacheEntry {
                response: resp.to_vec(),
                expires_at: Instant::now() + Duration::from_secs(ttl_secs),
            },
        );
    }
}

fn looks_poisoned(resp: &[u8]) -> bool {
    if resp.len() < 12 || (resp[3] & 0x0F) != 0 {
        return false;
    }
    let ips = parse_a_records_unfiltered(resp);
    ips.iter()
        .any(|ip| *ip == Ipv4Addr::UNSPECIFIED || ip.is_loopback())
}

async fn recv_matching_dns_reply(
    sock: &UdpSocket,
    target: SocketAddr,
    txid: [u8; 2],
    budget: Duration,
) -> Option<Vec<u8>> {
    let deadline = Instant::now() + budget;
    let mut buf = [0u8; 4096];
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return None;
        }
        let Ok(Ok((n, from))) = tokio::time::timeout(rem, sock.recv_from(&mut buf)).await else {
            return None;
        };
        if n >= 12 && from == target && buf[0..2] == txid && (buf[2] & 0x80) != 0 {
            return Some(buf[..n].to_vec());
        }
    }
}

fn find_edns_opt_offset(packet: &[u8]) -> Option<usize> {
    if packet.len() < 12 {
        return None;
    }
    let qd = u16::from_be_bytes([packet[4], packet[5]]) as usize;
    let an = u16::from_be_bytes([packet[6], packet[7]]) as usize;
    let ns = u16::from_be_bytes([packet[8], packet[9]]) as usize;
    let ar = u16::from_be_bytes([packet[10], packet[11]]) as usize;
    if ar == 0 {
        return None;
    }
    let mut pos = 12usize;
    for _ in 0..qd {
        if !crate::doh::skip_dns_name(packet, &mut pos) || pos + 4 > packet.len() {
            return None;
        }
        pos += 4;
    }
    for _ in 0..(an + ns) {
        if !crate::doh::skip_dns_name(packet, &mut pos) || pos + 10 > packet.len() {
            return None;
        }
        let rdlen = u16::from_be_bytes([packet[pos + 8], packet[pos + 9]]) as usize;
        pos += 10 + rdlen;
        if pos > packet.len() {
            return None;
        }
    }
    for _ in 0..ar {
        let start = pos;
        if !crate::doh::skip_dns_name(packet, &mut pos) || pos + 10 > packet.len() {
            return None;
        }
        let rtype = u16::from_be_bytes([packet[pos], packet[pos + 1]]);
        if rtype == 41 {
            return Some(pos);
        }
        let rdlen = u16::from_be_bytes([packet[pos + 8], packet[pos + 9]]) as usize;
        pos += 10 + rdlen;
        if pos > packet.len() || start == pos {
            return None;
        }
    }
    None
}

fn extract_edns_udp_size(query: &[u8]) -> usize {
    find_edns_opt_offset(query)
        .map(|pos| u16::from_be_bytes([query[pos + 2], query[pos + 3]]) as usize)
        .unwrap_or(512)
        .clamp(512, 4096)
}

fn has_edns_do_bit(query: &[u8]) -> bool {
    find_edns_opt_offset(query)
        .map(|pos| (query[pos + 6] & 0x80) != 0)
        .unwrap_or(false)
}

fn truncate_udp_response(query: &[u8], resp: Vec<u8>, max_udp: usize) -> Vec<u8> {
    if resp.len() <= max_udp {
        return resp;
    }
    let mut out = if let Some((_, _, _, q_end)) = try_parse_question(query) {
        let mut t = Vec::with_capacity(q_end);
        t.extend_from_slice(&query[..q_end]);
        t
    } else if resp.len() >= 12 {
        resp[..12].to_vec()
    } else {
        return resp;
    };
    if out.len() >= 12 {
        out[0] = query[0];
        out[1] = query[1];
        out[2] = 0x83; // QR=1, TC=1, RD=1
        out[3] = 0x80; // RA=1, NOERROR
        out[6..12].fill(0);
        if let Some((_, _, _, _)) = try_parse_question(query) {
            out[4] = 0;
            out[5] = 1;
        } else {
            out[4] = 0;
            out[5] = 0;
        }
    }
    out
}

fn build_rcode_response(query: &[u8], rcode: u8) -> Vec<u8> {
    let mut resp = vec![0u8; 12];
    resp[0] = query[0];
    resp[1] = query[1];
    resp[2] = 0x81; // QR=1, RD=1
    resp[3] = 0x80 | (rcode & 0x0F);
    resp
}

pub fn build_synthetic_a_response(
    query: &[u8],
    question_end: usize,
    target_ip: Ipv4Addr,
    ttl_seconds: u32,
) -> Vec<u8> {
    let q_len = question_end - 12;
    let mut resp = Vec::with_capacity(12 + q_len + 16);
    resp.push(query[0]);
    resp.push(query[1]);
    resp.extend_from_slice(&[0x81, 0x80]);
    resp.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]);
    resp.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    resp.extend_from_slice(&query[12..question_end]);
    resp.extend_from_slice(&[0xC0, 0x0C]);
    resp.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]);
    resp.extend_from_slice(&ttl_seconds.to_be_bytes());
    resp.extend_from_slice(&[0x00, 0x04]);
    resp.extend_from_slice(&target_ip.octets());
    resp
}

pub fn build_empty_noerror_response(query: &[u8], question_end: usize) -> Vec<u8> {
    let q_len = question_end - 12;
    let mut resp = Vec::with_capacity(12 + q_len);
    resp.push(query[0]);
    resp.push(query[1]);
    resp.extend_from_slice(&[0x81, 0x80]);
    resp.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]);
    resp.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    resp.extend_from_slice(&query[12..question_end]);
    resp
}

pub fn build_nxdomain_response(query: &[u8], question_end: usize) -> Vec<u8> {
    let q_len = question_end - 12;
    let mut resp = Vec::with_capacity(12 + q_len);
    resp.push(query[0]);
    resp.push(query[1]);
    resp.extend_from_slice(&[0x81, 0x83]);
    resp.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]);
    resp.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    resp.extend_from_slice(&query[12..question_end]);
    resp
}

pub fn try_parse_question(packet: &[u8]) -> Option<(String, u16, u16, usize)> {
    if packet.len() < 17 {
        return None;
    }
    let qd_count = u16::from_be_bytes([packet[4], packet[5]]);
    if qd_count < 1 {
        return None;
    }

    let mut name = String::new();
    let mut pos = 12usize;
    let mut labels = 0usize;
    while pos < packet.len() {
        let len = packet[pos];
        pos += 1;
        if len == 0 {
            break;
        }
        if (len & 0xC0) != 0 {
            return None;
        }
        if pos + len as usize > packet.len() {
            return None;
        }
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(&String::from_utf8_lossy(&packet[pos..pos + len as usize]).to_ascii_lowercase());
        pos += len as usize;
        labels += 1;
        if labels > 64 {
            return None;
        }
    }
    if pos + 4 > packet.len() {
        return None;
    }
    if name.is_empty() {
        // Valid DNS root query (".")
        name.push('.');
    }
    let qtype = u16::from_be_bytes([packet[pos], packet[pos + 1]]);
    let qclass = u16::from_be_bytes([packet[pos + 2], packet[pos + 3]]);
    Some((name, qtype, qclass, pos + 4))
}

#[cfg(windows)]
pub(crate) fn bind_udp_no_connreset(addr: SocketAddr) -> std::io::Result<UdpSocket> {
    use std::os::windows::io::AsRawSocket;
    use windows::Win32::Networking::WinSock::{WSAIoctl, SIO_UDP_CONNRESET, SOCKET};

    let domain = if addr.is_ipv6() {
        Domain::IPV6
    } else {
        Domain::IPV4
    };
    let sock = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
    if addr.is_ipv6() {
        let _ = sock.set_only_v6(true);
    }

    unsafe {
        let raw = SOCKET(sock.as_raw_socket() as usize);
        let mut disable: u32 = 0;
        let mut bytes_returned: u32 = 0;
        let _ = WSAIoctl(
            raw,
            SIO_UDP_CONNRESET,
            Some(&mut disable as *mut u32 as *mut core::ffi::c_void),
            std::mem::size_of::<u32>() as u32,
            None,
            0,
            &mut bytes_returned,
            None,
            None,
        );
    }

    sock.bind(&addr.into())?;
    sock.set_nonblocking(true)?;
    UdpSocket::from_std(sock.into())
}

#[cfg(not(windows))]
pub(crate) fn bind_udp_no_connreset(addr: SocketAddr) -> std::io::Result<UdpSocket> {
    let domain = if addr.is_ipv6() {
        Domain::IPV6
    } else {
        Domain::IPV4
    };
    let sock = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
    sock.bind(&addr.into())?;
    sock.set_nonblocking(true)?;
    UdpSocket::from_std(sock.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doh::build_dns_query;

    #[tokio::test]
    async fn dns_rules_wildcard_canary_udp_passthrough_and_shield() {
        let matcher = Arc::new(DomainMatcher::new());
        matcher.update(["gofile.io", "turkiye.gov.tr", "discord.media"]);
        let shield = Arc::new(ExclusionShield::default());
        let doh = Arc::new(DohClient::default());
        let srv = LocalDnsServer::new(matcher, shield, doh, 0);
        srv.set_encrypt_all_dns(false);

        // Matched wildcard returns synthetic IP
        let q = build_dns_query("store99.gofile.io", 1);
        let r = srv.process_query(&q, Ipv4Addr::new(192, 168, 137, 1)).await.unwrap();
        assert_eq!(parse_a_records_unfiltered(&r), vec![Ipv4Addr::new(192, 168, 137, 1)]);

        // AAAA / HTTPS(65) / SVCB(64) suppressed with empty NOERROR
        for qt in [28u16, 65, 64] {
            let q = build_dns_query("gofile.io", qt);
            let r = srv.process_query(&q, Ipv4Addr::LOCALHOST).await.unwrap();
            assert_eq!(r[3] & 0x0F, 0);
            assert_eq!(u16::from_be_bytes([r[6], r[7]]), 0);
        }

        // Firefox DoH canary returns NXDOMAIN
        let canary = build_dns_query(FIREFOX_DOH_CANARY, 1);
        let cr = srv.process_query(&canary, Ipv4Addr::LOCALHOST).await.unwrap();
        assert_eq!(cr[3] & 0x0F, 3);

        // UDP passthrough check (discord.media NEVER matches synthetic DNS)
        assert!(is_udp_passthrough("voice1.discord.media"));
        assert!(srv.shield.is_excluded("turkiye.gov.tr"));

        // iCloud Private Relay canary returns NXDOMAIN on Hotspot listener only
        srv.set_block_icloud_relay(true);
        let icloud_q = build_dns_query("mask.icloud.com", 1);
        let ic_hs = srv
            .process_query_ex(&icloud_q, Ipv4Addr::new(192, 168, 137, 1), true)
            .await
            .unwrap();
        assert_eq!(ic_hs[3] & 0x0F, 3);

        // Split-DNS & captive portal domain check
        srv.set_split_suffixes(&["corp".into(), "nas".into()]);
        assert!(srv.matches_split_suffix("git.corp"));
        assert!(is_captive_portal_domain("wifi.gsb.gov.tr"));
        assert!(is_captive_portal_domain("captive.gsb.gov.tr"));
        assert!(is_captive_portal_domain("www.msftconnecttest.com"));

        // DHCP upstream & DoH fail-open defaults
        srv.set_dhcp_upstreams(&[Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::LOCALHOST]);
        assert_eq!(
            *srv.dhcp_upstreams.read().unwrap(),
            vec![Ipv4Addr::new(10, 0, 0, 1)]
        );
        assert!(!srv.is_doh_fail_open());
    }
}
