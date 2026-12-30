use base64::Engine as _;
use rustls_pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

use crate::doh::DohClient;
use crate::log_bus::log_line;
use crate::sni_proxy::{connect_with_timeout, sanitize_log_host};
use crate::tls_parser::build_tls13_client_hello;

const TUNNEL_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlessSecurity {
    None,
    Tls,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlessTransport {
    Tcp,
    WebSocket { path: String, host: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlessUri {
    pub uuid_bytes: [u8; 16],
    pub host: String,
    pub port: u16,
    pub security: VlessSecurity,
    pub sni: String,
    pub transport: VlessTransport,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayTestResult {
    pub ok: bool,
    pub protocol: String,
    pub latency_ms: u64,
    pub detail: String,
}

/// Parses a `vless://<uuid>@<host>:<port>?...#label` URI.
/// Supports `security=tls` (default) / `security=none`, `type=tcp` (default) / `type=ws`.
pub fn parse_vless_uri(raw: &str) -> Result<VlessUri, String> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("vless://")
        .ok_or_else(|| "VLESS adresi 'vless://' ile başlamalıdır.".to_string())?;

    let (before_frag, frag) = match rest.split_once('#') {
        Some((a, b)) => (a, percent_decode(b)),
        None => (rest, String::new()),
    };
    let (authority, query) = match before_frag.split_once('?') {
        Some((a, b)) => (a, b),
        None => (before_frag, ""),
    };

    let (uuid_str, hostport) = authority
        .split_once('@')
        .ok_or_else(|| "VLESS adresinde 'uuid@sunucu:port' biçimi eksik.".to_string())?;
    let parsed_uuid = uuid::Uuid::parse_str(uuid_str.trim())
        .map_err(|_| "VLESS UUID geçersiz (standart 36 karakterlik UUID bekleniyor).".to_string())?;
    let hostport = hostport.trim_end_matches('/');
    let (host, port) = parse_host_port_strict(hostport, 443)?;
    if host.is_empty()
        || host
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("VLESS sunucu adresi geçersiz veya boş.".into());
    }

    let params = parse_query_params(query);
    let security_str = params
        .get("security")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "tls".to_string());
    let security = match security_str.as_str() {
        "" | "tls" => VlessSecurity::Tls,
        "none" => VlessSecurity::None,
        "reality" => {
            return Err(
                "VLESS+Reality şu an desteklenmiyor (Faz 2). Şimdilik 'security=tls' (TCP veya WebSocket), 'https://', 'http://' veya 'socks5://' kullanabilirsiniz."
                    .into(),
            );
        }
        other => {
            return Err(format!(
                "Desteklenmeyen VLESS güvenlik modu: '{}'. 'tls' veya 'none' kullanın.",
                other
            ));
        }
    };

    if let Some(enc) = params.get("encryption") {
        let e = enc.to_ascii_lowercase();
        if !e.is_empty() && e != "none" {
            return Err(format!("Desteklenmeyen VLESS encryption: '{}'.", enc));
        }
    }

    let sni = params
        .get("sni")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| host.clone());
    if sni.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("VLESS SNI değeri geçersiz karakter içeriyor.".into());
    }

    let net_type = params
        .get("type")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "tcp".to_string());
    let transport = match net_type.as_str() {
        "" | "tcp" | "raw" => VlessTransport::Tcp,
        "ws" | "websocket" => {
            let mut path = params
                .get("path")
                .cloned()
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| "/".to_string());
            if !path.starts_with('/') {
                path.insert(0, '/');
            }
            if path.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err("VLESS WebSocket path geçersiz kontrol/boşluk karakteri içeriyor.".into());
            }
            let ws_host = params
                .get("host")
                .filter(|h| !h.is_empty())
                .cloned()
                .unwrap_or_else(|| sni.clone());
            if ws_host.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err("VLESS WebSocket Host geçersiz kontrol/boşluk karakteri içeriyor.".into());
            }
            VlessTransport::WebSocket {
                path,
                host: ws_host,
            }
        }
        other => {
            return Err(format!(
                "Desteklenmeyen VLESS taşıma türü: '{}'. 'tcp' veya 'ws' kullanın.",
                other
            ));
        }
    };

    Ok(VlessUri {
        uuid_bytes: *parsed_uuid.as_bytes(),
        host,
        port,
        security,
        sni,
        transport,
        label: frag,
    })
}

