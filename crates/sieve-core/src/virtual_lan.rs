//! Driverless, anti-cheat safe Virtual LAN / Game Tunnel (Hamachi / Radmin VPN alternative).
//!
//! Architecture:
//! - Zero kernel drivers (no TAP/TUN/WinDivert -> 100% Vanguard/EAC/BattlEye safe)
//! - Zero child shell processes
//! - End-to-end authenticated encryption using `ring` (`ChaCha20-Poly1305` AEAD + `HMAC-SHA256` handshake)
//! - Automatic UPnP IGD router port forwarding + RFC 5389 STUN public IP & CGNAT detection
//! - One-click `sieve-lan://...` invite codes for TCP and UDP games (Minecraft, Terraria, Valheim, CS2, Factorio, etc.)

use base64::Engine as _;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use ring::hmac;
use serde::{Deserialize, Serialize};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::watch;

use crate::doh::DohClient;
use crate::log_bus::log_line;

const MAGIC: &[u8; 4] = b"SLAN";
const PROTO_TCP: u8 = 0x01;
const PROTO_UDP: u8 = 0x02;
const MAX_FRAME_LEN: usize = 32 * 1024;
const DEFAULT_TUNNEL_PORT: u16 = 28765;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanProto {
    Tcp,
    Udp,
}

