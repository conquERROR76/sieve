use crate::state::AndroidEngine;
use sieve_core::config::{FallbackRelayConfig, IspPreset, RelayRoutingMode};
use sieve_core::connect_proxy::relay_via_fallback;
use sieve_core::diagnostics::query_udp_dns_single_ip;
use sieve_core::doh::{
    is_public_routable_ipv4, is_public_routable_ipv6, parse_a_records_unfiltered,
    parse_aaaa_records_unfiltered, skip_dns_name,
};
use sieve_core::log_bus::log_line;
use sieve_core::matcher::is_captive_portal_domain;
use sieve_core::net_protect::bind_protected_udp;
use sieve_core::sni_proxy::{
    connect_happy_eyeballs, connect_with_timeout, find_header_end, force_http_connection_close,
    http_request_needs_streaming, is_isp_http_block_response, sanitize_log_host,
    send_client_hello, send_http_with_strategy, try_extract_http_host,
};
use sieve_core::strategies::HTTP_STRATEGIES;
use sieve_core::tls_parser::{is_hello_retry_request, parse_client_hello_sni, wrap_tls_record};
use sieve_core::upstream_tunnel::{relay_udp_via_socks5, relay_udp_via_vless};
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};

const MTU: usize = 1500;
const MAX_IPV4_UDP_PAYLOAD: usize = MTU - 20 - 8; // 1472 bytes
const MAX_IPV6_UDP_PAYLOAD: usize = MTU - 40 - 8; // 1452 bytes
const MAX_TLS_HELLO_BYTES: usize = 65536;
const SMART_DIRECT_TIMEOUT: Duration = Duration::from_millis(1500);
#[cfg(unix)]
const TCP_BUF_SIZE: usize = 65536;
#[cfg(unix)]
const MAX_TCP_CONNS: usize = 256;

#[cfg(unix)]
type UdpFlowMap = std::collections::HashMap<(IpAddr, u16), mpsc::Sender<(IpAddr, u16, Vec<u8>)>>;

#[cfg(unix)]
pub struct WakeFd(std::os::unix::io::RawFd);

#[cfg(unix)]
impl WakeFd {
    fn new() -> Result<Self, String> {
        let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        if fd < 0 {
            return Err("eventfd oluşturulamadı".into());
        }
        Ok(Self(fd))
    }

    pub fn wake(&self) {
        let val: u64 = 1;
        unsafe {
            let _ = libc::write(
                self.0,
                &val as *const u64 as *const libc::c_void,
                std::mem::size_of::<u64>(),
            );
        }
    }

    fn drain(&self) {
        let mut buf: u64 = 0;
        loop {
            let n = unsafe {
                libc::read(
                    self.0,
                    &mut buf as *mut u64 as *mut libc::c_void,
                    std::mem::size_of::<u64>(),
                )
            };
            if n <= 0 {
                break;
            }
        }
    }

    fn raw(&self) -> std::os::unix::io::RawFd {
        self.0
    }
}

#[cfg(unix)]
impl Drop for WakeFd {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.0);
        }
    }
}

#[cfg(not(unix))]
#[derive(Default)]
pub struct WakeFd;

#[cfg(not(unix))]
impl WakeFd {
    pub fn wake(&self) {}
}

#[cfg(unix)]
mod unix_tun {
    use super::*;
    use crate::state::WakeCallback;
    use smoltcp::iface::{Config as IfaceConfig, Interface, SocketHandle, SocketSet};
    use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
    use smoltcp::socket::tcp::{
        Socket as TcpSocket, SocketBuffer as TcpSocketBuffer, State as TcpState,
    };
    use smoltcp::time::Instant as SmolInstant;
    use smoltcp::wire::{HardwareAddress, IpAddress, IpCidr, IpEndpoint, Ipv4Address, Ipv6Address};
    use std::collections::{HashMap, VecDeque};
    use std::os::unix::io::RawFd;
    use tokio::sync::watch;

    struct TunRxToken(Vec<u8>);

    impl RxToken for TunRxToken {
        fn consume<R, F>(self, f: F) -> R
        where
            F: FnOnce(&[u8]) -> R,
        {
            f(&self.0)
        }
    }