/// Builds a VLESS v0 request header for `target_host:target_port` (`cmd`: `0x01` TCP, `0x02` UDP).
pub fn build_vless_request_header_cmd(
    uuid_bytes: &[u8; 16],
    cmd: u8,
    target_host: &str,
    target_port: u16,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(32 + target_host.len());
    out.push(0x00); // VLESS version 0
    out.extend_from_slice(uuid_bytes);
    out.push(0x00); // addons length = 0
    out.push(cmd); // command: 0x01 TCP, 0x02 UDP
    out.extend_from_slice(&target_port.to_be_bytes());

    if let Ok(ip) = target_host.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                out.push(0x01); // ATYP IPv4
                out.extend_from_slice(&v4.octets());
            }
            IpAddr::V6(v6) => {
                out.push(0x03); // ATYP IPv6
                out.extend_from_slice(&v6.octets());
            }
        }
    } else {
        let hb = target_host.as_bytes();
        if hb.is_empty() || hb.len() > 255 {
            return Err("Geçersiz hedef alan adı uzunluğu.".into());
        }
        out.push(0x02); // ATYP Domain
        out.push(hb.len() as u8);
        out.extend_from_slice(hb);
    }
    Ok(out)
}

/// Builds a VLESS v0 TCP request header for `target_host:target_port`.
pub fn build_vless_request_header(
    uuid_bytes: &[u8; 16],
    target_host: &str,
    target_port: u16,
) -> Result<Vec<u8>, String> {
    build_vless_request_header_cmd(uuid_bytes, 0x01, target_host, target_port)
}

/// Returns true if the BYO tunnel URL supports native UDP relaying (VLESS CMD=0x02 or SOCKS5 UDP ASSOCIATE).
pub fn supports_udp_tunnel(raw_url: &str) -> bool {
    let t = raw_url.trim();
    t.starts_with("vless://") || t.starts_with("socks5://")
}

fn build_tls_connector(alpn_http11_only: bool) -> Arc<TlsConnector> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut cfg = ClientConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("rustls versions")
    .with_root_certificates(roots)
    .with_no_client_auth();
    if alpn_http11_only {
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    }
    Arc::new(TlsConnector::from(Arc::new(cfg)))
}

pub(crate) async fn connect_upstream_tcp(host: &str, port: u16, doh: &DohClient) -> Option<TcpStream> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        let s = connect_with_timeout(ip, port, TUNNEL_TIMEOUT).await.ok()?;
        let _ = s.set_nodelay(true);
        return Some(s);
    }
    // Try DoH first so campus/ISP DNS poisoning can't hijack the user's tunnel server
    let mut ips: Vec<IpAddr> = doh
        .resolve_a(host, false)
        .await
        .into_iter()
        .map(IpAddr::V4)
        .collect();
    if ips.is_empty() {
        ips = doh
            .resolve_aaaa(host, false)
            .await
            .into_iter()
            .map(IpAddr::V6)
            .collect();
    }
    for ip in ips.iter().take(2) {
        if let Ok(s) = connect_with_timeout(*ip, port, TUNNEL_TIMEOUT).await {
            let _ = s.set_nodelay(true);
            return Some(s);
        }
    }
    // Fallback to OS resolver (e.g. localhost or private VPS hostname)
    if let Ok(s) = crate::net_protect::connect_protected_host(host, port, TUNNEL_TIMEOUT).await {
        let _ = s.set_nodelay(true);
        return Some(s);
    }
    None
}