impl LanProto {
    fn as_byte(self) -> u8 {
        match self {
            Self::Tcp => PROTO_TCP,
            Self::Udp => PROTO_UDP,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanInvitePayload {
    pub v: u8,
    pub name: String,
    pub host: String,
    pub tunnel_port: u16,
    pub game_port: u16,
    pub proto: LanProto,
    /// Base64URL-encoded 32-byte room secret key
    pub key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VirtualLanStatus {
    pub mode: String, // "idle" | "host" | "guest"
    pub room_name: String,
    pub game_port: u16,
    pub tunnel_port: u16,
    pub proto: Option<LanProto>,
    pub invite_code: Option<String>,
    pub local_connect_addr: Option<String>,
    pub public_ip: Option<String>,
    pub cgnat_warning: bool,
    pub upnp_mapped: bool,
    pub upnp_detail: String,
    pub active_peers: usize,
    pub total_connections: u64,
    pub bytes_tx: u64,
    pub bytes_rx: u64,
}

struct UpnpLease {
    control_url: String,
    service_type: String,
    ext_port: u16,
}

struct ActiveRoom {
    mode: String,
    room_name: String,
    game_port: u16,
    tunnel_port: u16,
    proto: LanProto,
    invite_code: String,
    local_connect_addr: String,
    public_ip: Option<String>,
    cgnat_warning: bool,
    upnp_mapped: bool,
    upnp_detail: String,
    upnp_lease: Option<UpnpLease>,
    stop_tx: watch::Sender<bool>,
}

pub struct VirtualLanManager {
    doh: Arc<DohClient>,
    room: RwLock<Option<ActiveRoom>>,
    active_peers: Arc<AtomicUsize>,
    total_connections: Arc<AtomicU64>,
    bytes_tx: Arc<AtomicU64>,
    bytes_rx: Arc<AtomicU64>,
    op_lock: Mutex<()>,
}

impl VirtualLanManager {
    pub fn new(doh: Arc<DohClient>) -> Self {
        Self {
            doh,
            room: RwLock::new(None),
            active_peers: Arc::new(AtomicUsize::new(0)),
            total_connections: Arc::new(AtomicU64::new(0)),
            bytes_tx: Arc::new(AtomicU64::new(0)),
            bytes_rx: Arc::new(AtomicU64::new(0)),
            op_lock: Mutex::new(()),
        }
    }

    pub fn status(&self) -> VirtualLanStatus {
        let guard = self.room.read().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            None => VirtualLanStatus {
                mode: "idle".into(),
                ..Default::default()
            },
            Some(r) => VirtualLanStatus {
                mode: r.mode.clone(),
                room_name: r.room_name.clone(),
                game_port: r.game_port,
                tunnel_port: r.tunnel_port,
                proto: Some(r.proto),
                invite_code: Some(r.invite_code.clone()),
                local_connect_addr: Some(r.local_connect_addr.clone()),
                public_ip: r.public_ip.clone(),
                cgnat_warning: r.cgnat_warning,
                upnp_mapped: r.upnp_mapped,
                upnp_detail: r.upnp_detail.clone(),
                active_peers: self.active_peers.load(Ordering::Relaxed),
                total_connections: self.total_connections.load(Ordering::Relaxed),
                bytes_tx: self.bytes_tx.load(Ordering::Relaxed),
                bytes_rx: self.bytes_rx.load(Ordering::Relaxed),
            },
        }
    }

    /// Starts a Host room: listens for encrypted friend connections on `tunnel_port` (default 28765),
    /// attempts UPnP router port mapping + STUN public IP discovery, and forwards verified traffic
    /// to `127.0.0.1:<game_port>`.
    pub async fn start_host(
        &self,
        room_name: String,
        game_port: u16,
        proto: LanProto,
        tunnel_port_opt: Option<u16>,
    ) -> Result<VirtualLanStatus, String> {
        if game_port == 0 {
            return Err("Geçerli bir oyun portu (1–65535) girin.".into());
        }
        let tunnel_port = tunnel_port_opt
            .filter(|&p| p >= 1024)
            .unwrap_or(DEFAULT_TUNNEL_PORT);
        let clean_name = if room_name.trim().is_empty() {
            format!("Oyun Odası (:{} )", game_port)
        } else {
            room_name.trim().chars().take(48).collect()
        };

        self.stop().await;

        let mut secret = [0u8; 32];
        getrandom::getrandom(&mut secret)
            .map_err(|e| format!("Rastgele anahtar üretilemedi: {}", e))?;

        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), tunnel_port);
        let listener = TcpListener::bind(bind_addr)
            .await
            .map_err(|e| format!("Sanal LAN tünel portu (:{} ) açılamadı: {}", tunnel_port, e))?;
        let actual_tunnel_port = listener
            .local_addr()
            .map(|a| a.port())
            .unwrap_or(tunnel_port);

        let local_ip = detect_primary_lan_ipv4().unwrap_or(Ipv4Addr::LOCALHOST);
        let (public_ip_opt, upnp_res) = tokio::join!(
            discover_public_ipv4(&self.doh),
            upnp_add_port_mapping(local_ip, actual_tunnel_port, "Sieve Virtual LAN")
        );

        let (upnp_mapped, upnp_detail, upnp_lease) = match upnp_res {
            Ok(lease) => (
                true,
                format!(
                    "Modemde TCP :{} otomatik açıldı (UPnP IGD).",
                    actual_tunnel_port
                ),
                Some(lease),
            ),
            Err(e) => (
                false,
                format!(
                    "UPnP otomatik port açılamadı ({}). Aynı ağdaysanız LAN IP çalışır; uzaktan bağlantı için modemde TCP :{} yönlendirin.",
                    e, actual_tunnel_port
                ),
                None,
            ),
        };

        let cgnat_warning = public_ip_opt.map(is_cgnat_ipv4).unwrap_or(false);
        let advertised_host = public_ip_opt
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| local_ip.to_string());

        let invite = LanInvitePayload {
            v: 1,
            name: clean_name.clone(),
            host: advertised_host,
            tunnel_port: actual_tunnel_port,
            game_port,
            proto,
            key: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(secret),
        };
        let invite_code = encode_invite(&invite)?;

        let (stop_tx, stop_rx) = watch::channel(false);
        self.active_peers.store(0, Ordering::Relaxed);
        self.total_connections.store(0, Ordering::Relaxed);
        self.bytes_tx.store(0, Ordering::Relaxed);
        self.bytes_rx.store(0, Ordering::Relaxed);

        let peers = Arc::clone(&self.active_peers);
        let total = Arc::clone(&self.total_connections);
        let btx = Arc::clone(&self.bytes_tx);
        let brx = Arc::clone(&self.bytes_rx);

        tokio::spawn(async move {
            host_accept_loop(
                listener,
                secret,
                game_port,
                proto,
                peers,
                total,
                btx,
                brx,
                stop_rx,
            )
            .await;
        });

        {
            let _lock = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
            *self.room.write().unwrap_or_else(|e| e.into_inner()) = Some(ActiveRoom {
                mode: "host".into(),
                room_name: clean_name.clone(),
                game_port,
                tunnel_port: actual_tunnel_port,
                proto,
                invite_code,
                local_connect_addr: format!("127.0.0.1:{}", game_port),
                public_ip: public_ip_opt.map(|ip| ip.to_string()),
                cgnat_warning,
                upnp_mapped,
                upnp_detail,
                upnp_lease,
                stop_tx,
            });
        }

        log_line(format!(
            "Sanal LAN Odası kuruldu: '{}' (oyun=:{} {:?}, tünel=:{}, UPnP={})",
            clean_name, game_port, proto, actual_tunnel_port, upnp_mapped
        ));
        Ok(self.status())
    }

