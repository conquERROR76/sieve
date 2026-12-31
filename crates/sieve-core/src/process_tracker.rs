use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

const TCP_TABLE_CACHE_TTL: Duration = Duration::from_millis(150);
const PID_NAME_CACHE_TTL: Duration = Duration::from_secs(30);
const MAX_TRAFFIC_EVENTS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppTrafficEvent {
    pub seq: u64,
    pub time: String,
    pub app: String,
    pub domain: String,
    pub port: u16,
    pub action: String, // "bypass" | "relay" | "direct" | "excluded" | "failed"
    pub detail: String,
}

type TcpOwnerCache = (Instant, HashMap<(IpAddr, u16, u16), u32>);

/// Pure Win32 loopback peer -> owning executable tracker (`GetExtendedTcpTable` + `QueryFullProcessImageNameW`).
/// Zero drivers, zero child shell processes.
pub struct ProcessTracker {
    tcp_cache: Mutex<TcpOwnerCache>,
    pid_cache: RwLock<HashMap<u32, (Instant, String)>>,
    excluded_apps: RwLock<HashSet<String>>,
    builtin_anticheat_enabled: AtomicBool,
    events: Mutex<VecDeque<AppTrafficEvent>>,
    next_seq: AtomicU64,
}

impl Default for ProcessTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessTracker {
    pub fn new() -> Self {
        Self {
            tcp_cache: Mutex::new((
                Instant::now() - Duration::from_secs(10),
                HashMap::new(),
            )),
            pid_cache: RwLock::new(HashMap::new()),
            excluded_apps: RwLock::new(HashSet::new()),
            builtin_anticheat_enabled: AtomicBool::new(true),
            events: Mutex::new(VecDeque::with_capacity(MAX_TRAFFIC_EVENTS)),
            next_seq: AtomicU64::new(1),
        }
    }

    pub fn set_builtin_anticheat_enabled(&self, enabled: bool) {
        self.builtin_anticheat_enabled
            .store(enabled, Ordering::Relaxed);
    }

    pub fn is_builtin_anticheat_enabled(&self) -> bool {
        self.builtin_anticheat_enabled.load(Ordering::Relaxed)
    }

    pub fn update_excluded_apps(&self, apps: &[String]) {
        let mut set = HashSet::new();
        for a in apps {
            let norm = normalize_exe_name(a);
            if !norm.is_empty() {
                set.insert(norm);
            }
        }
        *self.excluded_apps.write().unwrap_or_else(|e| e.into_inner()) = set;
    }

    pub fn is_app_excluded(&self, app_name: &str) -> bool {
        let norm = normalize_exe_name(app_name);
        if norm.is_empty() {
            return false;
        }
        if self.builtin_anticheat_enabled.load(Ordering::Relaxed)
            && is_builtin_anticheat_exe(&norm)
        {
            return true;
        }
        self.excluded_apps
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&norm)
    }

    pub fn record_event(
        &self,
        app: Option<&str>,
        domain: &str,
        port: u16,
        action: &str,
        detail: impl Into<String>,
    ) {
        let app_label = app
            .filter(|s| !s.is_empty())
            .unwrap_or("bilinmiyor")
            .to_string();
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let ev = AppTrafficEvent {
            seq,
            time: Local::now().format("%H:%M:%S").to_string(),
            app: app_label,
            domain: domain.to_string(),
            port,
            action: action.to_string(),
            detail: detail.into(),
        };
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_TRAFFIC_EVENTS {
            guard.pop_front();
        }
        guard.push_back(ev);
    }

    pub fn snapshot_events(&self) -> Vec<AppTrafficEvent> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .rev()
            .cloned()
            .collect()
    }

    pub fn clear_events(&self) {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Resolves a loopback TCP client peer address connecting to `server_port` to its owning `.exe` basename.
    pub fn lookup_peer(&self, peer: SocketAddr, server_port: u16) -> Option<String> {
        if !peer.ip().is_loopback() {
            return None;
        }
        #[cfg(windows)]
        {
            let pid = self.lookup_pid_win(peer.ip(), peer.port(), server_port)?;
            self.resolve_pid_name_win(pid)
        }
        #[cfg(not(windows))]
        {
            let _ = server_port;
            None
        }
    }

    #[cfg(windows)]
    fn lookup_pid_win(&self, ip: IpAddr, local_port: u16, remote_port: u16) -> Option<u32> {
        let key = (ip, local_port, remote_port);
        let mut guard = self.tcp_cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.0.elapsed() < TCP_TABLE_CACHE_TTL {
            if let Some(&pid) = guard.1.get(&key) {
                return Some(pid);
            }
        }
        // Always refresh immediately on a cache miss so newly-opened anti-cheat/game sockets never skip .exe exclusion.
        guard.1 = snapshot_loopback_tcp_owners();
        guard.0 = Instant::now();
        guard.1.get(&key).copied()
    }

    #[cfg(windows)]
    fn resolve_pid_name_win(&self, pid: u32) -> Option<String> {
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        {
            let guard = self.pid_cache.read().unwrap_or_else(|e| e.into_inner());
            if let Some((at, name)) = guard.get(&pid) {
                if at.elapsed() < PID_NAME_CACHE_TTL {
                    return Some(name.clone());
                }
            }
        }
        let name = query_process_exe_basename(pid)?;
        let mut guard = self.pid_cache.write().unwrap_or_else(|e| e.into_inner());
        if guard.len() > 1024 {
            guard.clear();
        }
        guard.insert(pid, (Instant::now(), name.clone()));
        Some(name)
    }
}