/// Connects to an upstream `https://[user:pass@]host:port` proxy (TLS + HTTP CONNECT) and relays traffic.
pub async fn relay_via_https_proxy<S>(
    client: &mut S,
    raw_url: &str,
    target_host: &str,
    target_port: u16,
    initial_bytes: &[u8],
    doh: &DohClient,
    self_proxy_port: u16,
) -> bool
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    if target_host
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    let Some(rest) = raw_url.trim().strip_prefix("https://") else {
        return false;
    };
    let (auth, hostport) = split_user_pass(rest.trim_end_matches('/'));
    let Ok((rhost, rport)) = parse_host_port_strict(hostport, 443) else {
        return false;
    };
    if rhost.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    if is_self_proxy(&rhost, rport, self_proxy_port) {
        return false;
    }
    let Some(tcp) = connect_upstream_tcp(&rhost, rport, doh).await else {
        return false;
    };
    let Ok(server_name) = ServerName::try_from(rhost.clone()) else {
        return false;
    };
    let connector = build_tls_connector(true);
    let Ok(Ok(mut tls)) =
        tokio::time::timeout(TUNNEL_TIMEOUT, connector.connect(server_name, tcp)).await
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
        let u = percent_decode(user);
        let p = percent_decode(pass);
        let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", u, p));
        req.push_str(&format!("Proxy-Authorization: Basic {}\r\n", token));
    }
    req.push_str("\r\n");

    if tls.write_all(req.as_bytes()).await.is_err() || tls.flush().await.is_err() {
        return false;
    }
    let mut hdr = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    let ok_hdr = tokio::time::timeout(TUNNEL_TIMEOUT, async {
        while hdr.len() < 4096 {
            let n = tls.read(&mut byte).await?;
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
    if !initial_bytes.is_empty() && tls.write_all(initial_bytes).await.is_err() {
        return false;
    }
    log_line(format!(
        "TÜNEL RELAY (HTTPS): {}",
        sanitize_log_host(target_host)
    ));
    let _ = tokio::io::copy_bidirectional_with_sizes(client, &mut tls, 16384, 65536).await;
    true
}

/// Connects to an upstream `vless://` server (TLS or plain, TCP or WebSocket) and relays traffic.
pub async fn relay_via_vless<C>(
    client: &mut C,
    raw_url: &str,
    target_host: &str,
    target_port: u16,
    initial_bytes: &[u8],
    doh: &DohClient,
    self_proxy_port: u16,
) -> bool
where
    C: AsyncRead + AsyncWrite + Unpin + Send,
{
    let Ok(cfg) = parse_vless_uri(raw_url) else {
        return false;
    };
    if is_self_proxy(&cfg.host, cfg.port, self_proxy_port) {
        return false;
    }
    let Ok(vless_hdr) = build_vless_request_header(&cfg.uuid_bytes, target_host, target_port) else {
        return false;
    };
    let Some(tcp) = connect_upstream_tcp(&cfg.host, cfg.port, doh).await else {
        return false;
    };

    let mut first_payload = Vec::with_capacity(vless_hdr.len() + initial_bytes.len());
    first_payload.extend_from_slice(&vless_hdr);
    first_payload.extend_from_slice(initial_bytes);

    match cfg.security {
        VlessSecurity::Tls => {
            let Ok(server_name) = ServerName::try_from(cfg.sni.clone()) else {
                return false;
            };
            let is_ws = matches!(cfg.transport, VlessTransport::WebSocket { .. });
            let connector = build_tls_connector(is_ws);
            let Ok(Ok(tls)) =
                tokio::time::timeout(TUNNEL_TIMEOUT, connector.connect(server_name, tcp)).await
            else {
                return false;
            };
            log_line(format!(
                "TÜNEL RELAY (VLESS-TLS{}): {}",
                if is_ws { "/WS" } else { "" },
                sanitize_log_host(target_host)
            ));
            run_vless_over_stream(client, tls, &cfg.transport, &first_payload).await
        }
        VlessSecurity::None => {
            log_line(format!(
                "TÜNEL RELAY (VLESS): {}",
                sanitize_log_host(target_host)
            ));
            run_vless_over_stream(client, tcp, &cfg.transport, &first_payload).await
        }
    }
}

async fn run_vless_over_stream<C, S>(
    client: &mut C,
    mut upstream: S,
    transport: &VlessTransport,
    first_payload: &[u8],
) -> bool
where
    C: AsyncRead + AsyncWrite + Unpin + Send,
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    match transport {
        VlessTransport::Tcp => {
            if upstream.write_all(first_payload).await.is_err() || upstream.flush().await.is_err() {
                return false;
            }
            // VLESS response header is stripped lazily on the first server->client read
            let (mut c_r, mut c_w) = tokio::io::split(client);
            let (mut u_r, mut u_w) = tokio::io::split(upstream);

            let c2u = async {
                let res = tokio::io::copy(&mut c_r, &mut u_w).await;
                let _ = u_w.shutdown().await;
                res
            };
            let u2c = async {
                let mut resp_hdr = [0u8; 2];
                u_r.read_exact(&mut resp_hdr).await?;
                if resp_hdr[0] != 0x00 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Invalid VLESS response version",
                    ));
                }
                let addon_len = resp_hdr[1] as usize;
                if addon_len > 0 {
                    let mut skip = vec![0u8; addon_len];
                    u_r.read_exact(&mut skip).await?;
                }
                let res = tokio::io::copy(&mut u_r, &mut c_w).await;
                let _ = c_w.shutdown().await;
                res
            };
            let _ = tokio::join!(c2u, u2c);
            true
        }
        VlessTransport::WebSocket { path, host } => {
            if !ws_client_handshake(&mut upstream, host, path).await {
                return false;
            }
            if ws_write_frame(&mut upstream, 0x02, first_payload)
                .await
                .is_err()
            {
                return false;
            }
            ws_vless_bridge(client, upstream).await;
            true
        }
    }
}