    /// Joins a friend's room using a `sieve-lan://...` invite code.
    /// Opens a local listener on `127.0.0.1:<local_port>` so the game connects to `127.0.0.1:<local_port>`.
    pub async fn join_room(
        &self,
        invite_code: &str,
        local_port_override: Option<u16>,
    ) -> Result<VirtualLanStatus, String> {
        let invite = decode_invite(invite_code)?;
        let key_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&invite.key)
            .map_err(|_| "Davet kodu anahtarı bozuk.".to_string())?;
        if key_bytes.len() != 32 {
            return Err("Davet kodu anahtar uzunluğu geçersiz.".into());
        }
        let mut secret = [0u8; 32];
        secret.copy_from_slice(&key_bytes);

        let listen_port = local_port_override.unwrap_or(invite.game_port);
        if listen_port == 0 {
            return Err("Yerel oyun portu geçersiz.".into());
        }

        self.stop().await;

        let (stop_tx, stop_rx) = watch::channel(false);
        self.active_peers.store(0, Ordering::Relaxed);
        self.total_connections.store(0, Ordering::Relaxed);
        self.bytes_tx.store(0, Ordering::Relaxed);
        self.bytes_rx.store(0, Ordering::Relaxed);

        let peers = Arc::clone(&self.active_peers);
        let total = Arc::clone(&self.total_connections);
        let btx = Arc::clone(&self.bytes_tx);
        let brx = Arc::clone(&self.bytes_rx);
        let remote_host = invite.host.clone();
        let remote_port = invite.tunnel_port;

        let actual_local_port = match invite.proto {
            LanProto::Tcp => {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, listen_port))
                    .await
                    .map_err(|e| {
                        format!(
                            "Yerel oyun portu 127.0.0.1:{} açılamadı ({}). Farklı yerel port seçin.",
                            listen_port, e
                        )
                    })?;
                let actual = listener
                    .local_addr()
                    .map(|a| a.port())
                    .unwrap_or(listen_port);
                tokio::spawn(async move {
                    guest_tcp_loop(
                        listener,
                        remote_host,
                        remote_port,
                        secret,
                        peers,
                        total,
                        btx,
                        brx,
                        stop_rx,
                    )
                    .await;
                });
                actual
            }
            LanProto::Udp => {
                let sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, listen_port))
                    .await
                    .map_err(|e| {
                        format!(
                            "Yerel UDP oyun portu 127.0.0.1:{} açılamadı ({}).",
                            listen_port, e
                        )
                    })?;
                let actual = sock.local_addr().map(|a| a.port()).unwrap_or(listen_port);
                tokio::spawn(async move {
                    guest_udp_loop(
                        sock,
                        remote_host,
                        remote_port,
                        secret,
                        peers,
                        total,
                        btx,
                        brx,
                        stop_rx,
                    )
                    .await;
                });
                actual
            }
        };

        {
            let _lock = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
            *self.room.write().unwrap_or_else(|e| e.into_inner()) = Some(ActiveRoom {
                mode: "guest".into(),
                room_name: invite.name.clone(),
                game_port: actual_local_port,
                tunnel_port: invite.tunnel_port,
                proto: invite.proto,
                invite_code: invite_code.trim().to_string(),
                local_connect_addr: format!("127.0.0.1:{}", actual_local_port),
                public_ip: Some(invite.host.clone()),
                cgnat_warning: false,
                upnp_mapped: false,
                upnp_detail: format!(
                    "Şifreli tünel hazır! Oyunda doğrudan 127.0.0.1:{} adresine bağlanın.",
                    actual_local_port
                ),
                upnp_lease: None,
                stop_tx,
            });
        }

        log_line(format!(
            "Sanal LAN Odasına katılındı: '{}' -> oyunda 127.0.0.1:{} adresine bağlanın.",
            invite.name, actual_local_port
        ));
        Ok(self.status())
    }

    pub async fn stop(&self) {
        let old = {
            let _lock = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.room.write().unwrap_or_else(|e| e.into_inner()).take()
        };
        if let Some(r) = old {
            let _ = r.stop_tx.send(true);
            if let Some(lease) = r.upnp_lease {
                let _ = upnp_delete_port_mapping(&lease).await;
            }
            log_line(format!("Sanal LAN Odası kapatıldı: '{}'", r.room_name));
        }
        self.active_peers.store(0, Ordering::Relaxed);
    }
}

pub fn encode_invite(payload: &LanInvitePayload) -> Result<String, String> {
    let json = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json);
    Ok(format!("sieve-lan://{}", b64))
}