pub fn is_builtin_anticheat_exe(norm_lower: &str) -> bool {
    if crate::config::BUILTIN_ANTICHEAT_APPS
        .iter()
        .any(|&a| a == norm_lower)
    {
        return true;
    }
    // BattlEye per-game launchers follow the `<game>_BE.exe` naming convention.
    norm_lower.ends_with("_be.exe") && norm_lower.len() > "_be.exe".len()
}

pub fn normalize_exe_name(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let base = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_ascii_lowercase();
    base
}

#[cfg(windows)]
fn snapshot_loopback_tcp_owners() -> HashMap<(IpAddr, u16, u16), u32> {
    use std::net::{Ipv4Addr, Ipv6Addr};
    use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
        MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
    };
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

    let self_pid = std::process::id();
    let mut map = HashMap::new();

    // IPv4 table
    let mut size: u32 = 16 * 1024;
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    size = (buf.len() * 8) as u32;
    let mut ret = 0u32;
    for _ in 0..3 {
        ret = unsafe {
            GetExtendedTcpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut size,
                false,
                AF_INET.0 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if ret != ERROR_INSUFFICIENT_BUFFER.0 {
            break;
        }
        buf.resize((size as usize).div_ceil(8) + 8, 0);
        size = (buf.len() * 8) as u32;
    }
    if ret == 0 {
        let byte_len = buf.len() * std::mem::size_of::<u64>();
        let rows_offset = std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table);
        if byte_len >= rows_offset {
            let base = buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
            let count = unsafe { std::ptr::addr_of!((*base).dwNumEntries).read() } as usize;
            let max_rows =
                byte_len.saturating_sub(rows_offset) / std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
            let rows_ptr =
                unsafe { std::ptr::addr_of!((*base).table) as *const MIB_TCPROW_OWNER_PID };
            let rows = unsafe { std::slice::from_raw_parts(rows_ptr, count.min(max_rows)) };
            for row in rows {
                if row.dwOwningPid == self_pid || row.dwOwningPid == 0 {
                    continue;
                }
                let local_ip = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
                if !local_ip.is_loopback() {
                    continue;
                }
                let lport = u16::from_be(row.dwLocalPort as u16);
                let rport = u16::from_be(row.dwRemotePort as u16);
                if rport > 0 {
                    map.insert((IpAddr::V4(local_ip), lport, rport), row.dwOwningPid);
                }
            }
        }
    }

    // IPv6 table
    let mut size6: u32 = 16 * 1024;
    let mut buf6 = vec![0u64; (size6 as usize).div_ceil(8)];
    size6 = (buf6.len() * 8) as u32;
    let mut ret6 = 0u32;
    for _ in 0..3 {
        ret6 = unsafe {
            GetExtendedTcpTable(
                Some(buf6.as_mut_ptr() as *mut _),
                &mut size6,
                false,
                AF_INET6.0 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if ret6 != ERROR_INSUFFICIENT_BUFFER.0 {
            break;
        }
        buf6.resize((size6 as usize).div_ceil(8) + 8, 0);
        size6 = (buf6.len() * 8) as u32;
    }
    if ret6 == 0 {
        let byte_len6 = buf6.len() * std::mem::size_of::<u64>();
        let rows_offset6 = std::mem::offset_of!(MIB_TCP6TABLE_OWNER_PID, table);
        if byte_len6 >= rows_offset6 {
            let base6 = buf6.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID;
            let count6 = unsafe { std::ptr::addr_of!((*base6).dwNumEntries).read() } as usize;
            let max_rows6 = byte_len6.saturating_sub(rows_offset6)
                / std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>();
            let rows_ptr6 =
                unsafe { std::ptr::addr_of!((*base6).table) as *const MIB_TCP6ROW_OWNER_PID };
            let rows6 = unsafe { std::slice::from_raw_parts(rows_ptr6, count6.min(max_rows6)) };
            for row in rows6 {
                if row.dwOwningPid == self_pid || row.dwOwningPid == 0 {
                    continue;
                }
                let local_ip = Ipv6Addr::from(row.ucLocalAddr);
                if !local_ip.is_loopback() {
                    continue;
                }
                let lport = u16::from_be(row.dwLocalPort as u16);
                let rport = u16::from_be(row.dwRemotePort as u16);
                if rport > 0 {
                    map.insert((IpAddr::V6(local_ip), lport, rport), row.dwOwningPid);
                }
            }
        }
    }

    map
}

#[cfg(windows)]
fn query_process_exe_basename(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut full = None;
        for cap in [512usize, 2048, 4096] {
            let mut buf = vec![0u16; cap];
            let mut len = buf.len() as u32;
            match QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            ) {
                Ok(()) if len > 0 => {
                    full = Some(String::from_utf16_lossy(&buf[..len as usize]));
                    break;
                }
                Err(e) if (e.code().0 as u32 & 0xFFFF) == ERROR_INSUFFICIENT_BUFFER.0 => continue,
                _ => break,
            }
        }
        let _ = CloseHandle(handle);
        let name = normalize_exe_name(&full?);
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_excludes_app_names() {
        let t = ProcessTracker::new();
        t.update_excluded_apps(&[r"C:\Riot Games\VALORANT\vgc.exe".into(), "BankApp.EXE".into()]);
        assert!(t.is_app_excluded("vgc.exe"));
        assert!(t.is_app_excluded("VGC.EXE"));
        assert!(t.is_app_excluded("bankapp.exe"));
        assert!(!t.is_app_excluded("chrome.exe"));
    }

    #[test]
    fn builtin_anticheat_processes_excluded_automatically() {
        let t = ProcessTracker::new();
        // Even with empty custom excluded_apps, built-in anti-cheat processes are excluded.
        for exe in [
            "vgc.exe",
            "vgtray.exe",
            "LeagueClient.exe",
            "EasyAntiCheat_EOS.exe",
            "BEService_x64.exe",
            "RainbowSix_BE.exe",
            "faceitservice.exe",
            "EAAntiCheat.GameService.exe",
            "EAAntiCheat.GameServiceLauncher.exe",
            "steam.exe",
            "cs2.exe",
        ] {
            assert!(t.is_app_excluded(exe), "expected {exe} to be excluded");
        }
        assert!(!t.is_app_excluded("firefox.exe"));
        // Eduroam gaming mode temporarily disables built-in anti-cheat exclusion.
        t.set_builtin_anticheat_enabled(false);
        assert!(!t.is_app_excluded("vgc.exe"));
        assert!(!t.is_app_excluded("RainbowSix_BE.exe"));
    }
}
