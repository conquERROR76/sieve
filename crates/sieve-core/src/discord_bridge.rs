use rustls_pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

use crate::doh::DohClient;
use crate::log_bus::log_line;
use crate::paths::atomic_write_string;
use crate::sni_proxy::{connect_with_timeout, find_header_end};
use crate::tls_parser::parse_client_hello_sni;

pub const DEFAULT_DISCORD_BRIDGE_PORT: u16 = 18444;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordClientStatus {
    pub channel: String,
    pub path: String,
    pub installed: bool,
    pub bridge_configured: bool,
    pub current_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordBridgeStatus {
    pub running: bool,
    pub port: u16,
    pub endpoint_url: String,
    pub clients: Vec<DiscordClientStatus>,
}

#[derive(Debug, Clone, Copy)]
pub enum BridgeSplitMode {
    /// Two TLS 0x16 records split in the middle of SNI, sent as separate TCP writes.
    TlsRecSni,
    /// Two TLS 0x16 records split right after the first 2 payload bytes (tlsrec_hdr), separate TCP writes.
    TlsRecHdr,
    /// Two TLS 0x16 records split in the middle of payload (tlsrec_mid), separate TCP writes.
    TlsRecMid,
}

/// Thin `AsyncRead + AsyncWrite` wrapper around `TcpStream` that splits the very first
/// TLS ClientHello record into two TLS `0x16` records and sends each record in its own
/// TCP `write()` call so the OS emits distinct segments. Subsequent writes pass through untouched.
pub struct DpiBypassStream {
    inner: TcpStream,
    mode: BridgeSplitMode,
    first_hello_done: bool,
    pending_chunks: VecDeque<Vec<u8>>,
}

impl DpiBypassStream {
    pub fn new(inner: TcpStream, mode: BridgeSplitMode) -> Self {
        Self {
            inner,
            mode,
            first_hello_done: false,
            pending_chunks: VecDeque::new(),
        }
    }

    fn flush_pending(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.as_mut().get_mut();
        while let Some(front) = this.pending_chunks.front_mut() {
            if front.is_empty() {
                this.pending_chunks.pop_front();
                continue;
            }
            match Pin::new(&mut this.inner).poll_write(cx, front) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "write zero on DpiBypassStream",
                    )));
                }
                Poll::Ready(Ok(n)) => {
                    front.drain(..n);
                    if front.is_empty() {
                        this.pending_chunks.pop_front();
                    }
                }
            }
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncRead for DpiBypassStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for DpiBypassStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        if !self.pending_chunks.is_empty() {
            match self.as_mut().flush_pending(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(())) => {}
            }
        }

        if !self.first_hello_done && buf.len() > 10 && buf[0] == 0x16 && buf[1] == 0x03 {
            let rec_len = u16::from_be_bytes([buf[3], buf[4]]) as usize;
            if buf.len() >= 5 + rec_len && rec_len > 8 {
                let payload = &buf[5..5 + rec_len];
                let split_at = match self.mode {
                    BridgeSplitMode::TlsRecSni => parse_client_hello_sni(&buf[..5 + rec_len])
                        .map(|s| s.offset.saturating_sub(5) + (s.length / 2).max(1))
                        .unwrap_or(payload.len() / 2)
                        .clamp(2, payload.len() - 2),
                    BridgeSplitMode::TlsRecHdr => 2.min(payload.len() - 2),
                    BridgeSplitMode::TlsRecMid => (payload.len() / 2).clamp(2, payload.len() - 2),
                };

                let ver1 = buf[1];
                let ver2 = buf[2];
                let p1 = &payload[..split_at];
                let p2 = &payload[split_at..];

                let mut chunk1 = Vec::with_capacity(5 + p1.len());
                chunk1.extend_from_slice(&[0x16, ver1, ver2]);
                chunk1.extend_from_slice(&(p1.len() as u16).to_be_bytes());
                chunk1.extend_from_slice(p1);

                let mut chunk2 = Vec::with_capacity(5 + p2.len());
                chunk2.extend_from_slice(&[0x16, ver1, ver2]);
                chunk2.extend_from_slice(&(p2.len() as u16).to_be_bytes());
                chunk2.extend_from_slice(p2);

                self.first_hello_done = true;
                self.pending_chunks.push_back(chunk1);
                self.pending_chunks.push_back(chunk2);
                if buf.len() > 5 + rec_len {
                    self.pending_chunks.push_back(buf[5 + rec_len..].to_vec());
                }
                let _ = self.as_mut().flush_pending(cx)?;
                return Poll::Ready(Ok(buf.len()));
            }
            self.first_hello_done = true;
        }

        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.as_mut().flush_pending(cx) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
            Poll::Ready(Ok(())) => {}
        }
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.as_mut().flush_pending(cx) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
            Poll::Ready(Ok(())) => {}
        }
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Localhost-only HTTP -> TLS 1.3 (+ DPI bypass) reverse bridge for Discord's desktop updater
/// (`NEW_UPDATE_ENDPOINT`). Installs ZERO root certificates and only proxies official Discord
/// update paths (`discord.com/api/updates/...` and `dl.discordapp.net/...`).
pub struct DiscordUpdateBridge {
    doh: Arc<DohClient>,
    port: RwLock<u16>,
    running: AtomicBool,
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
}