pub fn decode_invite(raw: &str) -> Result<LanInvitePayload, String> {
    let trimmed = raw.trim();
    let b64 = trimmed
        .strip_prefix("sieve-lan://")
        .ok_or_else(|| "Davet kodu 'sieve-lan://' ile başlamalıdır.".to_string())?;
    let json = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(b64)
        .map_err(|_| "Davet kodu çözülemedi (eksik veya hatalı kopyalanmış).".to_string())?;
    let payload: LanInvitePayload = serde_json::from_slice(&json)
        .map_err(|_| "Davet kodu biçimi geçersiz.".to_string())?;
    if payload.v != 1 || payload.host.trim().is_empty() || payload.tunnel_port == 0 || payload.game_port == 0 {
        return Err("Davet kodu alanları geçersiz.".into());
    }
    Ok(payload)
}

// ============================================================================
// Authenticated ChaCha20-Poly1305 Tunnel Protocol (Handshake + Framed AEAD)
// ============================================================================

fn derive_aead_key(secret: &[u8; 32], nonce16: &[u8; 16], label: &[u8]) -> LessSafeKey {
    let k = hmac::Key::new(hmac::HMAC_SHA256, secret);
    let mut ctx = hmac::Context::with_key(&k);
    ctx.update(label);
    ctx.update(nonce16);
    let tag = ctx.sign();
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, tag.as_ref()).expect("chacha20 key");
    LessSafeKey::new(unbound)
}

fn make_nonce(seq: u64) -> Nonce {
    let mut n = [0u8; 12];
    n[4..12].copy_from_slice(&seq.to_be_bytes());
    Nonce::assume_unique_for_key(n)
}

fn compute_handshake_mac(secret: &[u8; 32], nonce16: &[u8; 16], proto: u8) -> [u8; 32] {
    let k = hmac::Key::new(hmac::HMAC_SHA256, secret);
    let mut ctx = hmac::Context::with_key(&k);
    ctx.update(b"sieve-lan-v1-hs");
    ctx.update(nonce16);
    ctx.update(&[proto]);
    let tag = ctx.sign();
    let mut out = [0u8; 32];
    out.copy_from_slice(tag.as_ref());
    out
}

async fn write_encrypted_frame<W: AsyncWrite + Unpin>(
    w: &mut W,
    key: &LessSafeKey,
    seq: &mut u64,
    plaintext: &[u8],
) -> io::Result<()> {
    let mut buf = plaintext.to_vec();
    let nonce = make_nonce(*seq);
    *seq = seq.wrapping_add(1);
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut buf)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "AEAD seal failed"))?;
    let len = buf.len() as u32;
    w.write_all(&len.to_be_bytes()).await?;
    w.write_all(&buf).await?;
    w.flush().await
}

async fn read_encrypted_frame<R: AsyncRead + Unpin>(
    r: &mut R,
    key: &LessSafeKey,
    seq: &mut u64,
) -> io::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    r.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_LEN + 64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid encrypted frame length",
        ));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).await?;
    let nonce = make_nonce(*seq);
    *seq = seq.wrapping_add(1);
    let plain = key
        .open_in_place(nonce, Aad::empty(), &mut buf)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "AEAD open failed"))?;
    Ok(plain.to_vec())
}

async fn client_handshake(
    stream: &mut TcpStream,
    secret: &[u8; 32],
    proto: LanProto,
) -> io::Result<(LessSafeKey, LessSafeKey)> {
    let mut nonce16 = [0u8; 16];
    let _ = getrandom::getrandom(&mut nonce16);
    let mac = compute_handshake_mac(secret, &nonce16, proto.as_byte());
    let mut pkt = Vec::with_capacity(53);
    pkt.extend_from_slice(MAGIC);
    pkt.push(proto.as_byte());
    pkt.extend_from_slice(&nonce16);
    pkt.extend_from_slice(&mac);
    stream.write_all(&pkt).await?;
    stream.flush().await?;

    let mut ack = [0u8; 4];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut ack))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Handshake timeout"))??;
    if &ack != b"OKAY" {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Room handshake rejected",
        ));
    }
    let tx_key = derive_aead_key(secret, &nonce16, b"c2s");
    let rx_key = derive_aead_key(secret, &nonce16, b"s2c");
    Ok((tx_key, rx_key))
}