    struct TunTxToken<'a> {
        out: &'a mut VecDeque<Vec<u8>>,
    }

    impl<'a> TxToken for TunTxToken<'a> {
        fn consume<R, F>(self, len: usize, f: F) -> R
        where
            F: FnOnce(&mut [u8]) -> R,
        {
            let mut buf = vec![0u8; len];
            let res = f(&mut buf);
            self.out.push_back(buf);
            res
        }
    }

    struct VirtualTunDevice {
        rx_queue: VecDeque<Vec<u8>>,
        tx_queue: VecDeque<Vec<u8>>,
    }

    impl VirtualTunDevice {
        fn new() -> Self {
            Self {
                rx_queue: VecDeque::with_capacity(256),
                tx_queue: VecDeque::with_capacity(256),
            }
        }
    }

    impl Device for VirtualTunDevice {
        type RxToken<'a> = TunRxToken where Self: 'a;
        type TxToken<'a> = TunTxToken<'a> where Self: 'a;

        fn receive(
            &mut self,
            _timestamp: SmolInstant,
        ) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
            let pkt = self.rx_queue.pop_front()?;
            Some((TunRxToken(pkt), TunTxToken { out: &mut self.tx_queue }))
        }

        fn transmit(&mut self, _timestamp: SmolInstant) -> Option<Self::TxToken<'_>> {
            Some(TunTxToken {
                out: &mut self.tx_queue,
            })
        }

        fn capabilities(&self) -> DeviceCapabilities {
            let mut caps = DeviceCapabilities::default();
            caps.medium = Medium::Ip;
            caps.max_transmission_unit = MTU;
            caps
        }
    }

    #[derive(Hash, Eq, PartialEq, Clone, Copy, Debug)]
    struct FlowKey {
        src_ip: IpAddr,
        src_port: u16,
        dst_ip: IpAddr,
        dst_port: u16,
    }

    struct TcpBridge {
        handle: SocketHandle,
        to_upstream: Option<mpsc::Sender<Vec<u8>>>,
        from_upstream: mpsc::Receiver<Vec<u8>>,
        pending_tx: Vec<u8>,
        upstream_closed: bool,
        last_activity: Instant,
    }

    fn to_smol_ip(ip: IpAddr) -> IpAddress {
        match ip {
            IpAddr::V4(v4) => IpAddress::Ipv4(v4),
            IpAddr::V6(v6) => IpAddress::Ipv6(v6),
        }
    }

    /// Starts the dual-stack (IPv4 + IPv6) user-space TUN engine in a dedicated OS thread.
    pub fn start_tun_engine(
        engine: Arc<AndroidEngine>,
        raw_tun_fd: RawFd,
        runtime_handle: tokio::runtime::Handle,
    ) -> Result<(), String> {
        let fd = unsafe { libc::dup(raw_tun_fd) };
        if fd < 0 {
            return Err("TUN fd dup başarısız oldu".into());
        }

        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL, 0);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
            let fd_flags = libc::fcntl(fd, libc::F_GETFD, 0);
            if fd_flags >= 0 {
                libc::fcntl(fd, libc::F_SETFD, fd_flags | libc::FD_CLOEXEC);
            }
        }

        let wake = match WakeFd::new() {
            Ok(w) => Arc::new(w),
            Err(e) => {
                unsafe { libc::close(fd) };
                return Err(e);
            }
        };

        let (stop_tx, stop_rx) = watch::channel(false);
        let my_gen = engine.tun_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let wake_cb_ref = Arc::clone(&wake);
        let wake_cb: WakeCallback = Arc::new(move || wake_cb_ref.wake());

        let eng_thread = Arc::clone(&engine);
        let wake_thread = Arc::clone(&wake);
        let rt_thread = runtime_handle.clone();

        let join_res = std::thread::Builder::new()
            .name("sieve-tun-loop".into())
            .spawn(move || {
                run_tun_loop(eng_thread, fd, wake_thread, stop_rx, rt_thread, my_gen);
                unsafe {
                    libc::close(fd);
                }
            });

        if let Err(e) = join_res {
            unsafe { libc::close(fd) };
            return Err(format!("TUN thread başlatılamadı: {e}"));
        }

        engine.set_tun_handles(Some(stop_tx), Some(wake_cb));
        engine.tx_bytes.store(0, Ordering::Relaxed);
        engine.rx_bytes.store(0, Ordering::Relaxed);
        engine.running.store(true, Ordering::SeqCst);
        engine.sync_hotspot_proxy(&runtime_handle);
        log_line("[ANDROID] Dual-Stack (IPv4+IPv6) TUN motoru başlatılıyor...");
        Ok(())
    }

    fn run_tun_loop(
        engine: Arc<AndroidEngine>,
        tun_fd: RawFd,
        wake: Arc<WakeFd>,
        stop_rx: watch::Receiver<bool>,
        rt: tokio::runtime::Handle,
        my_gen: u64,
    ) {
        let mut device = VirtualTunDevice::new();
        let mut seed_bytes = [0u8; 8];
        let _ = getrandom::getrandom(&mut seed_bytes);
        let mut iface_cfg = IfaceConfig::new(HardwareAddress::Ip);
        iface_cfg.random_seed = u64::from_ne_bytes(seed_bytes);

        let start_time = Instant::now();
        let now_smol = |s: Instant| SmolInstant::from_millis(s.elapsed().as_millis() as i64);

        let mut iface = Interface::new(iface_cfg, &mut device, now_smol(start_time));
        iface.set_any_ip(true);
        iface.update_ip_addrs(|addrs| {
            let _ = addrs.push(IpCidr::new(IpAddress::v4(10, 10, 0, 1), 24));
            let _ = addrs.push(IpCidr::new(
                IpAddress::v6(0xfd00, 0x51e7, 0, 0, 0, 0, 0, 1),
                64,
            ));
        });
        let _ = iface
            .routes_mut()
            .add_default_ipv4_route(Ipv4Address::new(10, 10, 0, 1));
        let _ = iface
            .routes_mut()
            .add_default_ipv6_route(Ipv6Address::new(0xfd00, 0x51e7, 0, 0, 0, 0, 0, 1));

        let mut sockets = SocketSet::new(vec![]);
        let mut bridges: HashMap<FlowKey, TcpBridge> = HashMap::new();
        let mut udp_flows: UdpFlowMap = HashMap::new();
        let mut last_udp_gc = Instant::now();

        let (tun_write_tx, mut tun_write_rx) = mpsc::channel::<Vec<u8>>(512);
        let mut read_buf = vec![0u8; 4096];

        while !*stop_rx.borrow() {
            // 1. Drain pending DNS / UDP response packets -> TUN
            while let Ok(pkt) = tun_write_rx.try_recv() {
                write_tun(tun_fd, &pkt, &engine);
            }

            // 2. Periodically prune closed UDP relay flows so map never saturates
            if last_udp_gc.elapsed() >= Duration::from_secs(1) || udp_flows.len() >= 64 {
                udp_flows.retain(|_, tx| !tx.is_closed());
                last_udp_gc = Instant::now();
            }

            // 3. Read available IPv4 & IPv6 packets from TUN
            let mut read_any = false;
            for _ in 0..64 {
                let n = unsafe {
                    libc::read(
                        tun_fd,
                        read_buf.as_mut_ptr() as *mut libc::c_void,
                        read_buf.len(),
                    )
                };
                if n <= 0 {
                    break;
                }
                read_any = true;
                engine.tx_bytes.fetch_add(n as u64, Ordering::Relaxed);
                let pkt = &read_buf[..n as usize];
                let Some((proto, hdr_len, src_ip, dst_ip)) = parse_ip_packet(pkt) else {
                    continue;
                };

                match proto {
                    // UDP
                    17 if pkt.len() >= hdr_len + 8 => {
                        let src_port = u16::from_be_bytes([pkt[hdr_len], pkt[hdr_len + 1]]);
                        let dst_port = u16::from_be_bytes([pkt[hdr_len + 2], pkt[hdr_len + 3]]);
                        let payload = pkt[hdr_len + 8..].to_vec();

                        if dst_port == 53 {
                            let eng = Arc::clone(&engine);
                            let tx = tun_write_tx.clone();
                            let w = Arc::clone(&wake);
                            let mut srx = stop_rx.clone();
                            rt.spawn(async move {
                                let resp_opt = tokio::select! {
                                    res = handle_dns_query(&eng, &payload, dst_ip.is_ipv6()) => res,
                                    _ = wait_for_stop(&mut srx) => None,
                                };
                                if let Some(resp_dns) = resp_opt {
                                    if let Some(ip_pkt) = build_ip_udp_packet(
                                        dst_ip, dst_port, src_ip, src_port, &resp_dns,
                                    ) {
                                        let _ = tx.try_send(ip_pkt);
                                        w.wake();
                                    }
                                }
                            });
                        } else if dst_port == 443 && engine.current_config().block_quic {
                            // Drop QUIC/HTTP3 UDP:443 -> browsers fall back cleanly to TCP:443
                        } else if is_blocked_self_loop(dst_ip, dst_port)
                            || engine.should_drop_udp_for_tunnel_leak(dst_ip, dst_port)
                        {
                            // Drop loopback/TUN self-loop and prevent public Wi-Fi WebRTC/UDP leaks under HTTP(S)-only BYO tunnel
                        } else {
                            let key = (src_ip, src_port);
                            let tx_opt = udp_flows.get(&key).cloned();
                            if let Some(sender) = tx_opt {
                                if sender.is_closed() {
                                    udp_flows.remove(&key);
                                } else if let Err(mpsc::error::TrySendError::Closed(_)) =
                                    sender.try_send((dst_ip, dst_port, payload))
                                {
                                    udp_flows.remove(&key);
                                }
                            } else if udp_flows.len() < 256 {
                                let (u_tx, u_rx) = mpsc::channel::<(IpAddr, u16, Vec<u8>)>(128);
                                let _ = u_tx.try_send((dst_ip, dst_port, payload));
                                udp_flows.insert(key, u_tx);
                                let tun_tx = tun_write_tx.clone();
                                let w = Arc::clone(&wake);
                                let eng = Arc::clone(&engine);
                                let srx = stop_rx.clone();
                                if let Some(tunnel_url) =
                                    engine.should_tunnel_udp_via_upstream(dst_ip, dst_port)
                                {
                                    rt.spawn(run_udp_tunnel_relay(
                                        eng,
                                        tunnel_url,
                                        src_ip,
                                        src_port,
                                        u_rx,
                                        tun_tx,
                                        w,
                                        srx,
                                    ));
                                } else {
                                    rt.spawn(run_udp_relay(src_ip, src_port, u_rx, tun_tx, w, srx));
                                }
                            }
                        }
                    }
                    // TCP -> smoltcp dual-stack any-IP
                    6 if pkt.len() >= hdr_len + 20 => {
                        let src_port = u16::from_be_bytes([pkt[hdr_len], pkt[hdr_len + 1]]);
                        let dst_port = u16::from_be_bytes([pkt[hdr_len + 2], pkt[hdr_len + 3]]);
                        let flags = pkt[hdr_len + 13];
                        let is_syn = (flags & 0x02) != 0 && (flags & 0x10) == 0;

                        let flow = FlowKey {
                            src_ip,
                            src_port,
                            dst_ip,
                            dst_port,
                        };

                        if is_syn && !bridges.contains_key(&flow) && bridges.len() < MAX_TCP_CONNS {
                            let rx_buf = TcpSocketBuffer::new(vec![0u8; TCP_BUF_SIZE]);
                            let tx_buf = TcpSocketBuffer::new(vec![0u8; TCP_BUF_SIZE]);
                            let mut sock = TcpSocket::new(rx_buf, tx_buf);
                            let local_ep = IpEndpoint::new(to_smol_ip(dst_ip), dst_port);
                            if sock.listen(local_ep).is_ok() {
                                let handle = sockets.add(sock);
                                let (to_up_tx, to_up_rx) = mpsc::channel::<Vec<u8>>(64);
                                let (from_up_tx, from_up_rx) = mpsc::channel::<Vec<u8>>(64);

                                bridges.insert(
                                    flow,
                                    TcpBridge {
                                        handle,
                                        to_upstream: Some(to_up_tx),
                                        from_upstream: from_up_rx,
                                        pending_tx: Vec::new(),
                                        upstream_closed: false,
                                        last_activity: Instant::now(),
                                    },
                                );

                                let eng = Arc::clone(&engine);
                                let w = Arc::clone(&wake);
                                let mut srx = stop_rx.clone();
                                rt.spawn(async move {
                                    tokio::select! {
                                        _ = run_tcp_upstream(
                                            eng,
                                            dst_ip,
                                            dst_port,
                                            to_up_rx,
                                            from_up_tx,
                                            w,
                                        ) => {}
                                        _ = wait_for_stop(&mut srx) => {}
                                    }
                                });

                                // Poll immediately so smoltcp binds this SYN to the exact socket just added
                                device.rx_queue.push_back(pkt.to_vec());
                                iface.poll(now_smol(start_time), &mut device, &mut sockets);
                                continue;
                            }
                        }

                        device.rx_queue.push_back(pkt.to_vec());
                    }
                    _ => {}
                }
            }

            // 4. Poll smoltcp
            let ts = now_smol(start_time);
            iface.poll(ts, &mut device, &mut sockets);

            // 5. Pump data between smoltcp TCP sockets and async upstream tasks (with backpressure!)
            let mut dead_flows = Vec::new();
            let mut aborted_any = false;
            for (&flow, bridge) in bridges.iter_mut() {
                let sock = sockets.get_mut::<TcpSocket>(bridge.handle);

                if sock.can_recv() {
                    if let Some(ref tx) = bridge.to_upstream {
                        if let Ok(permit) = tx.try_reserve() {
                            let mut tmp = Vec::new();
                            let _ = sock.recv(|data| {
                                let take = data.len().min(16384);
                                if take > 0 {
                                    tmp.extend_from_slice(&data[..take]);
                                }
                                (take, ())
                            });
                            if !tmp.is_empty() {
                                bridge.last_activity = Instant::now();
                                permit.send(tmp);
                            }
                        }
                        // Channel full: do NOT call sock.recv -> smoltcp window exerts real TCP backpressure!
                    }
                }

                if matches!(
                    sock.state(),
                    TcpState::CloseWait | TcpState::Closing | TcpState::Closed
                ) {
                    bridge.to_upstream = None;
                }

                if bridge.pending_tx.is_empty() {
                    match bridge.from_upstream.try_recv() {
                        Ok(chunk) => {
                            bridge.pending_tx = chunk;
                            bridge.last_activity = Instant::now();
                        }
                        Err(mpsc::error::TryRecvError::Disconnected) => {
                            bridge.upstream_closed = true;
                        }
                        Err(mpsc::error::TryRecvError::Empty) => {}
                    }
                }

                if !bridge.pending_tx.is_empty() && sock.can_send() {
                    if let Ok(sent) = sock.send_slice(&bridge.pending_tx) {
                        if sent > 0 {
                            bridge.pending_tx.drain(..sent);
                            bridge.last_activity = Instant::now();
                        }
                    }
                }

                if bridge.upstream_closed && bridge.pending_tx.is_empty() && sock.is_open() {
                    sock.close();
                }

                let timeout = if sock.state() == TcpState::Established {
                    Duration::from_secs(300)
                } else {
                    Duration::from_secs(30)
                };
                if sock.state() == TcpState::Closed {
                    dead_flows.push(flow);
                } else if bridge.last_activity.elapsed() > timeout {
                    sock.abort();
                    aborted_any = true;
                    dead_flows.push(flow);
                }
            }

            if aborted_any {
                iface.poll(now_smol(start_time), &mut device, &mut sockets);
            }
            for flow in dead_flows {
                if let Some(bridge) = bridges.remove(&flow) {
                    sockets.remove(bridge.handle);
                }
            }

            let ts_after = now_smol(start_time);
            iface.poll(ts_after, &mut device, &mut sockets);
            engine
                .active_connections
                .store(bridges.len(), Ordering::Relaxed);

            // 6. Write smoltcp outgoing packets -> TUN
            let mut wrote_any = false;
            while let Some(pkt) = device.tx_queue.pop_front() {
                write_tun(tun_fd, &pkt, &engine);
                wrote_any = true;
            }

            // 7. Adaptive poll() with eventfd wakeup for near-zero idle CPU & battery usage
            if !read_any && !wrote_any && tun_write_rx.is_empty() {
                let default_wait = if bridges.is_empty() {
                    1000i32
                } else {
                    100i32
                };
                let timeout_ms = iface
                    .poll_delay(ts_after, &sockets)
                    .map(|d| (d.total_millis() as i32).clamp(1, default_wait))
                    .unwrap_or(default_wait);
                let mut pfds = [
                    libc::pollfd {
                        fd: tun_fd,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                    libc::pollfd {
                        fd: wake.raw(),
                        events: libc::POLLIN,
                        revents: 0,
                    },
                ];
                unsafe {
                    libc::poll(pfds.as_mut_ptr(), 2, timeout_ms);
                }
                if (pfds[0].revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
                    break;
                }
                if (pfds[1].revents & libc::POLLIN) != 0 {
                    wake.drain();
                }
            }
        }

        // Only clear global state if we are still the latest TUN engine generation
        if engine.tun_generation.load(Ordering::SeqCst) == my_gen {
            engine.active_connections.store(0, Ordering::Relaxed);
            engine.running.store(false, Ordering::SeqCst);
        }
    }

    fn write_tun(fd: RawFd, pkt: &[u8], engine: &AndroidEngine) {
        let wrote = unsafe { libc::write(fd, pkt.as_ptr() as *const libc::c_void, pkt.len()) };
        if wrote > 0 {
            engine.rx_bytes.fetch_add(wrote as u64, Ordering::Relaxed);
        }
    }
}