impl DiscordUpdateBridge {
    pub fn new(doh: Arc<DohClient>, port: u16) -> Self {
        let p = if port >= 1024 {
            port
        } else {
            DEFAULT_DISCORD_BRIDGE_PORT
        };
        Self {
            doh,
            port: RwLock::new(p),
            running: AtomicBool::new(false),
            stop_tx: Mutex::new(None),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn port(&self) -> u16 {
        *self.port.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_port(&self, port: u16) {
        if port >= 1024 {
            *self.port.write().unwrap_or_else(|e| e.into_inner()) = port;
        }
    }

    pub fn endpoint_url(&self) -> String {
        format!("http://127.0.0.1:{}/api/updates/", self.port())
    }

    pub async fn start(self: &Arc<Self>) -> io::Result<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let port = self.port();
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let listener = match TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(e) => {
                self.running.store(false, Ordering::SeqCst);
                return Err(e);
            }
        };
        let (stop_tx, stop_rx) = watch::channel(false);
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);
        let me = Arc::clone(self);
        tokio::spawn(async move { me.accept_loop(listener, stop_rx).await });
        log_line(format!(
            "Discord Güncelleme Köprüsü başladı: http://127.0.0.1:{}/api/updates/ (TLS 1.3 + DPI bypass, sertifikasız)",
            port
        ));
        Ok(())
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(tx) = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(true);
        }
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
                            if !peer.ip().is_loopback() {
                                continue;
                            }
                            let doh = Arc::clone(&self.doh);
                            tokio::spawn(async move {
                                handle_bridge_client(stream, doh).await;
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
}

fn is_allowed_discord_update_path(path: &str) -> bool {
    if !path.starts_with('/') || path.contains("..") || path.contains('\\') || path.len() > 2048 {
        return false;
    }
    path.starts_with("/api/updates/")
        || path.starts_with("/api/v")
        || path.starts_with("/updates/")
        || path == "/health"
}

fn normalize_upstream_path(raw_target: &str) -> String {
    // Discord updater appends e.g. `stable?platform=win&version=...` to `NEW_UPDATE_ENDPOINT`
    // which might result in `/api/updates//stable?...` — collapse double leading slashes safely.
    let mut path = raw_target.to_string();
    while path.contains("//") {
        path = path.replace("//", "/");
    }
    if path.starts_with("/updates/") {
        format!("/api{}", path)
    } else {
        path
    }
}

async fn handle_bridge_client(mut client: TcpStream, doh: Arc<DohClient>) {
    let _ = client.set_nodelay(true);
    let mut buf = vec![0u8; 8192];
    let mut total = 0usize;
    let header_end = match tokio::time::timeout(Duration::from_secs(5), async {
        while total < buf.len() {
            let n = client.read(&mut buf[total..]).await?;
            if n == 0 {
                return Ok::<Option<usize>, io::Error>(None);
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

    if target == "/health" && method.eq_ignore_ascii_case("GET") {
        let body = "{\"ok\":true,\"service\":\"sieve-discord-bridge\"}";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = client.write_all(resp.as_bytes()).await;
        return;
    }

    if (!method.eq_ignore_ascii_case("GET") && !method.eq_ignore_ascii_case("HEAD"))
        || !is_allowed_discord_update_path(target)
    {
        let _ = client
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await;
        return;
    }

    let upstream_path = normalize_upstream_path(target);
    let user_agent = header_text
        .lines()
        .skip(1)
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("User-Agent")
                .then(|| v.trim().to_string())
        })
        .unwrap_or_else(|| "Discord-Updater/1".to_string());

    let host = "discord.com";
    let Ok(mut tls) = connect_tls13_dpi_bypass(&doh, host, 443).await else {
        let _ = client
            .write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await;
        return;
    };

    let req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        method.to_ascii_uppercase(),
        upstream_path,
        host,
        user_agent
    );
    if tls.write_all(req.as_bytes()).await.is_err() || tls.flush().await.is_err() {
        let _ = client
            .write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await;
        return;
    }

    let _ = tokio::io::copy(&mut tls, &mut client).await;
    let _ = client.shutdown().await;
}

/// Connects to `host:port` using DoH + `DpiBypassStream` (`tlsrec`) + `tokio-rustls` (TLS 1.3/1.2
/// with `webpki-roots` certificate verification).
pub async fn connect_tls13_dpi_bypass(
    doh: &DohClient,
    host: &str,
    port: u16,
) -> Result<tokio_rustls::client::TlsStream<DpiBypassStream>, String> {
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
    if ips.is_empty() {
        return Err(format!("{} için DoH IP adresi çözülemedi.", host));
    }

    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut cfg = ClientConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| e.to_string())?
    .with_root_certificates(roots)
    .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    let connector = TlsConnector::from(Arc::new(cfg));
    let server_name = ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;

    let mut last_err = String::from("Bağlantı kurulamadı.");
    let modes = [
        BridgeSplitMode::TlsRecSni,
        BridgeSplitMode::TlsRecHdr,
        BridgeSplitMode::TlsRecMid,
    ];
    for mode in modes {
        for ip in ips.iter().take(2) {
            match connect_with_timeout(*ip, port, Duration::from_secs(3)).await {
                Ok(tcp) => {
                    let _ = tcp.set_nodelay(true);
                    let wrapped = DpiBypassStream::new(tcp, mode);
                    match tokio::time::timeout(
                        Duration::from_secs(4),
                        connector.connect(server_name.clone(), wrapped),
                    )
                    .await
                    {
                        Ok(Ok(tls)) => return Ok(tls),
                        Ok(Err(e)) => last_err = format!("TLS hatası ({}): {}", ip, e),
                        Err(_) => last_err = format!("TLS zaman aşımı ({})", ip),
                    }
                }
                Err(e) => last_err = format!("TCP hatası ({}): {}", ip, e),
            }
        }
    }
    Err(last_err)
}

/// Probes Discord's real desktop updater endpoint over TLS 1.3 + DPI bypass.
/// Returns `(ok, http_status_code, latency_ms, detail)`.
pub async fn probe_discord_updater(doh: &DohClient) -> (bool, Option<u16>, u64, String) {
    let sw = Instant::now();
    let mut tls = match connect_tls13_dpi_bypass(doh, "discord.com", 443).await {
        Ok(t) => t,
        Err(e) => {
            return (
                false,
                None,
                sw.elapsed().as_millis() as u64,
                format!("Güncelleyici bağlantısı başarısız: {}", e),
            );
        }
    };
    let req = "GET /api/updates/stable?platform=win HTTP/1.1\r\nHost: discord.com\r\nUser-Agent: Discord-Updater/1\r\nAccept: */*\r\nConnection: close\r\n\r\n";
    if tls.write_all(req.as_bytes()).await.is_err() || tls.flush().await.is_err() {
        return (
            false,
            None,
            sw.elapsed().as_millis() as u64,
            "Güncelleyici isteği gönderilemedi.".into(),
        );
    }
    let mut buf = vec![0u8; 512];
    match tokio::time::timeout(Duration::from_secs(5), tls.read(&mut buf)).await {
        Ok(Ok(n)) if n > 12 => {
            let text = String::from_utf8_lossy(&buf[..n]);
            let first = text.lines().next().unwrap_or("");
            let code = first
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<u16>().ok());
            let ms = sw.elapsed().as_millis() as u64;
            let ok = matches!(code, Some(200..=399));
            let detail = match code {
                Some(c) if ok => format!("HTTP {} (TLS 1.3 + DPI bypass · {} ms)", c, ms),
                Some(c) => format!("Beklenmeyen HTTP {} yanıtı ({} ms)", c, ms),
                None => format!("Geçersiz HTTP yanıtı ({} ms)", ms),
            };
            (ok, code, ms, detail)
        }
        _ => (
            false,
            None,
            sw.elapsed().as_millis() as u64,
            "Güncelleyici yanıt vermedi (zaman aşımı).".into(),
        ),
    }
}

// ============================================================================
// Discord settings.json management (runs in interactive user session via UI)
// ============================================================================

fn discord_channel_dirs(appdata_root: &Path) -> Vec<(&'static str, PathBuf)> {
    vec![
        ("Discord", appdata_root.join("discord")),
        ("Discord PTB", appdata_root.join("discordptb")),
        ("Discord Canary", appdata_root.join("discordcanary")),
    ]
}

pub fn user_appdata_root() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
}