async fn ws_client_handshake<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    host: &str,
    path: &str,
) -> bool {
    let mut key_raw = [0u8; 16];
    let _ = getrandom::getrandom(&mut key_raw);
    let key_b64 = base64::engine::general_purpose::STANDARD.encode(key_raw);
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\nUser-Agent: Mozilla/5.0\r\n\r\n",
        path, host, key_b64
    );
    if stream.write_all(req.as_bytes()).await.is_err() || stream.flush().await.is_err() {
        return false;
    }
    let mut hdr = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    let ok = tokio::time::timeout(TUNNEL_TIMEOUT, async {
        while hdr.len() < 4096 {
            let n = stream.read(&mut byte).await?;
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
    if !matches!(ok, Ok(Ok(true))) {
        return false;
    }
    let text = String::from_utf8_lossy(&hdr);
    let first_line = text.lines().next().unwrap_or("");
    first_line.contains(" 101 ")
}

async fn ws_write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    opcode: u8,
    payload: &[u8],
) -> std::io::Result<()> {
    let mut mask = [0u8; 4];
    let _ = getrandom::getrandom(&mut mask);

    let mut hdr = Vec::with_capacity(14);
    hdr.push(0x80 | (opcode & 0x0F)); // FIN + opcode
    let len = payload.len();
    if len < 126 {
        hdr.push(0x80 | (len as u8));
    } else if len <= 65535 {
        hdr.push(0x80 | 126);
        hdr.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        hdr.push(0x80 | 127);
        hdr.extend_from_slice(&(len as u64).to_be_bytes());
    }
    hdr.extend_from_slice(&mask);

    let mut masked = Vec::with_capacity(len);
    for (i, &b) in payload.iter().enumerate() {
        masked.push(b ^ mask[i & 3]);
    }
    writer.write_all(&hdr).await?;
    if !masked.is_empty() {
        writer.write_all(&masked).await?;
    }
    writer.flush().await
}

async fn ws_read_frame<R: AsyncRead + Unpin>(reader: &mut R) -> std::io::Result<(u8, Vec<u8>)> {
    let mut h2 = [0u8; 2];
    reader.read_exact(&mut h2).await?;
    let opcode = h2[0] & 0x0F;
    let masked = (h2[1] & 0x80) != 0;
    let mut len = (h2[1] & 0x7F) as usize;
    if len == 126 {
        let mut ext = [0u8; 2];
        reader.read_exact(&mut ext).await?;
        len = u16::from_be_bytes(ext) as usize;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        reader.read_exact(&mut ext).await?;
        let l64 = u64::from_be_bytes(ext);
        if l64 > 4 * 1024 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "WS frame too large",
            ));
        }
        len = l64 as usize;
    }
    let mut mask = [0u8; 4];
    if masked {
        reader.read_exact(&mut mask).await?;
    }
    let mut payload = vec![0u8; len];
    if len > 0 {
        reader.read_exact(&mut payload).await?;
        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i & 3];
            }
        }
    }
    Ok((opcode, payload))
}

async fn ws_vless_bridge<C, S>(
    client: &mut C,
    upstream: S,
) where
    C: AsyncRead + AsyncWrite + Unpin + Send,
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut c_r, mut c_w) = tokio::io::split(client);
    let (mut u_r, mut u_w) = tokio::io::split(upstream);

    let c2u = async {
        let mut buf = vec![0u8; 16384];
        loop {
            match c_r.read(&mut buf).await {
                Ok(0) | Err(_) => {
                    let _ = ws_write_frame(&mut u_w, 0x08, &[]).await;
                    let _ = u_w.shutdown().await;
                    break;
                }
                Ok(n) => {
                    if ws_write_frame(&mut u_w, 0x02, &buf[..n]).await.is_err() {
                        break;
                    }
                }
            }
        }
    };

    let u2c = async {
        let mut header_stripped = false;
        let mut pending = Vec::new();
        loop {
            let Ok((opcode, data)) = ws_read_frame(&mut u_r).await else {
                break;
            };
            match opcode {
                0x00 | 0x01 | 0x02 => {
                    if !header_stripped {
                        pending.extend_from_slice(&data);
                        if pending.len() < 2 {
                            continue;
                        }
                        if pending[0] != 0x00 {
                            break;
                        }
                        let addon_len = pending[1] as usize;
                        if pending.len() < 2 + addon_len {
                            continue;
                        }
                        let rest = &pending[2 + addon_len..];
                        if !rest.is_empty() && c_w.write_all(rest).await.is_err() {
                            break;
                        }
                        pending.clear();
                        header_stripped = true;
                    } else if !data.is_empty() && c_w.write_all(&data).await.is_err() {
                        break;
                    }
                }
                0x08 => break,       // Close
                0x09 | 0x0A => {}    // Ping/Pong ignored cleanly
                _ => {}
            }
        }
        let _ = c_w.shutdown().await;
    };

    let _ = tokio::join!(c2u, u2c);
}