#[cfg(unix)]
pub use unix_tun::start_tun_engine;

pub(crate) fn parse_ip_packet(pkt: &[u8]) -> Option<(u8, usize, IpAddr, IpAddr)> {
    if pkt.is_empty() {
        return None;
    }
    match pkt[0] >> 4 {
        4 if pkt.len() >= 20 => {
            let ihl = ((pkt[0] & 0x0F) as usize) * 4;
            if ihl < 20 || pkt.len() < ihl {
                return None;
            }
            // Drop IPv4 fragments (MF bit or non-zero fragment offset)
            let flags_frag = u16::from_be_bytes([pkt[6], pkt[7]]);
            if (flags_frag & 0x3FFF) != 0 {
                return None;
            }
            let proto = pkt[9];
            let src_ip = IpAddr::V4(Ipv4Addr::new(pkt[12], pkt[13], pkt[14], pkt[15]));
            let dst_ip = IpAddr::V4(Ipv4Addr::new(pkt[16], pkt[17], pkt[18], pkt[19]));
            Some((proto, ihl, src_ip, dst_ip))
        }
        6 if pkt.len() >= 40 => {
            let mut s = [0u8; 16];
            let mut d = [0u8; 16];
            s.copy_from_slice(&pkt[8..24]);
            d.copy_from_slice(&pkt[24..40]);
            let src_ip = IpAddr::V6(Ipv6Addr::from(s));
            let dst_ip = IpAddr::V6(Ipv6Addr::from(d));
            let mut next_hdr = pkt[6];
            let mut offset = 40usize;
            for _ in 0..8 {
                match next_hdr {
                    6 | 17 => return Some((next_hdr, offset, src_ip, dst_ip)),
                    // Hop-by-Hop (0), Routing (43), Destination Options (60)
                    0 | 43 | 60 => {
                        if offset + 2 > pkt.len() {
                            return None;
                        }
                        let new_next = pkt[offset];
                        let ext_len = ((pkt[offset + 1] as usize) + 1) * 8;
                        if offset + ext_len > pkt.len() {
                            return None;
                        }
                        next_hdr = new_next;
                        offset += ext_len;
                    }
                    // Fragment (44) or unsupported extension headers -> drop safely
                    _ => return None,
                }
            }
            None
        }
        _ => None,
    }
}

pub(crate) fn is_blocked_self_loop(dst_ip: IpAddr, dst_port: u16) -> bool {
    if dst_ip.is_loopback() || dst_ip.is_unspecified() {
        return true;
    }
    match dst_ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            if o[0] == 10 && o[1] == 10 && o[2] == 0 {
                // Allow only virtual TUN DNS server 10.10.0.1:53
                return !(o[3] == 1 && dst_port == 53);
            }
            false
        }
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            if seg[0] == 0xfd00 && seg[1] == 0x51e7 && seg[2] == 0 && seg[3] == 0 {
                // Allow only virtual TUN DNS server fd00:51e7::1:53
                return !(seg[4..7] == [0, 0, 0] && seg[7] == 1 && dst_port == 53);
            }
            false
        }
    }
}

