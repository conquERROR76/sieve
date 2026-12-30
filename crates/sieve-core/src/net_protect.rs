//! Optional OS socket-protection hook (used on Android `VpnService.protect(fd)` so
//! outbound TCP/UDP/DoH/DoT sockets bypass VPN routing tables even under Android 15
//! Lockdown / ColorOS / carrier IPv6-only networks). Zero-overhead no-op on Windows.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Duration;
use tokio::net::{TcpSocket, TcpStream, UdpSocket};

pub type SocketProtectorFn = fn(i32) -> bool;

static PROTECTOR: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

/// Registers (or clears with `None`) a process-wide callback invoked on raw socket FDs
/// immediately before `connect()` / `send_to()`.
pub fn set_socket_protector(cb: Option<SocketProtectorFn>) {
    let ptr = match cb {
        Some(f) => f as *mut (),
        None => std::ptr::null_mut(),
    };
    PROTECTOR.store(ptr, Ordering::SeqCst);
}

#[inline]
pub fn has_socket_protector() -> bool {
    !PROTECTOR.load(Ordering::Acquire).is_null()
}

/// Calls the registered socket protector on a raw Unix file descriptor.
#[cfg(unix)]
#[inline]
pub fn protect_raw_fd(fd: i32) -> bool {
    let ptr = PROTECTOR.load(Ordering::Acquire);
    if ptr.is_null() {
        return true;
    }
    let f: SocketProtectorFn = unsafe { std::mem::transmute(ptr) };
    f(fd)
}

#[cfg(not(unix))]
#[inline]
pub fn protect_raw_fd(_fd: i32) -> bool {
    true
}

#[cfg(unix)]
pub fn protect_udp_socket(sock: &UdpSocket) -> bool {
    use std::os::unix::io::AsRawFd;
    protect_raw_fd(sock.as_raw_fd())
}

#[cfg(not(unix))]
pub fn protect_udp_socket(_sock: &UdpSocket) -> bool {
    true
}

/// Connects a TCP socket to `addr` with `timeout`, invoking `protect_raw_fd` before
/// `connect()` when a protector is registered.
pub async fn connect_protected_tcp(addr: SocketAddr, timeout: Duration) -> std::io::Result<TcpStream> {
    let sock = match addr {
        SocketAddr::V4(_) => TcpSocket::new_v4()?,
        SocketAddr::V6(_) => TcpSocket::new_v6()?,
    };
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let _ = protect_raw_fd(sock.as_raw_fd());
    }
    match tokio::time::timeout(timeout, sock.connect(addr)).await {
        Ok(res) => res,
        Err(_) => Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "connect timeout",
        )),
    }
}

/// Same as [`connect_protected_tcp`] for a host name or IP literal; tries every resolved address.
pub async fn connect_protected_host(host: &str, port: u16, timeout: Duration) -> std::io::Result<TcpStream> {
    let attempt = async {
        let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "host has no address");
        for addr in tokio::net::lookup_host((host, port)).await? {
            match connect_protected_tcp(addr, timeout).await {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    };
    tokio::time::timeout(timeout, attempt)
        .await
        .unwrap_or_else(|_| Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timeout")))
}

/// Binds a UDP socket on `bind_addr` and invokes `protect_raw_fd` immediately after creation.
pub async fn bind_protected_udp(bind_addr: &str) -> std::io::Result<UdpSocket> {
    let sock = UdpSocket::bind(bind_addr).await?;
    let _ = protect_udp_socket(&sock);
    Ok(sock)
}