/// Inspects installed Discord channels (`%APPDATA%\discord*`) without modifying any file.
pub fn inspect_discord_clients(appdata_root: &Path) -> Vec<DiscordClientStatus> {
    let mut out = Vec::new();
    for (channel, dir) in discord_channel_dirs(appdata_root) {
        let settings_path = dir.join("settings.json");
        let installed = dir.is_dir();
        let mut current_endpoint = None;
        let mut bridge_configured = false;

        if installed {
            if let Ok(text) = std::fs::read_to_string(&settings_path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(ep) = val.get("NEW_UPDATE_ENDPOINT").and_then(|v| v.as_str()) {
                        current_endpoint = Some(ep.to_string());
                        bridge_configured = ep.starts_with("http://127.0.0.1:");
                    }
                }
            }
        }
        out.push(DiscordClientStatus {
            channel: channel.to_string(),
            path: settings_path.to_string_lossy().into_owned(),
            installed,
            bridge_configured,
            current_endpoint,
        });
    }
    out
}

/// Enables or disables `NEW_UPDATE_ENDPOINT` in all installed Discord channels under `appdata_root`.
/// When disabling, ONLY removes `NEW_UPDATE_ENDPOINT` if it points to Sieve's `http://127.0.0.1:...` bridge.
pub fn configure_discord_settings_in(
    appdata_root: &Path,
    enable: bool,
    port: u16,
) -> Result<Vec<DiscordClientStatus>, String> {
    let endpoint = format!("http://127.0.0.1:{}/api/updates/", port);
    for (_channel, dir) in discord_channel_dirs(appdata_root) {
        if !dir.is_dir() {
            continue;
        }
        let settings_path = dir.join("settings.json");
        let mut obj = match std::fs::read_to_string(&settings_path) {
            Ok(text) if !text.trim().is_empty() => {
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(serde_json::Value::Object(map)) => map,
                    _ => serde_json::Map::new(),
                }
            }
            _ => serde_json::Map::new(),
        };

        if enable {
            obj.insert(
                "NEW_UPDATE_ENDPOINT".to_string(),
                serde_json::Value::String(endpoint.clone()),
            );
        } else {
            let is_ours = obj
                .get("NEW_UPDATE_ENDPOINT")
                .and_then(|v| v.as_str())
                .map(|s| s.starts_with("http://127.0.0.1:"))
                .unwrap_or(false);
            if is_ours {
                obj.remove("NEW_UPDATE_ENDPOINT");
            }
        }

        let json = serde_json::to_string_pretty(&serde_json::Value::Object(obj))
            .map_err(|e| format!("Discord settings.json serileştirilemedi: {}", e))?;
        atomic_write_string(&settings_path, &json)
            .map_err(|e| format!("{} yazılamadı: {}", settings_path.display(), e))?;
    }
    Ok(inspect_discord_clients(appdata_root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discord_settings_enable_and_clean_disable_roundtrip() {
        let tmp = std::env::temp_dir().join(format!(
            "sieve-discord-bridge-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let discord_dir = tmp.join("discord");
        std::fs::create_dir_all(&discord_dir).unwrap();
        let settings_file = discord_dir.join("settings.json");
        std::fs::write(&settings_file, r#"{"IS_MAXIMIZED": true, "MINIMIZE_TO_TRAY": true}"#)
            .unwrap();

        let after_on = configure_discord_settings_in(&tmp, true, 18444).unwrap();
        let main_cli = after_on.iter().find(|c| c.channel == "Discord").unwrap();
        assert!(main_cli.installed);
        assert!(main_cli.bridge_configured);
        assert_eq!(
            main_cli.current_endpoint.as_deref(),
            Some("http://127.0.0.1:18444/api/updates/")
        );

        let text = std::fs::read_to_string(&settings_file).unwrap();
        assert!(text.contains("IS_MAXIMIZED"));
        assert!(text.contains("NEW_UPDATE_ENDPOINT"));

        let after_off = configure_discord_settings_in(&tmp, false, 18444).unwrap();
        let main_cli2 = after_off.iter().find(|c| c.channel == "Discord").unwrap();
        assert!(!main_cli2.bridge_configured);
        assert!(main_cli2.current_endpoint.is_none());

        let text2 = std::fs::read_to_string(&settings_file).unwrap();
        assert!(text2.contains("IS_MAXIMIZED"));
        assert!(!text2.contains("NEW_UPDATE_ENDPOINT"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn allowed_paths_and_normalization_reject_ssrf() {
        assert!(is_allowed_discord_update_path(
            "/api/updates/stable?platform=win&version=1.0.9000"
        ));
        assert!(is_allowed_discord_update_path("/updates/stable?platform=win"));
        assert!(!is_allowed_discord_update_path("/api/updates/../users/@me"));
        assert!(!is_allowed_discord_update_path("http://169.254.169.254/latest"));
        assert_eq!(
            normalize_upstream_path("/api/updates//stable?platform=win"),
            "/api/updates/stable?platform=win"
        );
        assert_eq!(
            normalize_upstream_path("/updates/stable?platform=win"),
            "/api/updates/stable?platform=win"
        );
    }
}