async fn run_tcp_upstream(
    engine: Arc<AndroidEngine>,
    dst_ip_addr: IpAddr,
    dst_port: u16,
    mut to_upstream: mpsc::Receiver<Vec<u8>>,
    from_upstream: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
) {
    if is_blocked_self_loop(dst_ip_addr, dst_port) {
        return;
    }

    // DNS over TCP (RFC 1035 / DNSSEC retries after TC=1)
    if dst_port == 53 {
        handle_tcp_dns(&engine, &mut to_upstream, &from_upstream, &wake, dst_ip_addr.is_ipv6())
            .await;
        return;
    }

    if dst_port == 443 {
        let Some((first_buf, trailing)) = read_initial_tls_hello(&mut to_upstream).await else {
            return;
        };

        let mut direct_sni_host: Option<String> = None;
        if let Some(sni_info) = parse_client_hello_sni(&first_buf) {
            let host = sanitize_log_host(&sni_info.host);
            if !host.is_empty() {
                direct_sni_host = Some(host.clone());
            }

            // Layer 2: BYO Privacy Tunnel (VLESS / HTTPS / HTTP / SOCKS5) — e-Devlet always excluded
            if let Some(tunnel_url) = engine.should_use_upstream_tunnel(&host) {
                let sw = Instant::now();
                let mut init_bytes = first_buf.clone();
                init_bytes.extend_from_slice(&trailing);
                engine.record_traffic(&host, "tunnel", "byo_tunnel", 0);
                if relay_channels_via_tunnel(
                    &engine,
                    &tunnel_url,
                    &host,
                    443,
                    &init_bytes,
                    to_upstream,
                    from_upstream,
                    wake,
                )
                .await
                {
                    log_line(format!(
                        "[TUNNEL] {} -> BYO ({} ms)",
                        host,
                        sw.elapsed().as_millis()
                    ));
                } else {
                    engine.record_traffic(&host, "fail", "tunnel_err", 0);
                }
                return;
            }

            if !host.is_empty() && !engine.shield.is_excluded(&host) {
                let is_twitter_x = AndroidEngine::is_twitter_x_domain(&host);
                let known_blocked = engine.is_known_blocked_domain(&host);
                let smart_auto = engine.should_use_smart_auto(&host);
                let cfg_snap = engine.current_config();
                // Never use OOB on Twitter/X to avoid triggering anti-bot / ID verification loops
                let allow_oob = !is_twitter_x && cfg_snap.bypass_mode.allows_oob();
                let is_gsb = cfg_snap.kyk_mode
                    || cfg_snap.campus_eduroam_mode
                    || cfg_snap.eduroam_gaming_mode
                    || cfg_snap.isp_preset == IspPreset::GsbWifi;

                // Twitter/X Compatibility Guard: always try clean, unmodified direct TLS first
                // so Cloudflare/Arkose anti-bot never sees mutated ClientHellos unless X is actually blocked.
                if is_twitter_x {
                    if try_direct_tls_passthrough(
                        &engine,
                        &host,
                        dst_ip_addr,
                        443,
                        &first_buf,
                        &trailing,
                        SMART_DIRECT_TIMEOUT,
                        &mut to_upstream,
                        &from_upstream,
                        &wake,
                    )
                    .await
                    {
                        return;
                    }
                    // Only if direct connection actually failed/blocked -> use safe TLS split (no OOB)
                    if let Some(res) = engine
                        .sni_proxy
                        .establish_tls_bypass_with_fallback_ip(
                            &host,
                            443,
                            &first_buf,
                            sni_info.offset,
                            sni_info.length,
                            false,
                            false,
                            Some(dst_ip_addr),
                        )
                        .await
                    {
                        finish_bypass_connection(
                            &engine,
                            &host,
                            res,
                            trailing,
                            to_upstream,
                            from_upstream,
                            wake,
                        )
                        .await;
                        return;
                    }
                } else if known_blocked {
                    if let Some(res) = engine
                        .sni_proxy
                        .establish_tls_bypass_with_fallback_ip(
                            &host,
                            443,
                            &first_buf,
                            sni_info.offset,
                            sni_info.length,
                            allow_oob,
                            false,
                            Some(dst_ip_addr),
                        )
                        .await
                    {
                        finish_bypass_connection(
                            &engine,
                            &host,
                            res,
                            trailing,
                            to_upstream,
                            from_upstream,
                            wake,
                        )
                        .await;
                        return;
                    }
                    if let Some(tunnel_url) = engine.should_fallback_to_upstream_tunnel(&host) {
                        let mut init_bytes = first_buf;
                        init_bytes.extend_from_slice(&trailing);
                        engine.record_traffic(&host, "tunnel", "byo_fallback", 0);
                        if !relay_channels_via_tunnel(
                            &engine,
                            &tunnel_url,
                            &host,
                            443,
                            &init_bytes,
                            to_upstream,
                            from_upstream,
                            wake,
                        )
                        .await
                        {
                            engine.record_traffic(&host, "fail", "fallback", 0);
                        }
                        return;
                    }
                    engine.record_traffic(&host, "fail", "fallback", 0);
                } else if smart_auto {
                    if is_gsb {
                        // On GSBWiFi/KYK try preferred fast DPI strategy before plain ClientHello
                        if let Some(res) = engine
                            .sni_proxy
                            .establish_tls_bypass_with_fallback_ip(
                                &host,
                                443,
                                &first_buf,
                                sni_info.offset,
                                sni_info.length,
                                allow_oob,
                                false,
                                Some(dst_ip_addr),
                            )
                            .await
                        {
                            finish_bypass_connection(
                                &engine,
                                &host,
                                res,
                                trailing,
                                to_upstream,
                                from_upstream,
                                wake,
                            )
                            .await;
                            return;
                        }
                    } else if try_direct_tls_passthrough(
                        &engine,
                        &host,
                        dst_ip_addr,
                        443,
                        &first_buf,
                        &trailing,
                        SMART_DIRECT_TIMEOUT,
                        &mut to_upstream,
                        &from_upstream,
                        &wake,
                    )
                    .await
                    {
                        return;
                    } else {
                        if engine.is_direct_cached(&host) {
                            engine.evict_direct_cached(&host);
                        }
                        // Direct probe failed/reset -> run DPI bypass and remember for this session
                        if let Some(res) = engine
                            .sni_proxy
                            .establish_tls_bypass_with_fallback_ip(
                                &host,
                                443,
                                &first_buf,
                                sni_info.offset,
                                sni_info.length,
                                allow_oob,
                                false,
                                Some(dst_ip_addr),
                            )
                            .await
                        {
                            engine.matcher.add_session_domain(&host);
                            finish_bypass_connection(
                                &engine,
                                &host,
                                res,
                                trailing,
                                to_upstream,
                                from_upstream,
                                wake,
                            )
                            .await;
                            return;
                        }
                        if let Some(tunnel_url) = engine.should_fallback_to_upstream_tunnel(&host) {
                            let mut init_bytes = first_buf;
                            init_bytes.extend_from_slice(&trailing);
                            engine.record_traffic(&host, "tunnel", "byo_fallback", 0);
                            let _ = relay_channels_via_tunnel(
                                &engine,
                                &tunnel_url,
                                &host,
                                443,
                                &init_bytes,
                                to_upstream,
                                from_upstream,
                                wake,
                            )
                            .await;
                            return;
                        }
                        engine.record_traffic(&host, "fail", "fallback", 0);
                    }
                } else {
                    engine.record_traffic(&host, "direct", "direkt", 0);
                }
            } else if !host.is_empty() {
                if AndroidEngine::is_gov_domain(&host) {
                    engine.record_traffic(&host, "direct", "gov_direct", 0);
                } else if AndroidEngine::is_bank_domain(&host) {
                    engine.record_traffic(&host, "bank_safe", "doh_direct", 0);
                } else {
                    engine.record_traffic(&host, "direct", "direkt", 0);
                }
            }
        } else if let Some(tunnel_url) = engine.should_use_upstream_tunnel_for_ip_tcp() {
            // Fail-closed: SNI-less / ECH TLS in all_except_gov mode goes through BYO tunnel
            let mut init_bytes = first_buf;
            init_bytes.extend_from_slice(&trailing);
            let target = dst_ip_addr.to_string();
            engine.record_traffic(&target, "tunnel", "byo_ip_tcp", 0);
            let _ = relay_channels_via_tunnel(
                &engine,
                &tunnel_url,
                &target,
                443,
                &init_bytes,
                to_upstream,
                from_upstream,
                wake,
            )
            .await;
            return;
        }

        // Direct/excluded TLS passthrough (e-Devlet, banks, whitelist-only domains):
        // 1) Normalize multi-record ML-KEM ClientHello via `wrap_tls_record` so TLS framing is always valid.
        // 2) If direct connect to `dst_ip_addr` fails (e.g. unreachable IPv6 on IPv4-only carrier),
        //    resolve IPv4/IPv6 via DoH and retry with Happy Eyeballs!
        let mut upstream_opt = connect_with_timeout(dst_ip_addr, 443, Duration::from_secs(4))
            .await
            .ok();
        if upstream_opt.is_none() {
            if let Some(ref host) = direct_sni_host {
                let mut alt_ips: Vec<IpAddr> = engine
                    .doh
                    .resolve_a(host, false)
                    .await
                    .into_iter()
                    .map(IpAddr::V4)
                    .filter(|ip| *ip != dst_ip_addr)
                    .collect();
                if alt_ips.is_empty() {
                    alt_ips = engine
                        .doh
                        .resolve_aaaa(host, false)
                        .await
                        .into_iter()
                        .map(IpAddr::V6)
                        .filter(|ip| *ip != dst_ip_addr)
                        .collect();
                }
                if let Ok((s, _)) =
                    connect_happy_eyeballs(&alt_ips, 443, Duration::from_secs(4)).await
                {
                    engine.record_traffic(host, "direct", "direct_v4_fb", 0);
                    upstream_opt = Some(s);
                }
            }
        }
        if let Some(mut stream) = upstream_opt {
            let _ = stream.set_nodelay(true);
            let normalized = if first_buf.len() >= 5 && first_buf[0] == 0x16 {
                wrap_tls_record(first_buf[1], first_buf[2], &first_buf[5..])
            } else {
                first_buf
            };
            let ok1 = stream.write_all(&normalized).await.is_ok();
            let ok2 = trailing.is_empty() || stream.write_all(&trailing).await.is_ok();
            let ok3 = stream.flush().await.is_ok();
            if ok1 && ok2 && ok3 {
                pump_tcp_stream(stream, to_upstream, from_upstream, wake).await;
            }
        }
        return;
    }

    if dst_port == 80 {
        let Some(first_buf) = read_initial_http_headers(&mut to_upstream).await else {
            return;
        };
        let hdr_end = find_header_end(&first_buf).unwrap_or(first_buf.len());
        let host_info = try_extract_http_host(&first_buf[..hdr_end]);
        let host = host_info
            .as_ref()
            .map(|(raw, _, _)| sanitize_log_host(raw))
            .unwrap_or_default();

        // Layer 1: Public Wi-Fi HTTPS-Only Shield (fails closed even if Host header missing!)
        if engine.should_block_plain_http(&host) {
            engine.threats_blocked.fetch_add(1, Ordering::Relaxed);
            engine.record_traffic(
                if host.is_empty() { "http:80" } else { &host },
                "shield_http",
                "https_only",
                0,
            );
            log_line(format!(
                "[SHIELD] Şifresiz HTTP:80 engellendi (SSL-Strip koruması): {}",
                if host.is_empty() { "bilinmiyor" } else { &host }
            ));
            let _ = from_upstream
                .send(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec())
                .await;
            wake.wake();
            return;
        }

        // Layer 2: Route plain HTTP:80 through BYO tunnel in all_except_gov mode (fail-closed)
        if !host.is_empty() {
            if let Some(tunnel_url) = engine.should_use_upstream_tunnel(&host) {
                let req_bytes = force_http_connection_close(&first_buf, hdr_end);
                engine.record_traffic(&host, "tunnel", "byo_http", 0);
                let _ = relay_channels_via_tunnel(
                    &engine,
                    &tunnel_url,
                    &host,
                    80,
                    &req_bytes,
                    to_upstream,
                    from_upstream,
                    wake,
                )
                .await;
                return;
            }
        } else if let Some(tunnel_url) = engine.should_use_upstream_tunnel_for_ip_tcp() {
            let target = dst_ip_addr.to_string();
            engine.record_traffic(&target, "tunnel", "byo_http_ip", 0);
            let _ = relay_channels_via_tunnel(
                &engine,
                &tunnel_url,
                &target,
                80,
                &first_buf,
                to_upstream,
                from_upstream,
                wake,
            )
            .await;
            return;
        }

        let req_bytes = force_http_connection_close(&first_buf, hdr_end);
        let new_hdr_end = find_header_end(&req_bytes).unwrap_or(req_bytes.len());
        let adj_host = try_extract_http_host(&req_bytes[..new_hdr_end]);
        let bypass_http = !host.is_empty()
            && (engine.is_known_blocked_domain(&host) || engine.should_use_smart_auto(&host));

        if bypass_http {
            if let Some((_h, host_off, host_len)) = adj_host {
                let streaming = http_request_needs_streaming(&req_bytes, new_hdr_end);
                let strategies: &[&str] = if streaming {
                    &["host_case"]
                } else {
                    HTTP_STRATEGIES
                };
                for strat in strategies {
                    if let Ok(mut stream) =
                        connect_with_timeout(dst_ip_addr, 80, Duration::from_secs(4)).await
                    {
                        let _ = stream.set_nodelay(true);
                        if send_http_with_strategy(&mut stream, &req_bytes, host_off, host_len, strat)
                            .await
                            .is_err()
                        {
                            continue;
                        }
                        if streaming {
                            engine.record_traffic(&host, "bypass", strat, 0);
                            pump_tcp_stream(stream, to_upstream, from_upstream, wake).await;
                            return;
                        }
                        let mut first_reply = vec![0u8; 1024];
                        if let Ok(Ok(n)) = tokio::time::timeout(
                            Duration::from_millis(2000),
                            stream.read(&mut first_reply),
                        )
                        .await
                        {
                            if n > 0 && !is_isp_http_block_response(&first_reply[..n]) {
                                engine.record_traffic(&host, "bypass", strat, 0);
                                let _ = from_upstream.send(first_reply[..n].to_vec()).await;
                                wake.wake();
                                pump_tcp_stream(stream, to_upstream, from_upstream, wake).await;
                                return;
                            }
                        }
                    }
                }
            }
        }

        if let Ok(mut stream) = connect_with_timeout(dst_ip_addr, 80, Duration::from_secs(4)).await
        {
            let _ = stream.set_nodelay(true);
            if stream.write_all(&req_bytes).await.is_ok() {
                pump_tcp_stream(stream, to_upstream, from_upstream, wake).await;
            }
        }
        return;
    }

    // All other TCP ports: route through BYO Tunnel in all_except_gov mode (fail-closed)
    if let Some(tunnel_url) = engine.should_use_upstream_tunnel_for_ip_tcp() {
        let target = dst_ip_addr.to_string();
        engine.record_traffic(&target, "tunnel", "byo_tcp", 0);
        let _ = relay_channels_via_tunnel(
            &engine,
            &tunnel_url,
            &target,
            dst_port,
            &[],
            to_upstream,
            from_upstream,
            wake,
        )
        .await;
        return;
    }

    if let Ok(stream) = connect_with_timeout(dst_ip_addr, dst_port, Duration::from_secs(5)).await {
        let _ = stream.set_nodelay(true);
        pump_tcp_stream(stream, to_upstream, from_upstream, wake).await;
    }
}

async fn finish_bypass_connection(
    engine: &AndroidEngine,
    host: &str,
    mut res: sieve_core::sni_proxy::UpstreamAttemptResult,
    trailing: Vec<u8>,
    mut to_upstream: mpsc::Receiver<Vec<u8>>,
    from_upstream: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
) {
    engine.record_traffic(host, "bypass", &res.strategy, res.latency_ms);
    log_line(format!("[TLS] {} -> {} ({} ms)", host, res.strategy, res.latency_ms));
    if !res.first_reply.is_empty() {
        let is_hrr = is_hello_retry_request(&res.first_reply);
        if from_upstream.send(res.first_reply).await.is_err() {
            return;
        }
        wake.wake();
        if is_hrr {
            if !handle_post_hrr(
                &mut res.stream,
                &res.strategy,
                trailing,
                &mut to_upstream,
            )
            .await
            {
                return;
            }
            pump_tcp_stream(res.stream, to_upstream, from_upstream, wake).await;
            return;
        }
    }
    if !trailing.is_empty() && res.stream.write_all(&trailing).await.is_err() {
        return;
    }
    pump_tcp_stream(res.stream, to_upstream, from_upstream, wake).await;
}