/// Active end-to-end connectivity test for any supported relay URL (`vless://`, `https://`, `http://`, `socks5://`).
/// Performs a real TLS ClientHello -> ServerHello (`0x16`) handshake to `example.com:443` through the relay.
pub async fn test_relay_connection(
    raw_url: &str,
    doh: &DohClient,
    self_proxy_port: u16,
) -> RelayTestResult {
    let url = raw_url.trim();
    let proto = if url.starts_with("vless://") {
        if let Err(e) = parse_vless_uri(url) {
            return RelayTestResult {
                ok: false,
                protocol: "VLESS".into(),
                latency_ms: 0,
                detail: e,
            };
        }
        "VLESS"
    } else if url.starts_with("https://") {
        "HTTPS"
    } else if url.starts_with("http://") {
        "HTTP"
    } else if url.starts_with("socks5://") {
        "SOCKS5"
    } else {
        return RelayTestResult {
            ok: false,
            protocol: "Bilinmiyor".into(),
            latency_ms: 0,
            detail: "Adres 'vless://', 'https://', 'http://' veya 'socks5://' ile başlamalıdır."
                .into(),
        };
    };

    let sw = Instant::now();
    // Create a local loopback pair so we can reuse the exact production `relay_via_fallback` path!
    let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
        return RelayTestResult {
            ok: false,
            protocol: proto.into(),
            latency_ms: 0,
            detail: "Yerel test soketi açılamadı.".into(),
        };
    };
    let Ok(addr) = listener.local_addr() else {
        return RelayTestResult {
            ok: false,
            protocol: proto.into(),
            latency_ms: 0,
            detail: "Yerel test adresi alınamadı.".into(),
        };
    };

    let (probe_hello, _, _) = build_tls13_client_hello("example.com");
    let relay_cfg = crate::config::FallbackRelayConfig {
        enabled: true,
        url: url.to_string(),
        routing_mode: crate::config::RelayRoutingMode::BlockedOnly,
    };

    let client_fut = async move {
        let mut s = TcpStream::connect(addr).await.ok()?;
        let mut buf = [0u8; 64];
        match tokio::time::timeout(Duration::from_secs(7), s.read(&mut buf)).await {
            Ok(Ok(n)) if n >= 6 && buf[0] == 0x16 && buf[1] == 0x03 => Some(true),
            _ => Some(false),
        }
    };

    let server_fut = async move {
        if let Ok((mut peer, _)) = listener.accept().await {
            let _ = crate::connect_proxy::relay_via_fallback(
                &mut peer,
                &relay_cfg,
                "example.com",
                443,
                &probe_hello,
                doh,
                self_proxy_port,
            )
            .await;
        }
    };

    let ok = tokio::select! {
        res = client_fut => res.unwrap_or(false),
        _ = server_fut => false,
    };
    let latency_ms = sw.elapsed().as_millis() as u64;

    if ok {
        RelayTestResult {
            ok: true,
            protocol: proto.into(),
            latency_ms,
            detail: format!(
                "{} tüneli doğrulandı (TLS ServerHello alındı · {} ms).",
                proto, latency_ms
            ),
        }
    } else {
        RelayTestResult {
            ok: false,
            protocol: proto.into(),
            latency_ms,
            detail: format!(
                "{} tüneline bağlanılamadı veya uzak sunucu yanıt vermedi ({} ms). Adres, port, UUID ve güvenlik ayarlarını kontrol edin.",
                proto, latency_ms
            ),
        }
    }
}