async fn server_handshake(
    stream: &mut TcpStream,
    secret: &[u8; 32],
    expected_proto: LanProto,
) -> io::Result<(LessSafeKey, LessSafeKey)> {
    let mut pkt = [0u8; 53];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut pkt))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Handshake timeout"))??;
    if &pkt[0..4] != MAGIC || pkt[4] != expected_proto.as_byte() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Invalid room magic or protocol",
        ));
    }
    let mut nonce16 = [0u8; 16];
    nonce16.copy_from_slice(&pkt[5..21]);
    let expected = compute_handshake_mac(secret, &nonce16, pkt[4]);
    if !constant_time_eq(&pkt[21..53], &expected) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Invalid room key",
        ));
    }
    stream.write_all(b"OKAY").await?;
    stream.flush().await?;
    let rx_key = derive_aead_key(secret, &nonce16, b"c2s");
    let tx_key = derive_aead_key(secret, &nonce16, b"s2c");
    Ok((tx_key, rx_key))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[allow(clippy::too_many_arguments)]
async fn host_accept_loop(
    listener: TcpListener,
    secret: [u8; 32],
    game_port: u16,
    proto: LanProto,
    peers: Arc<AtomicUsize>,
    total: Arc<AtomicU64>,
    btx: Arc<AtomicU64>,
    brx: Arc<AtomicU64>,
    mut stop_rx: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() { break; }
            }
            res = listener.accept() => {
                let Ok((mut tunnel, _peer)) = res else { continue };
                let _ = tunnel.set_nodelay(true);
                let peers_c = Arc::clone(&peers);
                let total_c = Arc::clone(&total);
                let btx_c = Arc::clone(&btx);
                let brx_c = Arc::clone(&brx);
                tokio::spawn(async move {
                    let Ok((tx_key, rx_key)) = server_handshake(&mut tunnel, &secret, proto).await else {
                        return;
                    };
                    total_c.fetch_add(1, Ordering::Relaxed);
                    peers_c.fetch_add(1, Ordering::Relaxed);
                    struct PeerGuard(Arc<AtomicUsize>);
                    impl Drop for PeerGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                    let _pg = PeerGuard(peers_c);

                    match proto {
                        LanProto::Tcp => {
                            let Ok(game) = TcpStream::connect((Ipv4Addr::LOCALHOST, game_port)).await else {
                                return;
                            };
                            let _ = game.set_nodelay(true);
                            bridge_tcp_encrypted(game, tunnel, tx_key, rx_key, btx_c, brx_c).await;
                        }
                        LanProto::Udp => {
                            let Ok(udp) = UdpSocket::bind("127.0.0.1:0").await else {
                                return;
                            };
                            if udp.connect((Ipv4Addr::LOCALHOST, game_port)).await.is_err() {
                                return;
                            }
                            bridge_udp_encrypted(udp, tunnel, tx_key, rx_key, btx_c, brx_c).await;
                        }
                    }
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn guest_tcp_loop(
    listener: TcpListener,
    remote_host: String,
    remote_port: u16,
    secret: [u8; 32],
    peers: Arc<AtomicUsize>,
    total: Arc<AtomicU64>,
    btx: Arc<AtomicU64>,
    brx: Arc<AtomicU64>,
    mut stop_rx: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() { break; }
            }
            res = listener.accept() => {
                let Ok((game, _)) = res else { continue };
                let _ = game.set_nodelay(true);
                let rhost = remote_host.clone();
                let peers_c = Arc::clone(&peers);
                let total_c = Arc::clone(&total);
                let btx_c = Arc::clone(&btx);
                let brx_c = Arc::clone(&brx);
                tokio::spawn(async move {
                    let Ok(Ok(mut tunnel)) = tokio::time::timeout(
                        Duration::from_secs(6),
                        TcpStream::connect((rhost.as_str(), remote_port)),
                    ).await else {
                        return;
                    };
                    let _ = tunnel.set_nodelay(true);
                    let Ok((tx_key, rx_key)) = client_handshake(&mut tunnel, &secret, LanProto::Tcp).await else {
                        return;
                    };
                    total_c.fetch_add(1, Ordering::Relaxed);
                    peers_c.fetch_add(1, Ordering::Relaxed);
                    struct PeerGuard(Arc<AtomicUsize>);
                    impl Drop for PeerGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                    let _pg = PeerGuard(peers_c);
                    bridge_tcp_encrypted(game, tunnel, tx_key, rx_key, btx_c, brx_c).await;
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn guest_udp_loop(
    local_sock: UdpSocket,
    remote_host: String,
    remote_port: u16,
    secret: [u8; 32],
    peers: Arc<AtomicUsize>,
    total: Arc<AtomicU64>,
    btx: Arc<AtomicU64>,
    brx: Arc<AtomicU64>,
    mut stop_rx: watch::Receiver<bool>,
) {
    let mut buf = vec![0u8; 16384];
    loop {
        // Wait for first local game UDP packet to establish the encrypted tunnel
        let (first_len, client_addr) = tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() { return; }
                continue;
            }
            res = local_sock.recv_from(&mut buf) => {
                match res {
                    Ok(v) => v,
                    Err(_) => continue,
                }
            }
        };
        let Ok(Ok(mut tunnel)) = tokio::time::timeout(
            Duration::from_secs(6),
            TcpStream::connect((remote_host.as_str(), remote_port)),
        )
        .await
        else {
            continue;
        };
        let _ = tunnel.set_nodelay(true);
        let Ok((tx_key, rx_key)) = client_handshake(&mut tunnel, &secret, LanProto::Udp).await
        else {
            continue;
        };
        total.fetch_add(1, Ordering::Relaxed);
        peers.fetch_add(1, Ordering::Relaxed);
        let (mut t_r, mut t_w) = tunnel.into_split();
        let mut tx_seq = 0u64;
        let mut rx_seq = 0u64;
        if write_encrypted_frame(&mut t_w, &tx_key, &mut tx_seq, &buf[..first_len])
            .await
            .is_ok()
        {
            btx.fetch_add(first_len as u64, Ordering::Relaxed);
            let mut active_client = client_addr;
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() { break; }
                    }
                    res = local_sock.recv_from(&mut buf) => {
                        match res {
                            Ok((n, src)) => {
                                active_client = src;
                                if write_encrypted_frame(&mut t_w, &tx_key, &mut tx_seq, &buf[..n]).await.is_err() {
                                    break;
                                }
                                btx.fetch_add(n as u64, Ordering::Relaxed);
                            }
                            Err(_) => break,
                        }
                    }
                    res = read_encrypted_frame(&mut t_r, &rx_key, &mut rx_seq) => {
                        match res {
                            Ok(pkt) => {
                                brx.fetch_add(pkt.len() as u64, Ordering::Relaxed);
                                let _ = local_sock.send_to(&pkt, active_client).await;
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        }
        peers.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn bridge_tcp_encrypted(
    game: TcpStream,
    tunnel: TcpStream,
    tx_key: LessSafeKey,
    rx_key: LessSafeKey,
    btx: Arc<AtomicU64>,
    brx: Arc<AtomicU64>,
) {
    let (mut g_r, mut g_w) = game.into_split();
    let (mut t_r, mut t_w) = tunnel.into_split();

    let send_task = async move {
        let mut buf = vec![0u8; 16384];
        let mut seq = 0u64;
        loop {
            match g_r.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if write_encrypted_frame(&mut t_w, &tx_key, &mut seq, &buf[..n])
                        .await
                        .is_err()
                    {
                        break;
                    }
                    btx.fetch_add(n as u64, Ordering::Relaxed);
                }
            }
        }
        let _ = t_w.shutdown().await;
    };

    let recv_task = async move {
        let mut seq = 0u64;
        loop {
            match read_encrypted_frame(&mut t_r, &rx_key, &mut seq).await {
                Ok(plain) => {
                    brx.fetch_add(plain.len() as u64, Ordering::Relaxed);
                    if g_w.write_all(&plain).await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = g_w.shutdown().await;
    };

    let _ = tokio::join!(send_task, recv_task);
}

async fn bridge_udp_encrypted(
    udp: UdpSocket,
    tunnel: TcpStream,
    tx_key: LessSafeKey,
    rx_key: LessSafeKey,
    btx: Arc<AtomicU64>,
    brx: Arc<AtomicU64>,
) {
    let (mut t_r, mut t_w) = tunnel.into_split();
    let mut tx_seq = 0u64;
    let mut rx_seq = 0u64;
    let mut ubuf = vec![0u8; 16384];
    loop {
        tokio::select! {
            res = udp.recv(&mut ubuf) => {
                match res {
                    Ok(n) => {
                        if write_encrypted_frame(&mut t_w, &tx_key, &mut tx_seq, &ubuf[..n]).await.is_err() {
                            break;
                        }
                        btx.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    Err(_) => break,
                }
            }
            res = read_encrypted_frame(&mut t_r, &rx_key, &mut rx_seq) => {
                match res {
                    Ok(pkt) => {
                        brx.fetch_add(pkt.len() as u64, Ordering::Relaxed);
                        if udp.send(&pkt).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }
}

// ============================================================================
// STUN Public IP Discovery & UPnP IGD Automatic Port Forwarding (Pure Rust)
// ============================================================================

fn is_cgnat_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 100 && (o[1] & 0b1100_0000) == 64 // 100.64.0.0/10
}

fn detect_primary_lan_ipv4() -> Option<Ipv4Addr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified() => Some(v4),
        _ => None,
    }
}

async fn discover_public_ipv4(doh: &Arc<DohClient>) -> Option<Ipv4Addr> {
    let stun_targets = [
        ("stun.l.google.com", 19302u16),
        ("stun.cloudflare.com", 3478u16),
    ];
    let mut txid = [0u8; 12];
    let _ = getrandom::getrandom(&mut txid);
    let mut pkt = Vec::with_capacity(20);
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]);
    pkt.extend_from_slice(&[0x21, 0x12, 0xA4, 0x42]);
    pkt.extend_from_slice(&txid);

    for (host, port) in stun_targets {
        let Some(ip) = doh.resolve_a(host, false).await.first().copied() else {
            continue;
        };
        let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
            continue;
        };
        if sock.send_to(&pkt, SocketAddr::new(IpAddr::V4(ip), port)).await.is_err() {
            continue;
        }
        let mut buf = [0u8; 256];
        let Ok(Ok((n, _))) =
            tokio::time::timeout(Duration::from_millis(1500), sock.recv_from(&mut buf)).await
        else {
            continue;
        };
        if n < 20 || buf[0] != 0x01 || buf[1] != 0x01 || buf[8..20] != txid {
            continue;
        }
        if let Some(pub_ip) = parse_stun_xor_mapped_ipv4(&buf[20..n]) {
            return Some(pub_ip);
        }
    }
    None
}

fn parse_stun_xor_mapped_ipv4(attrs: &[u8]) -> Option<Ipv4Addr> {
    let mut off = 0usize;
    while off + 4 <= attrs.len() {
        let typ = u16::from_be_bytes([attrs[off], attrs[off + 1]]);
        let len = u16::from_be_bytes([attrs[off + 2], attrs[off + 3]]) as usize;
        off += 4;
        if off + len > attrs.len() {
            break;
        }
        let val = &attrs[off..off + len];
        // 0x0020 = XOR-MAPPED-ADDRESS, 0x0001 = MAPPED-ADDRESS
        if typ == 0x0020 && val.len() >= 8 && val[1] == 0x01 {
            let cookie = [0x21u8, 0x12, 0xA4, 0x42];
            return Some(Ipv4Addr::new(
                val[4] ^ cookie[0],
                val[5] ^ cookie[1],
                val[6] ^ cookie[2],
                val[7] ^ cookie[3],
            ));
        } else if typ == 0x0001 && val.len() >= 8 && val[1] == 0x01 {
            return Some(Ipv4Addr::new(val[4], val[5], val[6], val[7]));
        }
        off += (len + 3) & !3;
    }
    None
}

async fn upnp_add_port_mapping(
    local_ip: Ipv4Addr,
    port: u16,
    desc: &str,
) -> Result<UpnpLease, String> {
    let (control_url, service_type) = discover_upnp_igd().await?;
    let body = format!(
        "<?xml version=\"1.0\"?>\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
<s:Body><u:AddPortMapping xmlns:u=\"{service_type}\">\
<NewRemoteHost></NewRemoteHost>\
<NewExternalPort>{port}</NewExternalPort>\
<NewProtocol>TCP</NewProtocol>\
<NewInternalPort>{port}</NewInternalPort>\
<NewInternalClient>{local_ip}</NewInternalClient>\
<NewEnabled>1</NewEnabled>\
<NewPortMappingDescription>{desc}</NewPortMappingDescription>\
<NewLeaseDuration>7200</NewLeaseDuration>\
</u:AddPortMapping></s:Body></s:Envelope>"
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .post(&control_url)
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPAction", format!("\"{service_type}#AddPortMapping\""))
        .body(body)
        .send()
        .await
        .map_err(|_| "Modem UPnP yanıt vermedi".to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Modem UPnP reddetti (HTTP {})", resp.status().as_u16()));
    }
    Ok(UpnpLease {
        control_url,
        service_type,
        ext_port: port,
    })
}

async fn upnp_delete_port_mapping(lease: &UpnpLease) -> Result<(), String> {
    let body = format!(
        "<?xml version=\"1.0\"?>\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
<s:Body><u:DeletePortMapping xmlns:u=\"{}\">\
<NewRemoteHost></NewRemoteHost>\
<NewExternalPort>{}</NewExternalPort>\
<NewProtocol>TCP</NewProtocol>\
</u:DeletePortMapping></s:Body></s:Envelope>",
        lease.service_type, lease.ext_port
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let _ = client
        .post(&lease.control_url)
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPAction", format!("\"{}#DeletePortMapping\"", lease.service_type))
        .body(body)
        .send()
        .await;
    Ok(())
}

async fn discover_upnp_igd() -> Result<(String, String), String> {
    let sock = UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| e.to_string())?;
    let msearch = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n";
    let _ = sock
        .send_to(msearch.as_bytes(), "239.255.255.250:1900")
        .await;
    let mut buf = [0u8; 2048];
    let location = tokio::time::timeout(Duration::from_millis(1600), async {
        loop {
            let (n, _) = sock.recv_from(&mut buf).await.ok()?;
            let text = String::from_utf8_lossy(&buf[..n]);
            for line in text.lines() {
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("LOCATION") {
                        return Some(v.trim().to_string());
                    }
                }
            }
        }
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| "UPnP modem bulunamadı".to_string())?;

    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let xml = client
        .get(&location)
        .send()
        .await
        .map_err(|_| "UPnP açıklaması okunamadı".to_string())?
        .text()
        .await
        .map_err(|_| "UPnP XML okunamadı".to_string())?;

    let service_types = [
        "urn:schemas-upnp-org:service:WANIPConnection:1",
        "urn:schemas-upnp-org:service:WANIPConnection:2",
        "urn:schemas-upnp-org:service:WANPPPConnection:1",
    ];
    for st in service_types {
        if let Some(pos) = xml.find(st) {
            let tail = &xml[pos..];
            if let Some(c_start) = tail.find("<controlURL>") {
                let after = &tail[c_start + "<controlURL>".len()..];
                if let Some(c_end) = after.find("</controlURL>") {
                    let ctrl_path = after[..c_end].trim();
                    let base = reqwest::Url::parse(&location).map_err(|e| e.to_string())?;
                    let full = base.join(ctrl_path).map_err(|e| e.to_string())?;
                    return Ok((full.to_string(), st.to_string()));
                }
            }
        }
    }
    Err("Modemde WANIPConnection servisi yok".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_code_roundtrips_cleanly() {
        let p = LanInvitePayload {
            v: 1,
            name: "Minecraft Dünyam".into(),
            host: "203.0.113.10".into(),
            tunnel_port: 28765,
            game_port: 25565,
            proto: LanProto::Tcp,
            key: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 32]),
        };
        let code = encode_invite(&p).unwrap();
        assert!(code.starts_with("sieve-lan://"));
        let back = decode_invite(&code).unwrap();
        assert_eq!(back.name, p.name);
        assert_eq!(back.host, p.host);
        assert_eq!(back.game_port, 25565);
        assert_eq!(back.proto, LanProto::Tcp);
    }

    #[tokio::test]
    async fn encrypted_tcp_virtual_lan_roundtrip_and_wrong_key_rejected() {
        // 1. Mock local game server on an ephemeral port
        let game_srv = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let game_port = game_srv.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = game_srv.accept().await.unwrap();
            let mut buf = [0u8; 11];
            s.read_exact(&mut buf).await.unwrap();
            assert_eq!(&buf, b"HELLO-CRAFT");
            s.write_all(b"WELCOME-LAN").await.unwrap();
        });

        // 2. Start Host encrypted tunnel on ephemeral port
        let tunnel_srv = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tunnel_port = tunnel_srv.local_addr().unwrap().port();
        let secret = [42u8; 32];
        let (stop_tx, stop_rx) = watch::channel(false);
        let peers = Arc::new(AtomicUsize::new(0));
        let total = Arc::new(AtomicU64::new(0));
        let btx = Arc::new(AtomicU64::new(0));
        let brx = Arc::new(AtomicU64::new(0));
        tokio::spawn(host_accept_loop(
            tunnel_srv,
            secret,
            game_port,
            LanProto::Tcp,
            peers.clone(),
            total.clone(),
            btx.clone(),
            brx.clone(),
            stop_rx.clone(),
        ));

        // 3. Wrong key must be rejected
        let mut rogue = TcpStream::connect(("127.0.0.1", tunnel_port)).await.unwrap();
        let bad_res = client_handshake(&mut rogue, &[99u8; 32], LanProto::Tcp).await;
        assert!(bad_res.is_err());

        // 4. Guest local listener -> encrypted tunnel -> Host -> Game server
        let guest_srv = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let guest_local_port = guest_srv.local_addr().unwrap().port();
        tokio::spawn(guest_tcp_loop(
            guest_srv,
            "127.0.0.1".into(),
            tunnel_port,
            secret,
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicU64::new(0)),
            stop_rx,
        ));

        let mut player = TcpStream::connect(("127.0.0.1", guest_local_port))
            .await
            .unwrap();
        player.write_all(b"HELLO-CRAFT").await.unwrap();
        let mut reply = [0u8; 11];
        player.read_exact(&mut reply).await.unwrap();
        assert_eq!(&reply, b"WELCOME-LAN");

        let _ = stop_tx.send(true);
    }
}