async fn handle_post_hrr(
    upstream: &mut TcpStream,
    strategy: &str,
    initial_trailing: Vec<u8>,
    to_upstream: &mut mpsc::Receiver<Vec<u8>>,
) -> bool {
    let mut buf = initial_trailing;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut records_seen = 0usize;

    while records_seen < 6 {
        while buf.len() < 5 {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return false;
            }
            match tokio::time::timeout(rem, to_upstream.recv()).await {
                Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
                _ => return false,
            }
        }
        let rtype = buf[0];
        let ver_maj = buf[1];
        let ver_min = buf[2];
        let rlen = u16::from_be_bytes([buf[3], buf[4]]) as usize;
        if rlen > MAX_TLS_HELLO_BYTES {
            return false;
        }
        while buf.len() < 5 + rlen {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return false;
            }
            match tokio::time::timeout(rem, to_upstream.recv()).await {
                Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
                _ => return false,
            }
        }
        records_seen += 1;
        if rtype == 0x14 || rtype == 0x17 {
            let rec: Vec<u8> = buf.drain(..5 + rlen).collect();
            if upstream.write_all(&rec).await.is_err() || upstream.flush().await.is_err() {
                return false;
            }
            continue;
        }
        if rtype == 0x16 {
            let mut hs_payload: Vec<u8> = buf.drain(..5 + rlen).skip(5).collect();
            while hs_payload.len() < 4 {
                while buf.len() < 5 {
                    let rem = deadline.saturating_duration_since(Instant::now());
                    if rem.is_zero() {
                        return false;
                    }
                    match tokio::time::timeout(rem, to_upstream.recv()).await {
                        Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
                        _ => return false,
                    }
                }
                if buf[0] != 0x16 {
                    return false;
                }
                let nl = u16::from_be_bytes([buf[3], buf[4]]) as usize;
                if nl == 0 || hs_payload.len() + nl > MAX_TLS_HELLO_BYTES {
                    return false;
                }
                while buf.len() < 5 + nl {
                    let rem = deadline.saturating_duration_since(Instant::now());
                    if rem.is_zero() {
                        return false;
                    }
                    match tokio::time::timeout(rem, to_upstream.recv()).await {
                        Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
                        _ => return false,
                    }
                }
                let chunk: Vec<u8> = buf.drain(..5 + nl).skip(5).collect();
                hs_payload.extend_from_slice(&chunk);
            }
            if hs_payload.len() >= 4 && hs_payload[0] == 0x01 {
                let hs_len = ((hs_payload[1] as usize) << 16)
                    | ((hs_payload[2] as usize) << 8)
                    | (hs_payload[3] as usize);
                let needed = 4usize.saturating_add(hs_len);
                if needed > MAX_TLS_HELLO_BYTES {
                    return false;
                }
                while hs_payload.len() < needed {
                    while buf.len() < 5 {
                        let rem = deadline.saturating_duration_since(Instant::now());
                        if rem.is_zero() {
                            return false;
                        }
                        match tokio::time::timeout(rem, to_upstream.recv()).await {
                            Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
                            _ => return false,
                        }
                    }
                    if buf[0] != 0x16 {
                        return false;
                    }
                    let nl = u16::from_be_bytes([buf[3], buf[4]]) as usize;
                    if nl == 0 || hs_payload.len() + nl > MAX_TLS_HELLO_BYTES {
                        return false;
                    }
                    while buf.len() < 5 + nl {
                        let rem = deadline.saturating_duration_since(Instant::now());
                        if rem.is_zero() {
                            return false;
                        }
                        match tokio::time::timeout(rem, to_upstream.recv()).await {
                            Ok(Some(chunk)) => buf.extend_from_slice(&chunk),
                            _ => return false,
                        }
                    }
                    let chunk: Vec<u8> = buf.drain(..5 + nl).skip(5).collect();
                    hs_payload.extend_from_slice(&chunk);
                }
            }
            let normalized = build_normalized_tls_record(ver_maj, ver_min, &hs_payload);
            if let Some(sni2) = parse_client_hello_sni(&normalized) {
                if send_client_hello(upstream, &normalized, sni2.offset, sni2.length, strategy)
                    .await
                    .is_err()
                {
                    return false;
                }
            } else {
                let wrapped = wrap_tls_record(ver_maj, ver_min, &hs_payload);
                if upstream.write_all(&wrapped).await.is_err() {
                    return false;
                }
            }
            if !buf.is_empty() && upstream.write_all(&buf).await.is_err() {
                return false;
            }
            return upstream.flush().await.is_ok();
        }
        // Unexpected record type -> forward untouched
        let rec: Vec<u8> = buf.drain(..5 + rlen).collect();
        if upstream.write_all(&rec).await.is_err() || upstream.flush().await.is_err() {
            return false;
        }
        if !buf.is_empty() && upstream.write_all(&buf).await.is_err() {
            return false;
        }
        return true;
    }
    true
}

#[allow(clippy::too_many_arguments)]
async fn try_direct_tls_passthrough(
    engine: &AndroidEngine,
    host: &str,
    ip: IpAddr,
    port: u16,
    first_buf: &[u8],
    trailing: &[u8],
    timeout: Duration,
    to_upstream: &mut mpsc::Receiver<Vec<u8>>,
    from_upstream: &mpsc::Sender<Vec<u8>>,
    wake: &Arc<WakeFd>,
) -> bool {
    let Ok(mut stream) = connect_with_timeout(ip, port, Duration::from_millis(2500)).await else {
        return false;
    };
    let _ = stream.set_nodelay(true);
    let normalized = if first_buf.len() >= 5 && first_buf[0] == 0x16 {
        wrap_tls_record(first_buf[1], first_buf[2], &first_buf[5..])
    } else {
        first_buf.to_vec()
    };
    let mut reply = vec![0u8; 4096];
    let mut n = match tokio::time::timeout(timeout, async {
        stream.write_all(&normalized).await?;
        if !trailing.is_empty() {
            stream.write_all(trailing).await?;
        }
        stream.flush().await?;
        stream.read(&mut reply).await
    })
    .await
    {
        Ok(Ok(n)) if n > 0 && reply[0] == 0x16 => n,
        _ => return false,
    };

    // Ensure a real ServerHello header arrived (0x16 0x03 .. 0x02), not a truncated spoof or alert
    let deadline = Instant::now() + Duration::from_millis(400);
    while n < 43 {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return false;
        }
        match tokio::time::timeout(rem, stream.read(&mut reply[n..])).await {
            Ok(Ok(extra)) if extra > 0 => n += extra,
            _ => return false,
        }
    }
    if reply[1] != 0x03 || reply[5] != 0x02 {
        return false;
    }

    engine.mark_direct_cached(host);
    engine.record_traffic(host, "direct", "direkt", 0);

    if from_upstream.send(reply[..n].to_vec()).await.is_err() {
        return true;
    }
    wake.wake();

    let (mut reader, mut writer) = stream.into_split();
    let mut s2c_buf = vec![0u8; 16384];
    let mut client_open = true;

    loop {
        tokio::select! {
            msg = to_upstream.recv(), if client_open => {
                match msg {
                    Some(data) => {
                        wake.wake();
                        if writer.write_all(&data).await.is_err() {
                            client_open = false;
                        }
                    }
                    None => {
                        client_open = false;
                        let _ = writer.shutdown().await;
                    }
                }
            }
            res = reader.read(&mut s2c_buf) => {
                match res {
                    Ok(0) | Err(_) => break,
                    Ok(m) => {
                        if from_upstream.send(s2c_buf[..m].to_vec()).await.is_err() {
                            break;
                        }
                        wake.wake();
                    }
                }
            }
        }
    }
    true
}

/// Cleanly reads a full HTTP request header up to `\r\n\r\n` (max 8 KB, 3s timeout).
async fn read_initial_http_headers(rx: &mut mpsc::Receiver<Vec<u8>>) -> Option<Vec<u8>> {
    let mut buf = Vec::with_capacity(1024);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            break;
        }
        match tokio::time::timeout(rem, rx.recv()).await {
            Ok(Some(chunk)) => {
                buf.extend_from_slice(&chunk);
                if find_header_end(&buf).is_some() || buf.len() >= 8192 {
                    break;
                }
            }
            _ => break,
        }
    }
    if buf.is_empty() {
        None
    } else {
        Some(buf)
    }
}

/// Reassembles multi-record (post-quantum ML-KEM) TLS ClientHello records into a single
/// normalized `[0x16, ver_maj, ver_min, len, hs_payload...]` buffer while preserving any
/// trailing bytes received after the ClientHello.
pub(crate) fn reassemble_tls_client_hello_from_bytes(
    buf: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    if buf.is_empty() {
        return None;
    }
    if buf[0] != 0x16 {
        return Some((buf.to_vec(), Vec::new()));
    }
    if buf.len() < 5 {
        return None;
    }
    let ver_maj = buf[1];
    let ver_min = buf[2];
    let mut pos = 0usize;
    let mut payload = Vec::new();
    let mut total_needed: Option<usize> = None;

    while pos + 5 <= buf.len() {
        if buf[pos] != 0x16 {
            break;
        }
        let rec_len = u16::from_be_bytes([buf[pos + 3], buf[pos + 4]]) as usize;
        if rec_len == 0 || payload.len().saturating_add(rec_len) > MAX_TLS_HELLO_BYTES {
            return Some((buf.to_vec(), Vec::new()));
        }
        if pos + 5 + rec_len > buf.len() {
            return None; // incomplete record
        }
        payload.extend_from_slice(&buf[pos + 5..pos + 5 + rec_len]);
        pos += 5 + rec_len;

        if total_needed.is_none() && payload.len() >= 4 {
            if payload[0] != 0x01 {
                break; // not a ClientHello handshake
            }
            let hs_len = ((payload[1] as usize) << 16)
                | ((payload[2] as usize) << 8)
                | (payload[3] as usize);
            total_needed = Some(4usize.saturating_add(hs_len));
        }

        if let Some(need) = total_needed {
            if need > MAX_TLS_HELLO_BYTES {
                return Some((buf.to_vec(), Vec::new()));
            }
            if payload.len() >= need {
                let normalized = build_normalized_tls_record(ver_maj, ver_min, &payload);
                return Some((normalized, buf[pos..].to_vec()));
            }
        }
    }

    None
}