/// Relays a single UDP flow (fixed destination `dst_ip:dst_port`) over VLESS v0 UDP (`CMD=0x02`).
/// Each UDP datagram is length-prefixed with a 2-byte big-endian length over the VLESS TCP/TLS/WS stream,
/// allowing games and voice chat to traverse port-443-only campus (Eduroam) firewalls!
pub async fn relay_udp_via_vless(
    raw_url: &str,
    dst_ip: IpAddr,
    dst_port: u16,
    mut to_remote: tokio::sync::mpsc::Receiver<Vec<u8>>,
    from_remote: tokio::sync::mpsc::Sender<Vec<u8>>,
    doh: &DohClient,
    self_proxy_port: u16,
) -> bool {
    let Ok(cfg) = parse_vless_uri(raw_url) else {
        return false;
    };
    if is_self_proxy(&cfg.host, cfg.port, self_proxy_port) {
        return false;
    }
    let dst_str = dst_ip.to_string();
    let Ok(vless_hdr) = build_vless_request_header_cmd(&cfg.uuid_bytes, 0x02, &dst_str, dst_port)
    else {
        return false;
    };
    let Some(tcp) = connect_upstream_tcp(&cfg.host, cfg.port, doh).await else {
        return false;
    };

    let (mut local_side, mut tunnel_side) = tokio::io::duplex(65536);
    let bridge = tokio::spawn(async move {
        let (mut r, mut w) = tokio::io::split(&mut local_side);
        let idle = Duration::from_secs(45);
        let send_task = async {
            loop {
                match tokio::time::timeout(idle, to_remote.recv()).await {
                    Ok(Some(pkt)) => {
                        if pkt.len() > u16::MAX as usize {
                            continue;
                        }
                        let len_be = (pkt.len() as u16).to_be_bytes();
                        if w.write_all(&len_be).await.is_err()
                            || w.write_all(&pkt).await.is_err()
                            || w.flush().await.is_err()
                        {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            let _ = w.shutdown().await;
        };
        let recv_task = async {
            let mut len_buf = [0u8; 2];
            loop {
                match tokio::time::timeout(idle, r.read_exact(&mut len_buf)).await {
                    Ok(Ok(_)) => {
                        let n = u16::from_be_bytes(len_buf) as usize;
                        if n == 0 || n > 65507 {
                            break;
                        }
                        let mut body = vec![0u8; n];
                        if r.read_exact(&mut body).await.is_err() {
                            break;
                        }
                        if from_remote.send(body).await.is_err() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        };
        tokio::select! {
            _ = send_task => {},
            _ = recv_task => {},
        }
    });

    let ok = match cfg.security {
        VlessSecurity::Tls => {
            if let Ok(server_name) = ServerName::try_from(cfg.sni.clone()) {
                let is_ws = matches!(cfg.transport, VlessTransport::WebSocket { .. });
                let connector = build_tls_connector(is_ws);
                if let Ok(Ok(tls)) =
                    tokio::time::timeout(TUNNEL_TIMEOUT, connector.connect(server_name, tcp)).await
                {
                    run_vless_over_stream(&mut tunnel_side, tls, &cfg.transport, &vless_hdr).await
                } else {
                    false
                }
            } else {
                false
            }
        }
        VlessSecurity::None => {
            run_vless_over_stream(&mut tunnel_side, tcp, &cfg.transport, &vless_hdr).await
        }
    };
    drop(tunnel_side);
    bridge.abort();
    ok
}

/// Relays UDP datagrams through an upstream `socks5://[user:pass@]host:port` server using RFC 1928 UDP ASSOCIATE.
pub async fn relay_udp_via_socks5(
    raw_url: &str,
    mut to_remote: tokio::sync::mpsc::Receiver<(IpAddr, u16, Vec<u8>)>,
    from_remote: tokio::sync::mpsc::Sender<(IpAddr, u16, Vec<u8>)>,
    doh: &DohClient,
    self_proxy_port: u16,
) -> bool {
    let Some(rest) = raw_url.trim().strip_prefix("socks5://") else {
        return false;
    };
    let (auth, hostport) = split_user_pass(rest.trim_end_matches('/'));
    let Ok((rhost, rport)) = parse_host_port_strict(hostport, 1080) else {
        return false;
    };
    if is_self_proxy(&rhost, rport, self_proxy_port) {
        return false;
    }
    let Some(mut ctrl) = connect_upstream_tcp(&rhost, rport, doh).await else {
        return false;
    };
    let peer_ip = ctrl.peer_addr().ok().map(|sa| sa.ip());

    // 1. Greeting
    let greet: Vec<u8> = if auth.is_some() {
        vec![0x05, 0x02, 0x00, 0x02]
    } else {
        vec![0x05, 0x01, 0x00]
    };
    if ctrl.write_all(&greet).await.is_err() {
        return false;
    }
    let mut choice = [0u8; 2];
    if !matches!(
        tokio::time::timeout(TUNNEL_TIMEOUT, ctrl.read_exact(&mut choice)).await,
        Ok(Ok(_))
    ) || choice[0] != 0x05
    {
        return false;
    }
    if choice[1] == 0x02 {
        let Some((u, p)) = auth else {
            return false;
        };
        let ub = percent_decode(u).into_bytes();
        let pb = percent_decode(p).into_bytes();
        if ub.len() > 255 || pb.len() > 255 {
            return false;
        }
        let mut msg = Vec::with_capacity(3 + ub.len() + pb.len());
        msg.push(0x01);
        msg.push(ub.len() as u8);
        msg.extend_from_slice(&ub);
        msg.push(pb.len() as u8);
        msg.extend_from_slice(&pb);
        if ctrl.write_all(&msg).await.is_err() {
            return false;
        }
        let mut auth_resp = [0u8; 2];
        if !matches!(
            tokio::time::timeout(TUNNEL_TIMEOUT, ctrl.read_exact(&mut auth_resp)).await,
            Ok(Ok(_))
        ) || auth_resp[1] != 0x00
        {
            return false;
        }
    } else if choice[1] != 0x00 {
        return false;
    }

    // 2. UDP ASSOCIATE (0x03) with 0.0.0.0:0
    let req = [0x05, 0x03, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
    if ctrl.write_all(&req).await.is_err() {
        return false;
    }
    let mut rep = [0u8; 4];
    if !matches!(
        tokio::time::timeout(TUNNEL_TIMEOUT, ctrl.read_exact(&mut rep)).await,
        Ok(Ok(_))
    ) || rep[0] != 0x05
        || rep[1] != 0x00
    {
        return false;
    }
    let bnd_ip: IpAddr = match rep[3] {
        0x01 => {
            let mut b = [0u8; 4];
            if ctrl.read_exact(&mut b).await.is_err() {
                return false;
            }
            IpAddr::V4(std::net::Ipv4Addr::from(b))
        }
        0x04 => {
            let mut b = [0u8; 16];
            if ctrl.read_exact(&mut b).await.is_err() {
                return false;
            }
            IpAddr::V6(std::net::Ipv6Addr::from(b))
        }
        0x03 => {
            let mut l = [0u8; 1];
            if ctrl.read_exact(&mut l).await.is_err() {
                return false;
            }
            let mut d = vec![0u8; l[0] as usize];
            if ctrl.read_exact(&mut d).await.is_err() {
                return false;
            }
            peer_ip.unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
        }
        _ => return false,
    };
    let mut port_b = [0u8; 2];
    if ctrl.read_exact(&mut port_b).await.is_err() {
        return false;
    }
    let bnd_port = u16::from_be_bytes(port_b);
    if bnd_port == 0 {
        return false;
    }
    let relay_ip = if bnd_ip.is_unspecified() {
        match peer_ip {
            Some(ip) => ip,
            None => return false,
        }
    } else {
        bnd_ip
    };
    let relay_addr = std::net::SocketAddr::new(relay_ip, bnd_port);
    let bind_addr = if relay_addr.is_ipv6() {
        "[::]:0"
    } else {
        "0.0.0.0:0"
    };
    let Ok(udp) = crate::net_protect::bind_protected_udp(bind_addr).await else {
        return false;
    };

    let idle = Duration::from_secs(45);
    let mut recv_buf = vec![0u8; 4096];
    let mut ctrl_buf = [0u8; 16];
    loop {
        tokio::select! {
            // Keep TCP control connection alive; exit if server closes it
            c = ctrl.read(&mut ctrl_buf) => {
                if matches!(c, Ok(0) | Err(_)) {
                    break;
                }
            }
            msg = tokio::time::timeout(idle, to_remote.recv()) => {
                match msg {
                    Ok(Some((dst_ip, dst_port, payload))) => {
                        let mut frame = Vec::with_capacity(22 + payload.len());
                        frame.extend_from_slice(&[0x00, 0x00, 0x00]); // RSV, FRAG=0
                        match dst_ip {
                            IpAddr::V4(v4) => {
                                frame.push(0x01);
                                frame.extend_from_slice(&v4.octets());
                            }
                            IpAddr::V6(v6) => {
                                frame.push(0x04);
                                frame.extend_from_slice(&v6.octets());
                            }
                        }
                        frame.extend_from_slice(&dst_port.to_be_bytes());
                        frame.extend_from_slice(&payload);
                        let _ = udp.send_to(&frame, relay_addr).await;
                    }
                    _ => break,
                }
            }
            res = udp.recv_from(&mut recv_buf) => {
                match res {
                    // Only the relay may answer; anyone else could inject packets into the flow.
                    Ok((n, from)) if from.ip().to_canonical() == relay_addr.ip().to_canonical()
                        && n >= 10 && recv_buf[2] == 0x00 => {
                        let (src_ip, hdr_len) = match recv_buf[3] {
                            0x01 if n >= 10 => {
                                let ip = IpAddr::V4(std::net::Ipv4Addr::new(
                                    recv_buf[4], recv_buf[5], recv_buf[6], recv_buf[7],
                                ));
                                (ip, 10)
                            }
                            0x04 if n >= 22 => {
                                let mut b = [0u8; 16];
                                b.copy_from_slice(&recv_buf[4..20]);
                                (IpAddr::V6(std::net::Ipv6Addr::from(b)), 22)
                            }
                            _ => continue,
                        };
                        let src_port = u16::from_be_bytes([recv_buf[hdr_len - 2], recv_buf[hdr_len - 1]]);
                        let data = recv_buf[hdr_len..n].to_vec();
                        if from_remote.send((src_ip, src_port, data)).await.is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        }
    }
    true
}

fn split_user_pass(authority: &str) -> (Option<(&str, &str)>, &str) {
    if let Some((creds, host)) = authority.rsplit_once('@') {
        if let Some((u, p)) = creds.split_once(':') {
            return (Some((u, p)), host);
        }
    }
    (None, authority)
}

fn parse_host_port_strict(input: &str, default_port: u16) -> Result<(String, u16), String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Sunucu adresi boş.".into());
    }
    if let Some(rest) = s.strip_prefix('[') {
        let Some((host, tail)) = rest.split_once(']') else {
            return Err("Geçersiz IPv6 adresi.".into());
        };
        let port = if let Some(p) = tail.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| "Geçersiz port numarası.".to_string())?
        } else {
            default_port
        };
        return Ok((host.to_ascii_lowercase(), port));
    }
    if let Some((h, p)) = s.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Ok((h.to_ascii_lowercase(), port));
        }
    }
    Ok((s.to_ascii_lowercase(), default_port))
}

fn parse_query_params(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        map.insert(percent_decode(k).to_ascii_lowercase(), percent_decode(v));
    }
    map
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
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

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn is_self_proxy(rhost: &str, rport: u16, self_proxy_port: u16) -> bool {
    let h = rhost
        .trim()
        .trim_matches(|c| c == '[' || c == ']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let is_local = h == "localhost"
        || h.ends_with(".localhost")
        || h.parse::<IpAddr>()
            .map(|ip| ip.is_loopback() || ip.is_unspecified())
            .unwrap_or(false);
    is_local && ((self_proxy_port > 0 && rport == self_proxy_port) || matches!(rport, 53 | 80 | 443))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn parse_vless_tcp_and_ws_uris() {
        let u1 = parse_vless_uri(
            "vless://11111111-2222-3333-4444-555555555555@relay.example.com:443?security=tls&sni=cdn.example.com&type=tcp#Eduroam",
        )
        .unwrap();
        assert_eq!(u1.host, "relay.example.com");
        assert_eq!(u1.port, 443);
        assert_eq!(u1.sni, "cdn.example.com");
        assert_eq!(u1.security, VlessSecurity::Tls);
        assert_eq!(u1.transport, VlessTransport::Tcp);
        assert_eq!(u1.label, "Eduroam");

        let u2 = parse_vless_uri(
            "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?security=tls&type=ws&path=%2Fws%2Fvless&host=ws.example.com",
        )
        .unwrap();
        assert_eq!(
            u2.transport,
            VlessTransport::WebSocket {
                path: "/ws/vless".into(),
                host: "ws.example.com".into()
            }
        );

        assert!(parse_vless_uri(
            "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?security=reality"
        )
        .is_err());
        assert!(parse_vless_uri("vless://not-a-uuid@1.2.3.4:443").is_err());
        // Reject CRLF / HTTP header injection in WebSocket path, host, and SNI
        assert!(parse_vless_uri(
            "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?type=ws&path=%2Fws%0D%0AX-Injected:%201"
        )
        .is_err());
        assert!(parse_vless_uri(
            "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?type=ws&host=evil.com%0D%0AX-Evil:%201"
        )
        .is_err());
        assert!(parse_vless_uri(
            "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?sni=evil.com%0A"
        )
        .is_err());
    }

    #[test]
    fn vless_header_encodes_domain_ipv4_ipv6() {
        let uuid = [0xAB; 16];
        let hdr = build_vless_request_header(&uuid, "discord.com", 443).unwrap();
        assert_eq!(hdr[0], 0x00);
        assert_eq!(&hdr[1..17], &uuid);
        assert_eq!(hdr[17], 0x00); // addons len
        assert_eq!(hdr[18], 0x01); // TCP
        assert_eq!(&hdr[19..21], &443u16.to_be_bytes());
        assert_eq!(hdr[21], 0x02); // domain
        assert_eq!(hdr[22], 11);
        assert_eq!(&hdr[23..], b"discord.com");

        let hdr4 = build_vless_request_header(&uuid, "1.1.1.1", 80).unwrap();
        assert_eq!(hdr4[21], 0x01);
        assert_eq!(&hdr4[22..26], &[1, 1, 1, 1]);
    }

    #[tokio::test]
    async fn vless_plain_tcp_roundtrip_over_loopback() {
        let vless_server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let vless_addr = vless_server.local_addr().unwrap();

        let srv_task = tokio::spawn(async move {
            let (mut sock, _) = vless_server.accept().await.unwrap();
            let mut hdr = [0u8; 23];
            sock.read_exact(&mut hdr).await.unwrap();
            assert_eq!(hdr[0], 0x00);
            assert_eq!(hdr[18], 0x01);
            let dlen = hdr[22] as usize;
            let mut dom = vec![0u8; dlen];
            sock.read_exact(&mut dom).await.unwrap();
            assert_eq!(dom, b"example.com");

            let mut ping = [0u8; 4];
            sock.read_exact(&mut ping).await.unwrap();
            assert_eq!(&ping, b"PING");

            // Send VLESS response header (version 0, addon_len 0) + PONG
            sock.write_all(&[0x00, 0x00]).await.unwrap();
            sock.write_all(b"PONG").await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let pair_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let pair_addr = pair_listener.local_addr().unwrap();
        let doh = DohClient::default();
        let url = format!(
            "vless://11111111-2222-3333-4444-555555555555@127.0.0.1:{}?security=none&type=tcp",
            vless_addr.port()
        );

        let client_task = tokio::spawn(async move {
            let mut c = TcpStream::connect(pair_addr).await.unwrap();
            let mut resp = [0u8; 4];
            c.read_exact(&mut resp).await.unwrap();
            resp
        });

        let (mut peer, _) = pair_listener.accept().await.unwrap();
        let ok = relay_via_vless(&mut peer, &url, "example.com", 443, b"PING", &doh, 8080).await;
        assert!(ok);
        let resp = client_task.await.unwrap();
        assert_eq!(&resp, b"PONG");
        srv_task.await.unwrap();
    }
}