fn build_normalized_tls_record(ver_maj: u8, ver_min: u8, payload: &[u8]) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(5 + payload.len());
    normalized.push(0x16);
    normalized.push(ver_maj);
    normalized.push(ver_min);
    if payload.len() <= u16::MAX as usize {
        normalized.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        normalized.extend_from_slice(&(16384u16).to_be_bytes());
    }
    normalized.extend_from_slice(payload);
    normalized
}

async fn read_initial_tls_hello(
    rx: &mut mpsc::Receiver<Vec<u8>>,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(2048);
    let deadline = Instant::now() + Duration::from_millis(2500);

    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            break;
        }
        match tokio::time::timeout(rem, rx.recv()).await {
            Ok(Some(chunk)) => {
                buf.extend_from_slice(&chunk);
                if buf.len() > MAX_TLS_HELLO_BYTES {
                    return Some((buf, Vec::new()));
                }
                if let Some(res) = reassemble_tls_client_hello_from_bytes(&buf) {
                    return Some(res);
                }
            }
            _ => break,
        }
    }

    if buf.is_empty() {
        None
    } else {
        Some((buf, Vec::new()))
    }
}

#[allow(clippy::too_many_arguments)]
async fn relay_channels_via_tunnel(
    engine: &AndroidEngine,
    tunnel_url: &str,
    target_host: &str,
    target_port: u16,
    initial_bytes: &[u8],
    to_upstream: mpsc::Receiver<Vec<u8>>,
    from_upstream: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
) -> bool {
    let (client_side, mut server_side) = tokio::io::duplex(65536);
    let pump_handle = tokio::spawn(pump_duplex_stream(
        client_side,
        to_upstream,
        from_upstream,
        wake,
    ));
    let relay_cfg = FallbackRelayConfig {
        enabled: true,
        url: tunnel_url.to_string(),
        routing_mode: RelayRoutingMode::BlockedOnly,
    };
    let ok = relay_via_fallback(
        &mut server_side,
        &relay_cfg,
        target_host,
        target_port,
        initial_bytes,
        &engine.doh,
        0,
    )
    .await;
    drop(server_side);
    pump_handle.abort();
    ok
}

async fn pump_duplex_stream(
    stream: tokio::io::DuplexStream,
    mut to_upstream: mpsc::Receiver<Vec<u8>>,
    from_upstream: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
) {
    let (mut reader, mut writer) = tokio::io::split(stream);
    let w_c2s = Arc::clone(&wake);
    let c2s = tokio::spawn(async move {
        while let Some(data) = to_upstream.recv().await {
            w_c2s.wake();
            if writer.write_all(&data).await.is_err() {
                break;
            }
        }
        let _ = writer.shutdown().await;
    });
    let s2c = tokio::spawn(async move {
        let mut buf = vec![0u8; 16384];
        loop {
            match reader.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if from_upstream.send(buf[..n].to_vec()).await.is_err() {
                        break;
                    }
                    wake.wake();
                }
            }
        }
    });
    let _ = tokio::join!(c2s, s2c);
}

async fn pump_tcp_stream(
    stream: TcpStream,
    mut to_upstream: mpsc::Receiver<Vec<u8>>,
    from_upstream: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
) {
    let (mut reader, mut writer) = stream.into_split();
    let w_c2s = Arc::clone(&wake);
    let c2s = tokio::spawn(async move {
        while let Some(data) = to_upstream.recv().await {
            w_c2s.wake();
            if writer.write_all(&data).await.is_err() {
                break;
            }
        }
        let _ = writer.shutdown().await;
    });

    let s2c = tokio::spawn(async move {
        let mut buf = vec![0u8; 16384];
        loop {
            match reader.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if from_upstream.send(buf[..n].to_vec()).await.is_err() {
                        break;
                    }
                    wake.wake();
                }
            }
        }
    });

    let _ = tokio::join!(c2s, s2c);
}

async fn handle_tcp_dns(
    engine: &AndroidEngine,
    to_upstream: &mut mpsc::Receiver<Vec<u8>>,
    from_upstream: &mpsc::Sender<Vec<u8>>,
    wake: &Arc<WakeFd>,
    is_ipv6: bool,
) {
    const MAX_TCP_DNS_MSG: usize = 4096;
    const MAX_TCP_DNS_BUF: usize = 8192;
    let mut buf = Vec::new();
    while let Ok(Some(chunk)) = tokio::time::timeout(Duration::from_secs(5), to_upstream.recv()).await
    {
        if buf.len().saturating_add(chunk.len()) > MAX_TCP_DNS_BUF {
            return;
        }
        buf.extend_from_slice(&chunk);
        while buf.len() >= 2 {
            let msg_len = u16::from_be_bytes([buf[0], buf[1]]) as usize;
            if msg_len == 0 || msg_len > MAX_TCP_DNS_MSG {
                return;
            }
            if buf.len() < 2 + msg_len {
                break;
            }
            let query: Vec<u8> = buf.drain(..2 + msg_len).skip(2).collect();
            if let Some(resp) = handle_dns_query_raw(engine, &query).await {
                if resp.len() <= u16::MAX as usize {
                    let mut framed = Vec::with_capacity(2 + resp.len());
                    framed.extend_from_slice(&(resp.len() as u16).to_be_bytes());
                    framed.extend_from_slice(&resp);
                    if from_upstream.send(framed).await.is_err() {
                        return;
                    }
                    wake.wake();
                }
            }
        }
        let _ = is_ipv6;
    }
}

async fn handle_dns_query(
    engine: &AndroidEngine,
    query: &[u8],
    is_ipv6: bool,
) -> Option<Vec<u8>> {
    let resp = handle_dns_query_raw(engine, query).await?;
    let max_udp = if is_ipv6 {
        MAX_IPV6_UDP_PAYLOAD
    } else {
        MAX_IPV4_UDP_PAYLOAD
    };
    if resp.len() > max_udp {
        Some(build_truncated_dns_response(query))
    } else {
        Some(resp)
    }
}

async fn handle_dns_query_raw(engine: &AndroidEngine, query: &[u8]) -> Option<Vec<u8>> {
    if query.len() < 12 {
        return None;
    }
    engine.dns_queries.fetch_add(1, Ordering::Relaxed);

    let (domain, qtype) = parse_dns_question(query)?;
    let domain_lower = domain.to_ascii_lowercase();
    engine.record_dns_query(&domain_lower);

    // 1. AdBlock + Whitelist + Custom Blocklist check
    if engine.is_ad_blocked_with_rules(&domain_lower) {
        engine.record_traffic(&domain_lower, "adblock", "reklam-engel", 0);
        return Some(build_blocked_dns_response(query, qtype));
    }

    // 2. Strip HTTPS/SVCB (type 65) when QUIC blocking is enabled
    if qtype == 65 && engine.current_config().block_quic {
        return Some(build_empty_noerror_dns_response(query));
    }

    let local_dns = engine.local_dns_ips();

    // 2.5 Captive portal, Turkish e-Devlet/gov.tr (on trusted/mobile nets), & Eduroam .edu.tr local DNS fast-path
    if !local_dns.is_empty() && engine.should_use_local_dns_first(&domain_lower) {
        let allow_internal_ip = is_captive_portal_domain(&domain_lower)
            || !AndroidEngine::is_gov_domain(&domain_lower);
        for dns_ip in local_dns.iter().take(2) {
            if let Some(resp) =
                query_udp_dns_single_ip(*dns_ip, 53, query, Duration::from_millis(900)).await
            {
                let rcode = resp.get(3).map(|b| b & 0x0F).unwrap_or(2);
                if rcode != 2 && is_safe_campus_dns_response(&resp, allow_internal_ip) {
                    return Some(resp);
                }
            }
        }
    }

    // 3. DoH / DoT encrypted query (IPv4 + IPv6 + protected Android socket fallback)
    let cache_key = if is_captive_portal_domain(&domain_lower) {
        None
    } else {
        Some(format!("{}:{}", domain_lower, qtype))
    };

    if let Some(resp) = engine.doh.exchange_raw(query, cache_key.as_deref()).await {
        return Some(resp);
    }

    // 4. Verified local campus/dorm DNS fallback when Eduroam/GSBWiFi blocks DoH+DoT.
    //    NEVER used for banks; rejects private/loopback/link-local A records on non-portal domains.
    if !local_dns.is_empty() && engine.should_allow_local_campus_dns_fallback(&domain_lower) {
        let allow_internal_ip = is_captive_portal_domain(&domain_lower)
            || sieve_core::matcher::matches_domain_or_subdomain(&domain_lower, "edu.tr");
        for dns_ip in local_dns.iter().take(2) {
            if let Some(resp) =
                query_udp_dns_single_ip(*dns_ip, 53, query, Duration::from_millis(1200)).await
            {
                if is_safe_campus_dns_response(&resp, allow_internal_ip) {
                    return Some(resp);
                }
            }
        }
    }

    // 5. Fail-open plaintext UDP fallback — STRICTLY blocked on public Wi-Fi, banks, custom DoH, or BYO tunnel!
    if !engine.should_allow_plain_udp_dns_fallback(&domain_lower) {
        log_line(format!(
            "[DNS] Güvenlik nedeniyle düz metin UDP:53 fallback engellendi: {}",
            sanitize_log_host(&domain_lower)
        ));
        return Some(build_servfail_dns_response(query));
    }

    for upstream in [
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(1, 1, 1, 1), 53)),
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(8, 8, 8, 8), 53)),
        SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111),
            53,
            0,
            0,
        )),
        SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888),
            53,
            0,
            0,
        )),
    ] {
        let bind_addr = if upstream.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        };
        if let Ok(sock) = bind_protected_udp(bind_addr).await {
            if sock.send_to(query, upstream).await.is_ok() {
                let mut buf = vec![0u8; 2048];
                if let Ok(Ok((n, from))) =
                    tokio::time::timeout(Duration::from_millis(1000), sock.recv_from(&mut buf))
                        .await
                {
                    if from == upstream
                        && n >= 12
                        && buf[0] == query[0]
                        && buf[1] == query[1]
                        && (buf[2] & 0x80) != 0
                    {
                        buf.truncate(n);
                        return Some(buf);
                    }
                }
            }
        }
    }

    // 6. Last-resort carrier/ISP local DNS fallback (Vodafone / cellular carriers that filter public DNS)
    //    Strictly rejects poisoned/private IPs and never runs for banks, public Wi-Fi, custom DoH, or BYO tunnel.
    if !local_dns.is_empty() && engine.should_allow_carrier_dns_fallback(&domain_lower) {
        let allow_internal_ip = is_captive_portal_domain(&domain_lower);
        for dns_ip in local_dns.iter().take(2) {
            if let Some(resp) =
                query_udp_dns_single_ip(*dns_ip, 53, query, Duration::from_millis(1200)).await
            {
                if is_safe_campus_dns_response(&resp, allow_internal_ip) {
                    engine.record_traffic(&domain_lower, "dns", "dns_local_fb", 0);
                    return Some(resp);
                }
            }
        }
    }

    None
}

async fn wait_for_stop(stop_rx: &mut watch::Receiver<bool>) {
    if *stop_rx.borrow() {
        return;
    }
    while stop_rx.changed().await.is_ok() {
        if *stop_rx.borrow() {
            return;
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_udp_tunnel_relay(
    engine: Arc<AndroidEngine>,
    tunnel_url: String,
    src_ip: IpAddr,
    src_port: u16,
    mut rx: mpsc::Receiver<(IpAddr, u16, Vec<u8>)>,
    tun_tx: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
    mut stop_rx: watch::Receiver<bool>,
) {
    if tunnel_url.starts_with("socks5://") {
        let (to_tx, to_rx) = mpsc::channel::<(IpAddr, u16, Vec<u8>)>(128);
        let (from_tx, mut from_rx) = mpsc::channel::<(IpAddr, u16, Vec<u8>)>(128);
        let eng_c = Arc::clone(&engine);
        let url_c = tunnel_url.clone();
        let relay_task = tokio::spawn(async move {
            let _ = relay_udp_via_socks5(&url_c, to_rx, from_tx, &eng_c.doh, 0).await;
        });
        loop {
            tokio::select! {
                _ = wait_for_stop(&mut stop_rx) => break,
                msg = rx.recv() => {
                    match msg {
                        Some(pkt) => {
                            if to_tx.send(pkt).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                resp = from_rx.recv() => {
                    match resp {
                        Some((r_ip, r_port, data)) => {
                            if let Some(ip_pkt) = build_ip_udp_packet(r_ip, r_port, src_ip, src_port, &data) {
                                let _ = tun_tx.try_send(ip_pkt);
                                wake.wake();
                            }
                        }
                        None => break,
                    }
                }
            }
        }
        relay_task.abort();
        return;
    }

    // VLESS UDP (CMD=0x02): multiplexed per unique destination `(dst_ip, dst_port)` on this local UDP socket
    let mut dest_flows: std::collections::HashMap<(IpAddr, u16), mpsc::Sender<Vec<u8>>> =
        std::collections::HashMap::new();
    let idle = Duration::from_secs(45);
    loop {
        tokio::select! {
            _ = wait_for_stop(&mut stop_rx) => break,
            msg = tokio::time::timeout(idle, rx.recv()) => {
                match msg {
                    Ok(Some((dst_ip, dst_port, payload))) => {
                        if is_blocked_self_loop(dst_ip, dst_port) {
                            continue;
                        }
                        dest_flows.retain(|_, tx| !tx.is_closed());
                        let dkey = (dst_ip, dst_port);
                        if let Some(tx) = dest_flows.get(&dkey) {
                            let _ = tx.try_send(payload);
                        } else if dest_flows.len() < 32 {
                            let (to_tx, to_rx) = mpsc::channel::<Vec<u8>>(64);
                            let (from_tx, mut from_rx) = mpsc::channel::<Vec<u8>>(64);
                            let _ = to_tx.try_send(payload);
                            dest_flows.insert(dkey, to_tx);

                            let eng_c = Arc::clone(&engine);
                            let url_c = tunnel_url.clone();
                            let tun_c = tun_tx.clone();
                            let w_c = Arc::clone(&wake);
                            let mut srx_c = stop_rx.clone();
                            tokio::spawn(async move {
                                let writer = tokio::spawn(async move {
                                    while let Some(resp_data) = from_rx.recv().await {
                                        if let Some(ip_pkt) = build_ip_udp_packet(
                                            dst_ip, dst_port, src_ip, src_port, &resp_data,
                                        ) {
                                            let _ = tun_c.try_send(ip_pkt);
                                            w_c.wake();
                                        }
                                    }
                                });
                                tokio::select! {
                                    _ = relay_udp_via_vless(&url_c, dst_ip, dst_port, to_rx, from_tx, &eng_c.doh, 0) => {}
                                    _ = wait_for_stop(&mut srx_c) => {}
                                }
                                writer.abort();
                            });
                        }
                    }
                    _ => break,
                }
            }
        }
    }
}

async fn run_udp_relay(
    src_ip: IpAddr,
    src_port: u16,
    mut rx: mpsc::Receiver<(IpAddr, u16, Vec<u8>)>,
    tun_tx: mpsc::Sender<Vec<u8>>,
    wake: Arc<WakeFd>,
    mut stop_rx: watch::Receiver<bool>,
) {
    let bind_addr = match src_ip {
        IpAddr::V4(_) => "0.0.0.0:0",
        IpAddr::V6(_) => "[::]:0",
    };
    let Ok(sock) = bind_protected_udp(bind_addr).await else {
        return;
    };
    let mut recv_buf = vec![0u8; 2048];
    let mut allowed_remotes: HashSet<SocketAddr> = HashSet::new();
    let mut allowed_ips: HashSet<IpAddr> = HashSet::new();
    let idle = Duration::from_secs(45);

    loop {
        tokio::select! {
            _ = wait_for_stop(&mut stop_rx) => break,
            msg = tokio::time::timeout(idle, rx.recv()) => {
                match msg {
                    Ok(Some((dst_ip, dst_port, payload))) => {
                        if is_blocked_self_loop(dst_ip, dst_port) {
                            continue;
                        }
                        let target = match dst_ip {
                            IpAddr::V4(v4) => SocketAddr::V4(SocketAddrV4::new(v4, dst_port)),
                            IpAddr::V6(v6) => SocketAddr::V6(SocketAddrV6::new(v6, dst_port, 0, 0)),
                        };
                        if allowed_remotes.len() < 256 || allowed_remotes.contains(&target) {
                            allowed_remotes.insert(target);
                            allowed_ips.insert(dst_ip);
                            let _ = sock.send_to(&payload, target).await;
                        }
                    }
                    _ => break,
                }
            }
            res = sock.recv_from(&mut recv_buf) => {
                match res {
                    Ok((n, remote)) => {
                        let norm_ip = match (src_ip, remote.ip()) {
                            (IpAddr::V4(_), IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
                                Some(v4) => IpAddr::V4(v4),
                                None => continue,
                            },
                            (IpAddr::V6(_), IpAddr::V4(v4)) => IpAddr::V6(v4.to_ipv6_mapped()),
                            (_, ip) => ip,
                        };
                        let check_addr = SocketAddr::new(norm_ip, remote.port());
                        if !allowed_remotes.contains(&check_addr)
                            && !allowed_remotes.contains(&remote)
                            && !allowed_ips.contains(&norm_ip)
                        {
                            continue;
                        }
                        if let Some(ip_pkt) = build_ip_udp_packet(
                            norm_ip,
                            remote.port(),
                            src_ip,
                            src_port,
                            &recv_buf[..n],
                        ) {
                            let _ = tun_tx.try_send(ip_pkt);
                            wake.wake();
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }
}

pub(crate) fn parse_dns_question(data: &[u8]) -> Option<(String, u16)> {
    if data.len() < 12 {
        return None;
    }
    let qdcount = u16::from_be_bytes([data[4], data[5]]);
    if qdcount == 0 {
        return None;
    }
    let mut pos = 12usize;
    let mut labels = Vec::new();
    while pos < data.len() {
        let len = data[pos] as usize;
        if len == 0 {
            pos += 1;
            break;
        }
        if (len & 0xC0) != 0 {
            let mut tmp = pos;
            if !skip_dns_name(data, &mut tmp) {
                return None;
            }
            pos = tmp;
            break;
        }
        pos += 1;
        if pos + len > data.len() {
            return None;
        }
        labels.push(String::from_utf8_lossy(&data[pos..pos + len]).to_string());
        pos += len;
    }
    if pos + 4 > data.len() {
        return None;
    }
    let qtype = u16::from_be_bytes([data[pos], data[pos + 1]]);
    Some((labels.join("."), qtype))
}

fn build_empty_noerror_dns_response(query: &[u8]) -> Vec<u8> {
    let mut resp = query.to_vec();
    if resp.len() >= 12 {
        resp[2] = (query[2] & 0x01) | 0x81;
        resp[3] = 0x80;
        resp[6..12].fill(0);
    }
    resp
}

pub(crate) fn build_servfail_dns_response(query: &[u8]) -> Vec<u8> {
    let mut q_end = 12usize;
    let mut resp = if skip_dns_name(query, &mut q_end) && q_end + 4 <= query.len() {
        query[..q_end + 4].to_vec()
    } else {
        query.to_vec()
    };
    if resp.len() >= 12 {
        resp[2] = (query[2] & 0x01) | 0x81;
        resp[3] = 0x82; // RA=1, RCODE=2 (SERVFAIL)
        resp[6..12].fill(0);
    }
    resp
}

pub(crate) fn build_truncated_dns_response(query: &[u8]) -> Vec<u8> {
    let mut q_end = 12usize;
    let mut resp = if skip_dns_name(query, &mut q_end) && q_end + 4 <= query.len() {
        query[..q_end + 4].to_vec()
    } else if query.len() >= 12 {
        query[..12].to_vec()
    } else {
        return Vec::new();
    };
    if resp.len() >= 12 {
        resp[2] = (query[2] & 0x01) | 0x82; // QR=1, TC=1 (Truncated)
        resp[3] = 0x80; // RA=1, NOERROR
        resp[6..12].fill(0);
    }
    resp
}

fn build_blocked_dns_response(query: &[u8], qtype: u16) -> Vec<u8> {
    let mut q_end = 12usize;
    if !skip_dns_name(query, &mut q_end) || q_end + 4 > query.len() {
        return build_empty_noerror_dns_response(query);
    }
    q_end += 4;
    let mut resp = Vec::with_capacity(q_end + 32);
    resp.extend_from_slice(&query[..q_end]);
    resp[2] = (query[2] & 0x01) | 0x81;
    resp[3] = 0x80;
    resp[6..12].fill(0);

    if qtype == 1 {
        resp[7] = 1;
        resp.extend_from_slice(&[
            0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04, 0, 0, 0, 0,
        ]);
    } else if qtype == 28 {
        resp[7] = 1;
        resp.extend_from_slice(&[
            0xC0, 0x0C, 0x00, 0x1C, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x10, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]);
    }
    resp
}

pub(crate) fn build_ip_udp_packet(
    src_ip: IpAddr,
    src_port: u16,
    dst_ip: IpAddr,
    dst_port: u16,
    payload: &[u8],
) -> Option<Vec<u8>> {
    match (src_ip, dst_ip) {
        (IpAddr::V4(s), IpAddr::V4(d)) => {
            if payload.len() > MAX_IPV4_UDP_PAYLOAD {
                return None;
            }
            Some(build_ipv4_udp_packet(s, src_port, d, dst_port, payload))
        }
        (IpAddr::V6(s), IpAddr::V6(d)) => {
            if payload.len() > MAX_IPV6_UDP_PAYLOAD {
                return None;
            }
            Some(build_ipv6_udp_packet(s, src_port, d, dst_port, payload))
        }
        _ => None,
    }
}

fn build_ipv4_udp_packet(
    src_ip: Ipv4Addr,
    src_port: u16,
    dst_ip: Ipv4Addr,
    dst_port: u16,
    payload: &[u8],
) -> Vec<u8> {
    let udp_len = (8 + payload.len()) as u16;
    let total_len = (20 + udp_len as usize) as u16;
    let mut pkt = vec![0u8; total_len as usize];

    pkt[0] = 0x45;
    pkt[1] = 0x00;
    pkt[2..4].copy_from_slice(&total_len.to_be_bytes());
    pkt[4..6].copy_from_slice(&0u16.to_be_bytes());
    pkt[6..8].copy_from_slice(&0x4000u16.to_be_bytes());
    pkt[8] = 64;
    pkt[9] = 17;
    pkt[12..16].copy_from_slice(&src_ip.octets());
    pkt[16..20].copy_from_slice(&dst_ip.octets());
    let ip_csum = ipv4_checksum(&pkt[..20]);
    pkt[10..12].copy_from_slice(&ip_csum.to_be_bytes());

    pkt[20..22].copy_from_slice(&src_port.to_be_bytes());
    pkt[22..24].copy_from_slice(&dst_port.to_be_bytes());
    pkt[24..26].copy_from_slice(&udp_len.to_be_bytes());
    pkt[28..].copy_from_slice(payload);

    let udp_csum = udp_checksum_v4(src_ip, dst_ip, &pkt[20..]);
    pkt[26..28].copy_from_slice(&udp_csum.to_be_bytes());

    pkt
}

fn build_ipv6_udp_packet(
    src_ip: Ipv6Addr,
    src_port: u16,
    dst_ip: Ipv6Addr,
    dst_port: u16,
    payload: &[u8],
) -> Vec<u8> {
    let udp_len = (8 + payload.len()) as u16;
    let mut pkt = vec![0u8; 40 + udp_len as usize];

    pkt[0] = 0x60;
    pkt[4..6].copy_from_slice(&udp_len.to_be_bytes());
    pkt[6] = 17;
    pkt[7] = 64;
    pkt[8..24].copy_from_slice(&src_ip.octets());
    pkt[24..40].copy_from_slice(&dst_ip.octets());

    pkt[40..42].copy_from_slice(&src_port.to_be_bytes());
    pkt[42..44].copy_from_slice(&dst_port.to_be_bytes());
    pkt[44..46].copy_from_slice(&udp_len.to_be_bytes());
    pkt[48..].copy_from_slice(payload);

    let udp_csum = udp_checksum_v6(src_ip, dst_ip, &pkt[40..]);
    pkt[46..48].copy_from_slice(&udp_csum.to_be_bytes());

    pkt
}

fn ipv4_checksum(header: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    for chunk in header.as_chunks::<2>().0 {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn finish_udp_checksum(mut sum: u32, udp_seg: &[u8]) -> u16 {
    let mut i = 0;
    while i + 1 < udp_seg.len() {
        sum += u16::from_be_bytes([udp_seg[i], udp_seg[i + 1]]) as u32;
        i += 2;
    }
    if i < udp_seg.len() {
        sum += (udp_seg[i] as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let res = !(sum as u16);
    if res == 0 {
        0xFFFF
    } else {
        res
    }
}

fn udp_checksum_v4(src_ip: Ipv4Addr, dst_ip: Ipv4Addr, udp_seg: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let s = src_ip.octets();
    let d = dst_ip.octets();
    sum += u16::from_be_bytes([s[0], s[1]]) as u32;
    sum += u16::from_be_bytes([s[2], s[3]]) as u32;
    sum += u16::from_be_bytes([d[0], d[1]]) as u32;
    sum += u16::from_be_bytes([d[2], d[3]]) as u32;
    sum += 17u32;
    sum += udp_seg.len() as u32;
    finish_udp_checksum(sum, udp_seg)
}

fn udp_checksum_v6(src_ip: Ipv6Addr, dst_ip: Ipv6Addr, udp_seg: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    for chunk in src_ip.octets().as_chunks::<2>().0 {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    for chunk in dst_ip.octets().as_chunks::<2>().0 {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    sum += udp_seg.len() as u32;
    sum += 17u32;
    finish_udp_checksum(sum, udp_seg)
}

fn is_safe_campus_dns_response(resp: &[u8], allow_internal_ip: bool) -> bool {
    if resp.len() < 12 || (resp[2] & 0x80) == 0 {
        return false;
    }
    if allow_internal_ip {
        return true;
    }
    if parse_a_records_unfiltered(resp)
        .iter()
        .any(|ip| !is_public_routable_ipv4(*ip))
    {
        return false;
    }
    if parse_aaaa_records_unfiltered(resp)
        .iter()
        .any(|ip| !is_public_routable_ipv6(*ip))
    {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campus_dns_response_rejects_poisoned_private_ips() {
        // Minimal DNS response header (QR=1, NOERROR, QDCOUNT=1, ANCOUNT=1) for "a.com" A 192.168.1.1
        let mut pkt = vec![
            0x12, 0x34, 0x81, 0x80, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            1, b'a', 3, b'c', b'o', b'm', 0, 0x00, 0x01, 0x00, 0x01,
            0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04,
            192, 168, 1, 1,
        ];
        assert!(!is_safe_campus_dns_response(&pkt, false));
        assert!(is_safe_campus_dns_response(&pkt, true));
        // Public IP 93.184.216.34 -> accepted
        let len = pkt.len();
        pkt[len - 4..].copy_from_slice(&[93, 184, 216, 34]);
        assert!(is_safe_campus_dns_response(&pkt, false));

        // Poisoned IPv6 AAAA response fd00::1 -> rejected; public 2606:2800:220:1:248:1893:25c8:1946 -> accepted
        let mut v6_pkt = vec![
            0x12, 0x34, 0x81, 0x80, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            1, b'a', 3, b'c', b'o', b'm', 0, 0x00, 0x1C, 0x00, 0x01,
            0xC0, 0x0C, 0x00, 0x1C, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x10,
            0xfd, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01,
        ];
        assert!(!is_safe_campus_dns_response(&v6_pkt, false));
        let vl = v6_pkt.len();
        v6_pkt[vl - 16..].copy_from_slice(&[
            0x26, 0x06, 0x28, 0x00, 0x02, 0x20, 0x00, 0x01,
            0x02, 0x48, 0x18, 0x93, 0x25, 0xc8, 0x19, 0x46,
        ]);
        assert!(is_safe_campus_dns_response(&v6_pkt, false));
    }
    use sieve_core::tls_parser::build_tls12_client_hello;

    #[test]
    fn reassembles_multi_record_mlkem_client_hello_cleanly() {
        let (full, _off, _len) = build_tls12_client_hello("api.example.com");
        let payload = &full[5..];
        let mid = payload.len() / 2;
        let mut frag = Vec::new();
        frag.extend_from_slice(&wrap_tls_record(0x03, 0x01, &payload[..mid]));
        frag.extend_from_slice(&wrap_tls_record(0x03, 0x01, &payload[mid..]));
        frag.extend_from_slice(b"TRAIL");

        let (normalized, trailing) = reassemble_tls_client_hello_from_bytes(&frag).unwrap();
        let sni = parse_client_hello_sni(&normalized).unwrap();
        assert_eq!(sni.host, "api.example.com");
        assert_eq!(trailing, b"TRAIL");
    }

    #[test]
    fn ip_parser_drops_v4_fragments_and_walks_v6_ext_headers() {
        // IPv4 fragmented packet (MF bit set)
        let mut v4 = vec![0u8; 28];
        v4[0] = 0x45;
        v4[6] = 0x20; // MF=1
        v4[9] = 17;
        assert!(parse_ip_packet(&v4).is_none());

        // IPv6 with Hop-by-Hop extension header wrapping UDP (17)
        let mut v6 = vec![0u8; 56];
        v6[0] = 0x60;
        v6[6] = 0; // Hop-by-Hop
        v6[40] = 17; // Next Header = UDP
        v6[41] = 0; // length = (0 + 1) * 8 = 8 bytes
        let (proto, hdr_len, _, _) = parse_ip_packet(&v6).unwrap();
        assert_eq!(proto, 17);
        assert_eq!(hdr_len, 48);

        // IPv6 fragment header (44) must be dropped
        v6[6] = 44;
        assert!(parse_ip_packet(&v6).is_none());
    }

    #[test]
    fn self_loop_and_mtu_and_truncated_dns_guards() {
        assert!(is_blocked_self_loop(IpAddr::V4(Ipv4Addr::LOCALHOST), 443));
        assert!(is_blocked_self_loop(IpAddr::V4(Ipv4Addr::new(10, 10, 0, 2)), 443));
        assert!(!is_blocked_self_loop(IpAddr::V4(Ipv4Addr::new(10, 10, 0, 1)), 53));
        assert!(!is_blocked_self_loop(IpAddr::V6("fd00:51e7::1".parse().unwrap()), 53));
        assert!(is_blocked_self_loop(IpAddr::V6("fd00:51e7::1".parse().unwrap()), 443));

        let big = vec![0u8; MAX_IPV4_UDP_PAYLOAD + 1];
        assert!(build_ip_udp_packet(
            IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
            53,
            IpAddr::V4(Ipv4Addr::new(10, 10, 0, 2)),
            55555,
            &big
        )
        .is_none());

        let q = sieve_core::doh::build_dns_query("example.com", 1);
        let tc = build_truncated_dns_response(&q);
        assert_eq!(tc[2] & 0x02, 0x02); // TC=1
        assert_eq!(tc[2] & 0x80, 0x80); // QR=1
    }
}
