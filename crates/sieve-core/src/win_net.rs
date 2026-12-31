use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Mutex, OnceLock};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS};
use winreg::RegKey;

use crate::log_bus::log_line;
use crate::paths::{atomic_write_string, AppPaths};

const VIRTUAL_KEYWORDS: &[&str] = &[
    "tailscale", "vmware", "vmnet", "virtual", "vethernet", "hyper-v",
    "wsl", "docker", "wireguard", "wintun", "tap", "tun", "zerotier",
    "loopback", "bluetooth", "warp", "cloudflare", "proton", "openvpn",
    "radmin", "hamachi", "teredo", "isatap", "npcap",
];

const CONFLICT_PROCESS_KEYWORDS: &[&str] = &[
    "goodbyedpi", "winws", "zapret", "emydpi", "byedpi", "spoofdpi", "dpiscord",
];

const FW_RULE_TCP: &str = "Sieve Hotspot Proxy (TCP)";
const FW_RULE_UDP: &str = "Sieve Hotspot DNS (UDP)";
const FW_RULE_LAN_TCP: &str = "Sieve LAN Proxy (TCP)";

static NET_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterDnsBackup {
    pub id: String,
    pub alias: String,
    pub description: String,
    pub ipv4_address: Option<String>,
    #[serde(default = "default_prefix_len")]
    pub prefix_len: u8,
    pub was_dhcp_v4: bool,
    pub original_v4_servers: Vec<String>,
    #[serde(default)]
    pub original_profile_v4_servers: Vec<String>,
    #[serde(default)]
    pub dhcp_v4_servers: Vec<String>,
    pub runtime_servers: Vec<String>,
    pub was_dhcp_v6: bool,
    pub original_v6_servers: Vec<String>,
    #[serde(default)]
    pub original_profile_v6_servers: Vec<String>,
    pub runtime_ipv6_servers: Vec<String>,
}

fn default_prefix_len() -> u8 {
    24
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DnsBackupState {
    pub active: bool,
    pub saved_at: String,
    pub adapters: Vec<AdapterDnsBackup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProxyBackupState {
    pub active: bool,
    pub saved_at: String,
    pub entries: HashMap<String, UserProxyBackup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserProxyBackup {
    pub auto_config_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AdapterScanResult {
    pub physical_adapters: Vec<AdapterDnsBackup>,
    pub skipped_adapters: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotspotClientInfo {
    pub ip: String,
    pub mac: String,
    #[serde(default)]
    pub requests: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotspotInterfaceInfo {
    pub active: bool,
    pub alias: Option<String>,
    pub ip: Option<String>,
    pub prefix_len: u8,
    pub lan_ip: Option<String>,
    pub lan_prefix_len: u8,
    pub client_count: usize,
    #[serde(default)]
    pub clients: Vec<HotspotClientInfo>,
}

#[repr(C)]
struct DnsInterfaceSettingsV1 {
    version: u32,
    flags: u64,
    domain: *mut u16,
    name_server: *mut u16,
    search_list: *mut u16,
    registration_enabled: u32,
    register_adapter_name: u32,
    enable_llmnr: u32,
    query_adapter_name: u32,
    profile_name_server: *mut u16,
}

const DNS_INTERFACE_SETTINGS_VERSION1: u32 = 0x0001;
const DNS_SETTING_IPV6: u64 = 0x0001;
const DNS_SETTING_NAMESERVER: u64 = 0x0002;
const DNS_SETTING_PROFILE_NAMESERVER: u64 = 0x0200;

#[cfg(windows)]
type FnSetInterfaceDnsSettings =
    unsafe extern "system" fn(windows::core::GUID, *const DnsInterfaceSettingsV1) -> u32;
#[cfg(windows)]
type FnFlushDns = unsafe extern "system" fn() -> u32;
#[cfg(windows)]
type FnDhcpNotifyConfigChange =
    unsafe extern "system" fn(*const u16, *const u16, i32, u32, u32, u32, u32) -> u32;

#[cfg(windows)]
static SET_DNS_FN: OnceLock<Option<FnSetInterfaceDnsSettings>> = OnceLock::new();
#[cfg(windows)]
static FLUSH_DNS_FN: OnceLock<Option<FnFlushDns>> = OnceLock::new();
#[cfg(windows)]
static DHCP_NOTIFY_FN: OnceLock<Option<FnDhcpNotifyConfigChange>> = OnceLock::new();

#[cfg(windows)]
fn get_set_dns_fn() -> Option<FnSetInterfaceDnsSettings> {
    *SET_DNS_FN.get_or_init(|| unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        let lib: Vec<u16> = "iphlpapi.dll\0".encode_utf16().collect();
        let hmod = LoadLibraryExW(PCWSTR(lib.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let proc = GetProcAddress(hmod, windows::core::s!("SetInterfaceDnsSettings"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, FnSetInterfaceDnsSettings>(proc))
    })
}

#[cfg(windows)]
fn get_flush_dns_fn() -> Option<FnFlushDns> {
    *FLUSH_DNS_FN.get_or_init(|| unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        let lib: Vec<u16> = "dnsapi.dll\0".encode_utf16().collect();
        let hmod = LoadLibraryExW(PCWSTR(lib.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let proc = GetProcAddress(hmod, windows::core::s!("DnsFlushResolverCache"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, FnFlushDns>(proc))
    })
}

#[cfg(windows)]
fn get_dhcp_notify_fn() -> Option<FnDhcpNotifyConfigChange> {
    *DHCP_NOTIFY_FN.get_or_init(|| unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        let lib: Vec<u16> = "dhcpcsvc.dll\0".encode_utf16().collect();
        let hmod = LoadLibraryExW(PCWSTR(lib.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let proc = GetProcAddress(hmod, windows::core::s!("DhcpNotifyConfigChange"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, FnDhcpNotifyConfigChange>(proc))
    })
}

pub fn scan_adapters() -> AdapterScanResult {
    #[cfg(windows)]
    {
        scan_adapters_win()
    }
    #[cfg(not(windows))]
    {
        AdapterScanResult::default()
    }
}

#[cfg(windows)]
fn scan_adapters_win() -> AdapterScanResult {
    use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{
        AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6,
    };

    const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
    const IF_TYPE_IEEE80211: u32 = 71;

    let mut result = AdapterScanResult::default();
    let mut buf_len: u32 = 32 * 1024;
    // Use Vec<u64> for guaranteed 8-byte alignment (fixes UB cast from Vec<u8>!)
    let mut buffer = vec![0u64; (buf_len as usize).div_ceil(8)];

    let flags = GAA_FLAG_INCLUDE_GATEWAYS;
    let mut status = 0u32;
    for _ in 0..3 {
        status = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut buf_len,
            )
        };
        if status != ERROR_BUFFER_OVERFLOW.0 {
            break;
        }
        let next_words = ((buf_len as usize).saturating_add(4096)).div_ceil(8);
        buffer.resize(next_words, 0);
        buf_len = (buffer.len() * 8) as u32;
    }
    if status != 0 {
        return result;
    }

    let mut ptr = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !ptr.is_null() {
        let aa = unsafe { &*ptr };
        ptr = aa.Next;

        if aa.OperStatus != IfOperStatusUp {
            continue;
        }

        let alias = unsafe { pwstr_to_string(aa.FriendlyName.0) };
        let desc = unsafe { pwstr_to_string(aa.Description.0) };
        let id = unsafe { cstr_to_string(aa.AdapterName.0) };
        let combined = format!("{} {}", alias, desc).to_ascii_lowercase();

        let is_eth_or_wifi = aa.IfType == IF_TYPE_ETHERNET_CSMACD || aa.IfType == IF_TYPE_IEEE80211;
        let is_virtual = VIRTUAL_KEYWORDS.iter().any(|kw| combined.contains(kw));

        let mut has_ipv4_gateway = false;
        let mut gw = aa.FirstGatewayAddress;
        while !gw.is_null() {
            let sa = unsafe { (*gw).Address.lpSockaddr };
            if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                let ip = Ipv4Addr::from(unsafe { sin.sin_addr.S_un.S_addr.to_ne_bytes() });
                if !ip.is_unspecified() {
                    has_ipv4_gateway = true;
                    break;
                }
            }
            gw = unsafe { (*gw).Next };
        }

        if !is_eth_or_wifi || is_virtual || !has_ipv4_gateway {
            let reason = if is_virtual {
                "sanal adaptör".to_string()
            } else if !is_eth_or_wifi {
                format!("tip {}", aa.IfType)
            } else {
                "ağ geçidi yok".to_string()
            };
            result.skipped_adapters.push(format!("{} ({})", alias, reason));
            continue;
        }

        let mut ipv4_addr = None;
        let mut prefix_len = 24u8;
        let mut ua = aa.FirstUnicastAddress;
        while !ua.is_null() {
            let sa = unsafe { (*ua).Address.lpSockaddr };
            if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                let ip = Ipv4Addr::from(unsafe { sin.sin_addr.S_un.S_addr.to_ne_bytes() });
                if !ip.is_loopback() {
                    ipv4_addr = Some(ip.to_string());
                    prefix_len = unsafe { (*ua).OnLinkPrefixLength };
                    break;
                }
            }
            ua = unsafe { (*ua).Next };
        }

        let mut runtime_v4 = Vec::new();
        let mut runtime_v6 = Vec::new();
        let mut dns = aa.FirstDnsServerAddress;
        while !dns.is_null() {
            let sa = unsafe { (*dns).Address.lpSockaddr };
            if !sa.is_null() {
                let family = unsafe { (*sa).sa_family };
                if family == AF_INET {
                    let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                    let ip = Ipv4Addr::from(unsafe { sin.sin_addr.S_un.S_addr.to_ne_bytes() });
                    let s = ip.to_string();
                    if !runtime_v4.contains(&s) {
                        runtime_v4.push(s);
                    }
                } else if family == AF_INET6 {
                    let sin6 = unsafe { &*(sa as *const SOCKADDR_IN6) };
                    let ip6 = Ipv6Addr::from(unsafe { sin6.sin6_addr.u.Byte });
                    let seg = ip6.segments();
                    if seg[0] != 0xFEC0 {
                        let s = ip6.to_string();
                        if !runtime_v6.contains(&s) {
                            runtime_v6.push(s);
                        }
                    }
                }
            }
            dns = unsafe { (*dns).Next };
        }

        let static_v4 = read_interface_reg_value(&id, false, "NameServer");
        let profile_v4 = read_interface_reg_value(&id, false, "ProfileNameServer");
        let dhcp_v4_raw = read_interface_reg_value(&id, false, "DhcpNameServer");
        let original_v4: Vec<String> = static_v4
            .split([',', ';', ' '])
            .filter_map(|p| p.trim().parse::<Ipv4Addr>().ok().map(|i| i.to_string()))
            .collect();
        let original_profile_v4: Vec<String> = profile_v4
            .split([',', ';', ' '])
            .filter_map(|p| p.trim().parse::<Ipv4Addr>().ok().map(|i| i.to_string()))
            .collect();
        let dhcp_v4_servers: Vec<String> = dhcp_v4_raw
            .split([',', ';', ' '])
            .filter_map(|p| p.trim().parse::<Ipv4Addr>().ok())
            .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
            .map(|i| i.to_string())
            .collect();
        let was_dhcp_v4 = original_v4.is_empty() && original_profile_v4.is_empty();

        let static_v6 = read_interface_reg_value(&id, true, "NameServer");
        let profile_v6 = read_interface_reg_value(&id, true, "ProfileNameServer");
        let original_v6: Vec<String> = static_v6
            .split([',', ';', ' '])
            .filter_map(|p| p.trim().parse::<Ipv6Addr>().ok().map(|i| i.to_string()))
            .collect();
        let original_profile_v6: Vec<String> = profile_v6
            .split([',', ';', ' '])
            .filter_map(|p| p.trim().parse::<Ipv6Addr>().ok().map(|i| i.to_string()))
            .collect();
        let was_dhcp_v6 = original_v6.is_empty() && original_profile_v6.is_empty();

        result.physical_adapters.push(AdapterDnsBackup {
            id,
            alias,
            description: desc,
            ipv4_address: ipv4_addr,
            prefix_len,
            was_dhcp_v4,
            original_v4_servers: original_v4,
            original_profile_v4_servers: original_profile_v4,
            dhcp_v4_servers,
            runtime_servers: runtime_v4,
            was_dhcp_v6,
            original_v6_servers: original_v6,
            original_profile_v6_servers: original_profile_v6,
            runtime_ipv6_servers: runtime_v6,
        });
    }

    result
}

pub fn detect_hotspot_adapter() -> HotspotInterfaceInfo {
    let first_phys = scan_adapters().physical_adapters.into_iter().next();
    let lan_ip = first_phys.as_ref().and_then(|a| a.ipv4_address.clone());
    let lan_prefix_len = first_phys.as_ref().map(|a| a.prefix_len).unwrap_or(24);

    #[cfg(windows)]
    {
        use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
        use windows::Win32::NetworkManagement::IpHelper::{
            GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
        };
        use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
        use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

        let scope_ip = read_ics_scope_address().unwrap_or_else(|| Ipv4Addr::new(192, 168, 137, 1));
        let mut buf_len: u32 = 32 * 1024;
        let mut buffer = vec![0u64; (buf_len as usize).div_ceil(8)];
        let mut status = 0u32;
        for _ in 0..3 {
            status = unsafe {
                GetAdaptersAddresses(
                    AF_INET.0 as u32,
                    Default::default(),
                    None,
                    Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                    &mut buf_len,
                )
            };
            if status != ERROR_BUFFER_OVERFLOW.0 {
                break;
            }
            let next_words = ((buf_len as usize).saturating_add(4096)).div_ceil(8);
            buffer.resize(next_words, 0);
            buf_len = (buffer.len() * 8) as u32;
        }
        if status == 0 {
            let mut ptr = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
            while !ptr.is_null() {
                let aa = unsafe { &*ptr };
                ptr = aa.Next;
                if aa.OperStatus != IfOperStatusUp {
                    continue;
                }
                let alias = unsafe { pwstr_to_string(aa.FriendlyName.0) };
                let desc = unsafe { pwstr_to_string(aa.Description.0) };
                let lower = format!("{} {}", alias, desc).to_lowercase();

                let mut ua = aa.FirstUnicastAddress;
                while !ua.is_null() {
                    let sa = unsafe { (*ua).Address.lpSockaddr };
                    if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                        let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                        let ip = Ipv4Addr::from(unsafe { sin.sin_addr.S_un.S_addr.to_ne_bytes() });
                        let prefix_len = unsafe { (*ua).OnLinkPrefixLength };
                        let is_ics_ip = ip == scope_ip
                            || (ip.octets()[0] == 192
                                && ip.octets()[1] == 168
                                && ip.octets()[2] == 137);
                        let is_wifi_direct =
                            lower.contains("wi-fi direct") || lower.contains("hosted network");

                        if is_ics_ip
                            || (is_wifi_direct && ip.octets()[0] == 192 && ip.octets()[1] == 168)
                        {
                            let clients = list_hotspot_arp_clients(ip);
                            return HotspotInterfaceInfo {
                                active: true,
                                alias: Some(alias),
                                ip: Some(ip.to_string()),
                                prefix_len,
                                lan_ip,
                                lan_prefix_len,
                                client_count: clients.len(),
                                clients,
                            };
                        }
                    }
                    ua = unsafe { (*ua).Next };
                }
            }
        }
    }

    HotspotInterfaceInfo {
        active: false,
        alias: None,
        ip: None,
        prefix_len: 24,
        lan_ip,
        lan_prefix_len,
        client_count: 0,
        clients: Vec::new(),
    }
}

#[cfg(windows)]
fn read_ics_scope_address() -> Option<Ipv4Addr> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters")
        .ok()?;
    let val: String = key.get_value("ScopeAddress").ok()?;
    val.trim().parse::<Ipv4Addr>().ok()
}

#[cfg(windows)]
fn list_hotspot_arp_clients(hotspot_ip: Ipv4Addr) -> Vec<HotspotClientInfo> {
    use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetIpNetTable, MIB_IPNETROW_LH, MIB_IPNETTABLE,
    };

    let target = hotspot_ip.octets();
    let mut size: u32 = 0;
    let _ = unsafe { GetIpNetTable(None, &mut size, false) };
    if size < std::mem::size_of::<u32>() as u32 {
        return Vec::new();
    }

    // Properly aligned Vec<u64> buffer with retry on ERROR_INSUFFICIENT_BUFFER and updated `size`
    let mut buf = vec![0u64; (size as usize).div_ceil(8).max(1)];
    size = (buf.len() * 8) as u32;
    let mut ret = 0u32;
    for _ in 0..3 {
        ret = unsafe {
            GetIpNetTable(
                Some(buf.as_mut_ptr() as *mut MIB_IPNETTABLE),
                &mut size,
                false,
            )
        };
        if ret != ERROR_INSUFFICIENT_BUFFER.0 {
            break;
        }
        buf.resize((size as usize).div_ceil(8) + 8, 0);
        size = (buf.len() * 8) as u32;
    }
    if ret != 0 {
        return Vec::new();
    }

    // Avoid creating &MIB_IPNETTABLE (which violates provenance / over-reads on empty tables).
    let byte_len = buf.len() * std::mem::size_of::<u64>();
    let rows_offset = std::mem::offset_of!(MIB_IPNETTABLE, table);
    if byte_len < rows_offset {
        return Vec::new();
    }
    let base = buf.as_ptr() as *const MIB_IPNETTABLE;
    let count = unsafe { std::ptr::addr_of!((*base).dwNumEntries).read() } as usize;
    let max_rows = byte_len.saturating_sub(rows_offset) / std::mem::size_of::<MIB_IPNETROW_LH>();
    let safe_count = count.min(max_rows);
    let rows_ptr = unsafe { std::ptr::addr_of!((*base).table) as *const MIB_IPNETROW_LH };
    let rows = unsafe { std::slice::from_raw_parts(rows_ptr, safe_count) };
    let mut clients = Vec::new();
    for row in rows {
        let ip_addr = Ipv4Addr::from(row.dwAddr.to_ne_bytes());
        let ip = ip_addr.octets();
        if ip[0] == target[0]
            && ip[1] == target[1]
            && ip[2] == target[2]
            && ip[3] != target[3]
            && ip[3] != 255
            && ip[3] != 0
            && unsafe { row.Anonymous.dwType } == 3
        {
            let mac_len = (row.dwPhysAddrLen as usize).min(6);
            let mac = if mac_len == 6 {
                format!(
                    "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                    row.bPhysAddr[0],
                    row.bPhysAddr[1],
                    row.bPhysAddr[2],
                    row.bPhysAddr[3],
                    row.bPhysAddr[4],
                    row.bPhysAddr[5]
                )
            } else {
                "-".to_string()
            };
            clients.push(HotspotClientInfo {
                ip: ip_addr.to_string(),
                mac,
                requests: 0,
            });
        }
    }
    clients
}

fn interface_subkey_path(interface_id: &str, ipv6: bool) -> String {
    if ipv6 {
        format!(
            r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces\{}",
            interface_id
        )
    } else {
        format!(
            r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{}",
            interface_id
        )
    }
}

fn interface_reg_exists(interface_id: &str, ipv6: bool) -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    hklm.open_subkey(interface_subkey_path(interface_id, ipv6))
        .is_ok()
}

fn read_interface_reg_value(interface_id: &str, ipv6: bool, value_name: &str) -> String {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(key) = hklm.open_subkey(interface_subkey_path(interface_id, ipv6)) else {
        return String::new();
    };
    key.get_value::<String, _>(value_name).unwrap_or_default()
}

fn write_interface_reg_value(
    interface_id: &str,
    ipv6: bool,
    value_name: &str,
    value: &str,
) -> Result<(), String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey_with_flags(
            interface_subkey_path(interface_id, ipv6),
            winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
        )
        .map_err(|e| format!("Registry arayüz anahtarı açılamadı ({}): {}", interface_id, e))?;
    key.set_value(value_name, &value)
        .map_err(|e| format!("Registry {} yazılamadı: {}", value_name, e))
}

/// Collects real DHCP-assigned IPv4 DNS servers from live physical adapters
/// (so captive portals like `wifi.gsb.gov.tr` always resolve even when static DNS is configured).
pub fn collect_dhcp_v4_dns() -> Vec<Ipv4Addr> {
    let scan = scan_adapters();
    let mut out = Vec::new();
    for ad in &scan.physical_adapters {
        for s in &ad.dhcp_v4_servers {
            if let Ok(ip) = s.parse::<Ipv4Addr>() {
                if !ip.is_loopback() && !ip.is_unspecified() && !out.contains(&ip) {
                    out.push(ip);
                }
            }
        }
    }
    if out.is_empty() {
        for ad in &scan.physical_adapters {
            for s in &ad.runtime_servers {
                if let Ok(ip) = s.parse::<Ipv4Addr>() {
                    if !ip.is_loopback() && !ip.is_unspecified() && !out.contains(&ip) {
                        out.push(ip);
                    }
                }
            }
        }
    }
    out
}

pub fn apply_local_dns(
    dns_v4_target: Ipv4Addr,
    enable_ipv6: bool,
) -> Result<Vec<Ipv4Addr>, String> {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let live_scan = scan_adapters();
    if live_scan.physical_adapters.is_empty() {
        return Err("Aktif fiziksel ağ adaptörü (Wi-Fi / Ethernet) bulunamadı.".into());
    }

    let mut state = load_dns_backup().unwrap_or_default();
    if !state.active || state.adapters.is_empty() {
        state = DnsBackupState {
            active: true,
            saved_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            adapters: live_scan.physical_adapters,
        };
    } else {
        // Reconcile backup against live adapters: drop unplugged GUIDs, add newly plugged ones
        let live_ids: Vec<String> = live_scan
            .physical_adapters
            .iter()
            .map(|a| a.id.clone())
            .collect();
        state.adapters.retain(|old| {
            live_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&old.id))
                || interface_reg_exists(&old.id, false)
        });
        // Only apply to currently-connected adapters below, and merge newly connected ones into backup
        for live in live_scan.physical_adapters {
            if !state
                .adapters
                .iter()
                .any(|old| old.id.eq_ignore_ascii_case(&live.id))
            {
                state.adapters.push(live);
            }
        }
        state.active = true;
    }
    save_dns_backup(&state)?;

    let mut upstreams = Vec::new();
    let target_v4_str = dns_v4_target.to_string();
    let adapters_snapshot = state.adapters.clone();
    let mut any_applied = false;

    for ad in &adapters_snapshot {
        for ip_str in &ad.dhcp_v4_servers {
            if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                if !ip.is_loopback() && !ip.is_unspecified() && !upstreams.contains(&ip) {
                    upstreams.push(ip);
                }
            }
        }
        let src = if !ad.runtime_servers.is_empty()
            && ad.runtime_servers.iter().any(|s| s != "127.0.0.1")
        {
            &ad.runtime_servers
        } else if !ad.original_profile_v4_servers.is_empty() {
            &ad.original_profile_v4_servers
        } else if ad.was_dhcp_v4 {
            &ad.runtime_servers
        } else {
            &ad.original_v4_servers
        };
        for ip_str in src {
            if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                if !ip.is_loopback() && !upstreams.contains(&ip) {
                    upstreams.push(ip);
                }
            }
        }

        if !interface_reg_exists(&ad.id, false) {
            log_line(format!("Kaldırılan adaptör atlandı: {}", ad.alias));
            continue;
        }

        // Clear ProfileNameServer while active so Win11 modern manual DNS never shadows 127.0.0.1!
        if let Err(e) = set_interface_dns(&ad.id, &target_v4_str, "", false) {
            let _ = restore_dns_internal(&mut state);
            return Err(format!("{} adaptörüne IPv4 DNS atanamadı: {}", ad.alias, e));
        }
        any_applied = true;

        if enable_ipv6 && !ad.runtime_ipv6_servers.is_empty() {
            if let Err(e) = set_interface_dns(&ad.id, "::1", "", true) {
                log_line(format!("IPv6 DNS yönlendirme atlandı ({}): {}", ad.alias, e));
            } else {
                log_line(format!("Sistem IPv6 DNS yönlendirildi: {} -> ::1", ad.alias));
            }
        }

        log_line(format!(
            "Sistem DNS yönlendirildi (Win32 API): {} -> {}",
            ad.alias, target_v4_str
        ));
    }

    if !any_applied {
        return Err("Aktif fiziksel ağ adaptörlerine DNS uygulanamadı.".into());
    }

    let g = Ipv4Addr::new(8, 8, 8, 8);
    let c = Ipv4Addr::new(1, 1, 1, 1);
    if !upstreams.contains(&g) {
        upstreams.push(g);
    }
    if !upstreams.contains(&c) {
        upstreams.push(c);
    }
    flush_dns_cache();
    Ok(upstreams)
}

pub fn restore_original_dns() -> bool {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut state) = load_dns_backup() else {
        return false;
    };
    if !state.active || state.adapters.is_empty() {
        return false;
    }
    restore_dns_internal(&mut state)
}

pub fn force_restore_dns() -> bool {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut state) = load_dns_backup() {
        if !state.adapters.is_empty() {
            return restore_dns_internal(&mut state);
        }
    }

    let scan = scan_adapters();
    let mut any_ok = false;
    for ad in &scan.physical_adapters {
        let has_loopback_v4 = ad.original_v4_servers.iter().any(|s| s == "127.0.0.1")
            || ad.original_profile_v4_servers.iter().any(|s| s == "127.0.0.1")
            || ad.runtime_servers.iter().any(|s| s == "127.0.0.1");
        if has_loopback_v4 && set_interface_dns(&ad.id, "", "", false).is_ok() {
            log_line(format!("Acil DNS sıfırlama (DHCP): {}", ad.alias));
            any_ok = true;
        }
        let has_loopback_v6 = ad.original_v6_servers.iter().any(|s| s == "::1")
            || ad.original_profile_v6_servers.iter().any(|s| s == "::1")
            || ad.runtime_ipv6_servers.iter().any(|s| s == "::1");
        if has_loopback_v6 && set_interface_dns(&ad.id, "", "", true).is_ok() {
            any_ok = true;
        }
    }
    flush_dns_cache();
    any_ok
}

fn is_missing_adapter_err(err: &str) -> bool {
    err.contains("hata kodu 1168") || err.contains("hata kodu 2") || err.contains("bulunamadı")
}

fn restore_dns_internal(state: &mut DnsBackupState) -> bool {
    let mut failed_adapters = Vec::new();
    for ad in state.adapters.clone() {
        if !interface_reg_exists(&ad.id, false) {
            log_line(format!("Kaldırılan adaptör yedekten düşürüldü: {}", ad.alias));
            continue;
        }

        let mut ad_ok = true;
        let v4_restore = if ad.original_v4_servers.is_empty() {
            String::new()
        } else {
            ad.original_v4_servers
                .iter()
                .filter_map(|s| s.trim().parse::<Ipv4Addr>().ok())
                .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
                .map(|ip| ip.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let v4_profile_restore = if ad.original_profile_v4_servers.is_empty() {
            String::new()
        } else {
            ad.original_profile_v4_servers
                .iter()
                .filter_map(|s| s.trim().parse::<Ipv4Addr>().ok())
                .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
                .map(|ip| ip.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        if let Err(e) = set_interface_dns(&ad.id, &v4_restore, &v4_profile_restore, false) {
            if is_missing_adapter_err(&e) {
                log_line(format!("Kaldırılan adaptör atlandı ({}): {}", ad.alias, e));
                continue;
            }
            log_line(format!("DNS geri yükleme hatası ({}): {}", ad.alias, e));
            ad_ok = false;
        } else if v4_restore.is_empty() && v4_profile_restore.is_empty() {
            log_line(format!("DNS geri yüklendi (DHCP): {}", ad.alias));
        } else {
            log_line(format!(
                "DNS geri yüklendi (NS='{}', Profile='{}'): {}",
                v4_restore, v4_profile_restore, ad.alias
            ));
        }

        if !ad.runtime_ipv6_servers.is_empty()
            || !ad.original_v6_servers.is_empty()
            || !ad.original_profile_v6_servers.is_empty()
        {
            let v6_restore = if ad.original_v6_servers.is_empty() {
                String::new()
            } else {
                ad.original_v6_servers
                    .iter()
                    .filter_map(|s| s.trim().parse::<Ipv6Addr>().ok())
                    .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
                    .map(|ip| ip.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let v6_profile_restore = if ad.original_profile_v6_servers.is_empty() {
                String::new()
            } else {
                ad.original_profile_v6_servers
                    .iter()
                    .filter_map(|s| s.trim().parse::<Ipv6Addr>().ok())
                    .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
                    .map(|ip| ip.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            };
            if let Err(e) = set_interface_dns(&ad.id, &v6_restore, &v6_profile_restore, true) {
                if !is_missing_adapter_err(&e) {
                    log_line(format!("IPv6 DNS geri yükleme hatası ({}): {}", ad.alias, e));
                    ad_ok = false;
                }
            }
        }

        if !ad_ok {
            failed_adapters.push(ad);
        }
    }

    let all_ok = failed_adapters.is_empty();
    if all_ok {
        state.active = false;
        state.adapters.clear();
    } else {
        state.adapters = failed_adapters;
    }
    let _ = save_dns_backup(state);
    flush_dns_cache();
    all_ok
}

pub fn has_active_dns_backup() -> bool {
    load_dns_backup().map(|b| b.active).unwrap_or(false)
}

pub fn load_dns_backup() -> Option<DnsBackupState> {
    let text = fs::read_to_string(AppPaths::get().dns_backup_path()).ok()?;
    serde_json::from_str::<DnsBackupState>(&text).ok()
}

fn save_dns_backup(state: &DnsBackupState) -> Result<(), String> {
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    atomic_write_string(&AppPaths::get().dns_backup_path(), &json).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn set_interface_dns(
    interface_guid: &str,
    servers_csv: &str,
    profile_servers_csv: &str,
    ipv6: bool,
) -> Result<(), String> {
    use windows::core::GUID;

    let normalized_guid = if interface_guid.starts_with('{') && interface_guid.ends_with('}') {
        interface_guid.to_string()
    } else {
        format!("{{{}}}", interface_guid.trim_matches(|c| c == '{' || c == '}'))
    };

    let guid = uuid::Uuid::parse_str(normalized_guid.trim_matches(|c| c == '{' || c == '}'))
        .map_err(|e| format!("geçersiz adaptör GUID ({}): {}", interface_guid, e))?;
    let g_bytes = guid.as_fields();
    let win_guid = GUID {
        data1: g_bytes.0,
        data2: g_bytes.1,
        data3: g_bytes.2,
        data4: *g_bytes.3,
    };

    if let Some(func) = get_set_dns_fn() {
        let mut servers_w: Vec<u16> = servers_csv.encode_utf16().chain(Some(0)).collect();
        let mut profile_w: Vec<u16> = profile_servers_csv
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let base_flag = if ipv6 {
            DNS_SETTING_IPV6 | DNS_SETTING_NAMESERVER
        } else {
            DNS_SETTING_NAMESERVER
        };
        let settings = DnsInterfaceSettingsV1 {
            version: DNS_INTERFACE_SETTINGS_VERSION1,
            flags: base_flag | DNS_SETTING_PROFILE_NAMESERVER,
            domain: std::ptr::null_mut(),
            name_server: servers_w.as_mut_ptr(),
            search_list: std::ptr::null_mut(),
            registration_enabled: 0,
            register_adapter_name: 0,
            enable_llmnr: 0,
            query_adapter_name: 0,
            profile_name_server: profile_w.as_mut_ptr(),
        };

        let mut code = unsafe { func(win_guid, &settings) };
        // Older Win10 2004 builds may reject DNS_SETTING_PROFILE_NAMESERVER with ERROR_INVALID_PARAMETER (87)
        if code == 87 {
            let fallback_settings = DnsInterfaceSettingsV1 {
                version: DNS_INTERFACE_SETTINGS_VERSION1,
                flags: base_flag,
                domain: std::ptr::null_mut(),
                name_server: servers_w.as_mut_ptr(),
                search_list: std::ptr::null_mut(),
                registration_enabled: 0,
                register_adapter_name: 0,
                enable_llmnr: 0,
                query_adapter_name: 0,
                profile_name_server: std::ptr::null_mut(),
            };
            code = unsafe { func(win_guid, &fallback_settings) };
            if code == 0 {
                let _ = write_interface_reg_value(
                    &normalized_guid,
                    ipv6,
                    "ProfileNameServer",
                    profile_servers_csv,
                );
            }
        }
        return if code == 0 {
            Ok(())
        } else {
            Err(format!("Win32 hata kodu {}", code))
        };
    }

    // Pure-Win32 fallback for Windows 10 1809 / 1903 / 1909 (no SetInterfaceDnsSettings, zero child shells!)
    if !interface_reg_exists(&normalized_guid, ipv6) {
        return Err("Win32 hata kodu 1168 (arayüz bulunamadı)".to_string());
    }
    write_interface_reg_value(&normalized_guid, ipv6, "NameServer", servers_csv)?;
    let _ = write_interface_reg_value(
        &normalized_guid,
        ipv6,
        "ProfileNameServer",
        profile_servers_csv,
    );
    if !ipv6 {
        if let Some(notify) = get_dhcp_notify_fn() {
            let guid_w: Vec<u16> = normalized_guid.encode_utf16().chain(Some(0)).collect();
            let _ = unsafe { notify(std::ptr::null(), guid_w.as_ptr(), 0, 0, 0, 0, 0) };
        }
    }
    flush_dns_cache();
    Ok(())
}

#[cfg(not(windows))]
fn set_interface_dns(
    _interface_guid: &str,
    _servers_csv: &str,
    _profile_servers_csv: &str,
    _ipv6: bool,
) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn flush_dns_cache() {
    if let Some(func) = get_flush_dns_fn() {
        let _ = unsafe { func() };
    }
}

#[cfg(not(windows))]
pub fn flush_dns_cache() {}

pub fn apply_system_pac(pac_url: &str) -> Result<(), String> {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut backup = load_proxy_backup().unwrap_or_default();
    let targets = loaded_user_internet_settings_keys();
    if targets.is_empty() {
        return Err("PAC için yazılabilir bir Windows oturumu bulunamadı.".into());
    }

    if !backup.active {
        backup.active = true;
        backup.saved_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        backup.entries.clear();
    }

    // Merge newly logged-in interactive user SIDs without overwriting already-backed-up SIDs,
    // and never back up a stale `/sieve.pac` URL as the user's original setting.
    for (label, key) in &targets {
        if !backup.entries.contains_key(label) {
            let prev: Option<String> = key
                .get_value::<String, _>("AutoConfigURL")
                .ok()
                .filter(|u| !u.contains("/sieve.pac"));
            backup.entries.insert(
                label.clone(),
                UserProxyBackup {
                    auto_config_url: prev,
                },
            );
        }
    }
    save_proxy_backup(&backup)?;

    let mut failed = false;
    for (label, key) in &targets {
        if let Err(e) = key.set_value("AutoConfigURL", &pac_url) {
            failed = true;
            log_line(format!("PAC yazılamadı ({}): {}", label, e));
        }
    }
    if failed {
        return Err("Otomatik proxy ayarı yazılamadı.".into());
    }
    notify_internet_settings_changed();
    log_line(format!("Sistem PAC etkinleştirildi (fail-open): {}", pac_url));
    Ok(())
}

pub fn force_restore_pac() {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    restore_system_pac_locked();
    for (_label, key) in loaded_user_internet_settings_keys() {
        if let Ok(cur) = key.get_value::<String, _>("AutoConfigURL") {
            if cur.contains("/sieve.pac") {
                let _ = key.delete_value("AutoConfigURL");
            }
        }
    }
    notify_internet_settings_changed();
}

pub fn restore_system_pac() -> bool {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    restore_system_pac_locked()
}

fn restore_system_pac_locked() -> bool {
    let Some(mut backup) = load_proxy_backup() else {
        return false;
    };
    if !backup.active {
        return false;
    }

    let mut remaining = HashMap::new();
    for (label, entry) in &backup.entries {
        if let Some(key) = open_user_internet_settings_key(label) {
            let result = match &entry.auto_config_url {
                Some(prev) if !prev.contains("/sieve.pac") => key.set_value("AutoConfigURL", prev),
                _ => match key.delete_value("AutoConfigURL") {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    other => other,
                },
            };
            if let Err(e) = result {
                log_line(format!("PAC ayarı geri yüklenemedi, yedek saklandı: {e}"));
                remaining.insert(label.clone(), entry.clone());
            }
        } else {
            // Keep unloaded user SID in backup so we restore it once they log back in!
            remaining.insert(label.clone(), entry.clone());
        }
    }
    backup.entries = remaining;
    backup.active = !backup.entries.is_empty();
    if let Err(e) = save_proxy_backup(&backup) {
        log_line(format!("PAC yedeği güncellenemedi: {e}"));
    }
    notify_internet_settings_changed();
    if !backup.active {
        log_line("Sistem PAC ayarı eski haline getirildi.");
    }
    !backup.active
}

pub fn has_active_proxy_backup() -> bool {
    load_proxy_backup().map(|b| b.active).unwrap_or(false)
}

fn load_proxy_backup() -> Option<ProxyBackupState> {
    let text = fs::read_to_string(AppPaths::get().proxy_backup_path()).ok()?;
    serde_json::from_str::<ProxyBackupState>(&text).ok()
}

fn save_proxy_backup(state: &ProxyBackupState) -> Result<(), String> {
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    atomic_write_string(&AppPaths::get().proxy_backup_path(), &json).map_err(|e| e.to_string())
}

#[cfg(windows)]
pub fn is_running_as_local_system() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, IsWellKnownSid, TokenUser, WinLocalSystemSid, TOKEN_QUERY, TOKEN_USER,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            // Conservative: avoid trusting user env overrides or touching .DEFAULT if token query fails.
            return true;
        }
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        let is_sys = if needed >= std::mem::size_of::<TOKEN_USER>() as u32 {
            let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
            if GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr() as *mut c_void),
                (buf.len() * 8) as u32,
                &mut needed,
            )
            .is_ok()
            {
                let user = &*(buf.as_ptr() as *const TOKEN_USER);
                IsWellKnownSid(user.User.Sid, WinLocalSystemSid).as_bool()
            } else {
                true
            }
        } else {
            true
        };
        let _ = CloseHandle(token);
        is_sys
    }
}

#[cfg(not(windows))]
pub fn is_running_as_local_system() -> bool {
    false
}

fn is_valid_user_sid_label(label: &str) -> bool {
    if label.is_empty()
        || label.len() > 128
        || label.ends_with("_Classes")
        || (!label.starts_with("S-1-5-21-") && !label.starts_with("S-1-12-1-"))
    {
        return false;
    }
    label.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'S')
        && label.starts_with("S-")
        && !label[2..].contains('S')
}

fn loaded_user_internet_settings_keys() -> Vec<(String, RegKey)> {
    let mut keys = Vec::new();
    const SUB: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    let hku = RegKey::predef(HKEY_USERS);
    for name in hku.enum_keys().flatten() {
        if is_valid_user_sid_label(&name) {
            let path = format!(r"{}\{}", name, SUB);
            if let Ok(k) = hku.open_subkey_with_flags(
                &path,
                winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
            ) {
                keys.push((name, k));
            }
        }
    }

    // Never fall back to Session 0 HKCU (.DEFAULT) when running as LocalSystem!
    if keys.is_empty() && !is_running_as_local_system() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(k) = hkcu.open_subkey_with_flags(
            SUB,
            winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
        ) {
            keys.push(("HKCU".to_string(), k));
        }
    }
    keys
}

fn open_user_internet_settings_key(label: &str) -> Option<RegKey> {
    const SUB: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    if label == "HKCU" {
        if is_running_as_local_system() {
            return None;
        }
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(SUB, winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)
            .ok()
    } else if is_valid_user_sid_label(label) {
        RegKey::predef(HKEY_USERS)
            .open_subkey_with_flags(
                format!(r"{}\{}", label, SUB),
                winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
            )
            .ok()
    } else {
        None
    }
}

#[cfg(windows)]
pub fn notify_internet_settings_changed() {
    use windows::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    unsafe {
        let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
        let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
    }
}

#[cfg(not(windows))]
pub fn notify_internet_settings_changed() {}

/// Hardened COM `HNetCfg.FwPolicy2` manager with strictly separated Hotspot vs LAN rules:
/// - Hotspot rules: scoped to Hotspot subnet, may use Public profile (Windows Wi-Fi Direct NLA profile),
///   opens `80,443,<port>` + UDP `53` only when DNS/SNI mode is active.
/// - LAN rule: scoped strictly to LAN subnet, **Private/Domain ONLY** (never Public!), and ONLY `<proxy_port>`.
pub fn configure_firewall_rules(
    hotspot_subnet: Option<&str>,
    lan_subnet: Option<&str>,
    proxy_port: u16,
    allow_hotspot_sni_ports: bool,
    allow_hotspot_udp_53: bool,
) -> Result<(), String> {
    let _guard = NET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    {
        use windows::core::BSTR;
        use windows::Win32::Foundation::VARIANT_TRUE;
        use windows::Win32::NetworkManagement::WindowsFirewall::{
            INetFwPolicy2, INetFwRule, NetFwPolicy2, NetFwRule, NET_FW_ACTION_ALLOW,
            NET_FW_IP_PROTOCOL_TCP, NET_FW_IP_PROTOCOL_UDP, NET_FW_PROFILE2_DOMAIN,
            NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC, NET_FW_RULE_DIR_IN,
        };
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        };

        unsafe {
            let co_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let need_uninit = co_hr.is_ok();

            let res = (|| -> Result<(), String> {
                let policy: INetFwPolicy2 =
                    CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| format!("FwPolicy2 COM hatası: {}", e))?;
                let rules = policy
                    .Rules()
                    .map_err(|e| format!("Firewall Rules hatası: {}", e))?;

                for rule_name in [FW_RULE_TCP, FW_RULE_UDP, FW_RULE_LAN_TCP] {
                    let bname = BSTR::from(rule_name);
                    for _ in 0..3 {
                        if rules.Item(&bname).is_err() {
                            break;
                        }
                        if let Err(e) = rules.Remove(&bname) {
                            return Err(format!("Firewall kuralı ({rule_name}) kaldırılamadı: {e}"));
                        }
                    }
                    if rules.Item(&bname).is_ok() {
                        return Err(format!("Firewall kuralı ({rule_name}) sistemde hâlâ mevcut."));
                    }
                }

                let hs_csv = hotspot_subnet.map(str::trim).filter(|s| !s.is_empty());
                let lan_csv = lan_subnet.map(str::trim).filter(|s| !s.is_empty());
                if hs_csv.is_none() && lan_csv.is_none() {
                    return Ok(());
                }

                let app_path = std::env::current_exe()
                    .map_err(|e| format!("Uygulama yolu okunamadı: {}", e))?
                    .to_string_lossy()
                    .to_string();
                if app_path.is_empty() {
                    return Err("Firewall kuralı için uygulama yolu boş.".into());
                }

                let add_rule = |name: &str,
                                desc: &str,
                                proto: i32,
                                ports: &str,
                                remotes: &str,
                                profiles: i32|
                 -> Result<(), String> {
                    let rule: INetFwRule =
                        CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)
                            .map_err(|e| format!("NetFwRule COM hatası: {}", e))?;
                    rule.SetName(&BSTR::from(name)).map_err(|e| e.to_string())?;
                    rule.SetDescription(&BSTR::from(desc))
                        .map_err(|e| e.to_string())?;
                    // FAIL CLOSED if rule cannot be restricted to sieve-service.exe!
                    rule.SetApplicationName(&BSTR::from(app_path.as_str()))
                        .map_err(|e| format!("SetApplicationName hatası (fail-closed): {}", e))?;
                    rule.SetDirection(NET_FW_RULE_DIR_IN)
                        .map_err(|e| e.to_string())?;
                    rule.SetProtocol(proto).map_err(|e| e.to_string())?;
                    rule.SetLocalPorts(&BSTR::from(ports))
                        .map_err(|e| e.to_string())?;
                    // FAIL CLOSED if RemoteAddresses cannot be restricted!
                    rule.SetRemoteAddresses(&BSTR::from(remotes))
                        .map_err(|e| format!("SetRemoteAddresses hatası (fail-closed): {}", e))?;
                    rule.SetAction(NET_FW_ACTION_ALLOW)
                        .map_err(|e| e.to_string())?;
                    rule.SetProfiles(profiles).map_err(|e| e.to_string())?;
                    rule.SetEnabled(VARIANT_TRUE).map_err(|e| e.to_string())?;
                    rules
                        .Add(&rule)
                        .map_err(|e| format!("Firewall kuralı eklenemedi ({name}): {}", e))
                };

                if let Some(hs) = hs_csv {
                    let hs_profiles = NET_FW_PROFILE2_PRIVATE.0
                        | NET_FW_PROFILE2_DOMAIN.0
                        | NET_FW_PROFILE2_PUBLIC.0;
                    let tcp_ports = if allow_hotspot_sni_ports {
                        format!("80,443,{}", proxy_port)
                    } else {
                        proxy_port.to_string()
                    };
                    add_rule(
                        FW_RULE_TCP,
                        "Sieve Hotspot paylaşımı için TCP proxy izni",
                        NET_FW_IP_PROTOCOL_TCP.0,
                        &tcp_ports,
                        hs,
                        hs_profiles,
                    )?;
                    if allow_hotspot_udp_53 {
                        add_rule(
                            FW_RULE_UDP,
                            "Sieve Hotspot paylaşımı için yerel DNS (UDP 53) izni",
                            NET_FW_IP_PROTOCOL_UDP.0,
                            "53",
                            hs,
                            hs_profiles,
                        )?;
                    }
                }

                if let Some(lan) = lan_csv {
                    let lan_profiles = NET_FW_PROFILE2_PRIVATE.0 | NET_FW_PROFILE2_DOMAIN.0;
                    add_rule(
                        FW_RULE_LAN_TCP,
                        "Sieve özel yerel ağ (LAN) paylaşımı için TCP proxy izni",
                        NET_FW_IP_PROTOCOL_TCP.0,
                        &proxy_port.to_string(),
                        lan,
                        lan_profiles,
                    )?;
                }

                Ok(())
            })();

            if need_uninit {
                CoUninitialize();
            }
            res
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (
            hotspot_subnet,
            lan_subnet,
            proxy_port,
            allow_hotspot_sni_ports,
            allow_hotspot_udp_53,
        );
        Ok(())
    }
}

pub fn configure_hotspot_firewall_rules(
    allow: bool,
    remote_subnets_csv: &str,
    proxy_port: u16,
    allow_udp_53: bool,
    private_only: bool,
) -> Result<(), String> {
    if !allow {
        return configure_firewall_rules(None, None, proxy_port, false, false);
    }
    if private_only {
        configure_firewall_rules(None, Some(remote_subnets_csv), proxy_port, false, false)
    } else {
        configure_firewall_rules(
            Some(remote_subnets_csv),
            None,
            proxy_port,
            allow_udp_53,
            allow_udp_53,
        )
    }
}

pub fn detect_conflicts() -> Vec<String> {
    let mut findings = Vec::new();
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        use windows::Win32::System::Services::{
            CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW,
            SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_DRIVER,
            SERVICE_WIN32,
        };

        if let Ok(snap) = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
            let mut pe = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if unsafe { Process32FirstW(snap, &mut pe) }.is_ok() {
                loop {
                    let end = pe
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(pe.szExeFile.len());
                    let name = String::from_utf16_lossy(&pe.szExeFile[..end]).to_ascii_lowercase();
                    for kw in CONFLICT_PROCESS_KEYWORDS {
                        if name.contains(kw) {
                            let entry = format!("Çalışan işlem: {}", name);
                            if !findings.contains(&entry) {
                                findings.push(entry);
                            }
                        }
                    }
                    if unsafe { Process32NextW(snap, &mut pe) }.is_err() {
                        break;
                    }
                }
            }
            unsafe {
                let _ = CloseHandle(snap);
            }
        }

        if let Ok(scm) = unsafe { OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) } {
            let mut needed = 0u32;
            let mut returned = 0u32;
            let mut resume = 0u32;
            let _ = unsafe {
                EnumServicesStatusExW(
                    scm,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32 | SERVICE_DRIVER,
                    SERVICE_ACTIVE,
                    None,
                    &mut needed,
                    &mut returned,
                    Some(&mut resume),
                    None,
                )
            };
            if needed > 0 {
                let mut aligned = vec![0u64; ((needed as usize).saturating_add(4096)).div_ceil(8)];
                let mut resume = 0u32;
                let mut enum_ok = false;
                for _ in 0..3 {
                    let buf_bytes = unsafe {
                        std::slice::from_raw_parts_mut(
                            aligned.as_mut_ptr() as *mut u8,
                            aligned.len() * 8,
                        )
                    };
                    let mut out_needed = 0u32;
                    returned = 0;
                    resume = 0;
                    let res = unsafe {
                        EnumServicesStatusExW(
                            scm,
                            SC_ENUM_PROCESS_INFO,
                            SERVICE_WIN32 | SERVICE_DRIVER,
                            SERVICE_ACTIVE,
                            Some(buf_bytes),
                            &mut out_needed,
                            &mut returned,
                            Some(&mut resume),
                            None,
                        )
                    };
                    if res.is_ok() {
                        enum_ok = true;
                        break;
                    }
                    if out_needed == 0 {
                        break;
                    }
                    let extra = (aligned.len() * 8).saturating_add(out_needed as usize + 4096);
                    aligned.resize(extra.div_ceil(8), 0);
                }
                let _ = resume;
                if enum_ok {
                    let max_items = (aligned.len() * 8)
                        / std::mem::size_of::<ENUM_SERVICE_STATUS_PROCESSW>();
                    let list = unsafe {
                        std::slice::from_raw_parts(
                            aligned.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
                            (returned as usize).min(max_items),
                        )
                    };
                    for svc in list {
                        let sname = unsafe { pwstr_to_string(svc.lpServiceName.0) };
                        let dname = unsafe { pwstr_to_string(svc.lpDisplayName.0) };
                        let lower = format!("{} {}", sname, dname).to_ascii_lowercase();
                        if lower.contains("windivert")
                            || lower.contains("goodbyedpi")
                            || lower.contains("zapret")
                        {
                            let entry = format!("Aktif servis/sürücü: {}", sname);
                            if !findings.contains(&entry) {
                                findings.push(entry);
                            }
                        }
                    }
                }
            }
            unsafe {
                let _ = CloseServiceHandle(scm);
            }
        }
    }
    findings
}

pub fn check_port_available(port: u16, udp: bool) -> bool {
    if udp {
        std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
    } else {
        std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
    }
}

pub fn current_process_memory_mb() -> f64 {
    #[cfg(windows)]
    {
        use windows::Win32::System::ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows::Win32::System::Threading::GetCurrentProcess;

        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) }.is_ok()
        {
            return (counters.WorkingSetSize as f64) / (1024.0 * 1024.0);
        }
    }
    0.0
}

/// Logs significant service lifecycle events to the Windows Application Event Log.
#[cfg(windows)]
pub fn log_windows_event(is_error: bool, message: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::System::EventLog::{
        DeregisterEventSource, RegisterEventSourceW, ReportEventW, EVENTLOG_ERROR_TYPE,
        EVENTLOG_INFORMATION_TYPE,
    };

    let src: Vec<u16> = "SieveService\0".encode_utf16().collect();
    let msg_w: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    unsafe {
        if let Ok(h) = RegisterEventSourceW(None, PCWSTR(src.as_ptr())) {
            let etype = if is_error {
                EVENTLOG_ERROR_TYPE
            } else {
                EVENTLOG_INFORMATION_TYPE
            };
            let strings = [PCWSTR(msg_w.as_ptr())];
            let _ = ReportEventW(h, etype, 0, 1000, None, 0, Some(&strings), None);
            let _ = DeregisterEventSource(h);
        }
    }
}

#[cfg(not(windows))]
pub fn log_windows_event(_is_error: bool, _message: &str) {}

#[cfg(windows)]
pub fn start_network_change_watcher(
    tx: tokio::sync::mpsc::UnboundedSender<()>,
) -> Option<NetworkChangeHandle> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::IpHelper::{
        NotifyIpInterfaceChange, MIB_IPINTERFACE_ROW, MIB_NOTIFICATION_TYPE,
    };
    use windows::Win32::Networking::WinSock::AF_UNSPEC;

    unsafe extern "system" fn callback(
        caller_context: *const c_void,
        _row: *const MIB_IPINTERFACE_ROW,
        _notification_type: MIB_NOTIFICATION_TYPE,
    ) {
        if !caller_context.is_null() {
            let sender = &*(caller_context as *const tokio::sync::mpsc::UnboundedSender<()>);
            let _ = sender.send(());
        }
    }

    let boxed = Box::into_raw(Box::new(tx));
    let mut handle = HANDLE::default();
    let status = unsafe {
        NotifyIpInterfaceChange(
            AF_UNSPEC,
            Some(callback),
            Some(boxed as *const c_void),
            false,
            &mut handle,
        )
    };
    if status.0 == 0 {
        Some(NetworkChangeHandle { handle, ctx: boxed })
    } else {
        unsafe {
            let _ = Box::from_raw(boxed);
        }
        None
    }
}

#[cfg(windows)]
pub struct NetworkChangeHandle {
    handle: windows::Win32::Foundation::HANDLE,
    ctx: *mut tokio::sync::mpsc::UnboundedSender<()>,
}

#[cfg(windows)]
unsafe impl Send for NetworkChangeHandle {}

#[cfg(windows)]
impl Drop for NetworkChangeHandle {
    fn drop(&mut self) {
        use windows::Win32::NetworkManagement::IpHelper::CancelMibChangeNotify2;
        unsafe {
            if CancelMibChangeNotify2(self.handle).0 == 0 {
                let _ = Box::from_raw(self.ctx);
            }
        }
    }
}

/// Converts an IPv4 address + real prefix length (e.g. `192.168.137.1`, `24`) to a Windows Firewall subnet string.
pub fn ipv4_to_subnet_mask(ip: IpAddr, prefix_len: u8) -> Option<String> {
    let IpAddr::V4(v4) = ip else {
        return None;
    };
    let p = prefix_len.clamp(8, 32);
    let mask_u32 = if p == 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - p)
    };
    let net_ip = Ipv4Addr::from(u32::from(v4) & mask_u32);
    let mask_ip = Ipv4Addr::from(mask_u32);
    Some(format!("{}/{}", net_ip, mask_ip))
}

/// Strictly validates a Windows user hive SID key name so backup tampering cannot target arbitrary HKU keys.
pub fn validate_user_sid_label_for_test(label: &str) -> bool {
    is_valid_user_sid_label(label)
}

#[cfg(windows)]
unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
        if len > 1024 {
            break;
        }
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}

#[cfg(windows)]
unsafe fn cstr_to_string(ptr: *const u8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
        if len > 1024 {
            break;
        }
    }
    String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).to_string()
}

/// World-readable, admin-writable registry state for `user_stopped` so non-admin `--tray`
/// processes can reliably read the persisted stop decision even when `%ProgramData%\Sieve`
/// is ACL-locked to SYSTEM + Administrators.
pub fn read_user_stopped_state() -> Option<bool> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
        use winreg::RegKey;
        let key = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(r"SOFTWARE\Sieve", KEY_READ)
            .ok()?;
        let val: u32 = key.get_value("UserStopped").ok()?;
        Some(val != 0)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn write_user_stopped_state(stopped: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_WRITE};
        use winreg::RegKey;
        let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .create_subkey_with_flags(r"SOFTWARE\Sieve", KEY_WRITE)
            .map_err(|e| format!("HKLM\\SOFTWARE\\Sieve yazılamadı: {e}"))?;
        let val: u32 = if stopped { 1 } else { 0 };
        key.set_value("UserStopped", &val)
            .map_err(|e| format!("UserStopped kaydı yazılamadı: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = stopped;
        Ok(())
    }
}

pub fn write_active_service_pid(pid: u32) {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_WRITE};
        use winreg::RegKey;
        if let Ok((key, _)) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .create_subkey_with_flags(r"SOFTWARE\Sieve", KEY_WRITE)
        {
            let _ = key.set_value("ActiveServicePid", &pid);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

pub fn read_active_service_pid() -> Option<u32> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
        use winreg::RegKey;
        let key = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(r"SOFTWARE\Sieve", KEY_READ)
            .ok()?;
        key.get_value::<u32, _>("ActiveServicePid").ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_backup_deserializes_without_profile_nameserver_fields() {
        let old_json = r#"{
            "id": "{12345678-1234-1234-1234-1234567890AB}",
            "alias": "Wi-Fi",
            "description": "Test",
            "ipv4_address": "192.168.1.10",
            "was_dhcp_v4": false,
            "original_v4_servers": ["1.1.1.1"],
            "runtime_servers": ["1.1.1.1"],
            "was_dhcp_v6": true,
            "original_v6_servers": [],
            "runtime_ipv6_servers": []
        }"#;
        let parsed: AdapterDnsBackup = serde_json::from_str(old_json).unwrap();
        assert!(parsed.original_profile_v4_servers.is_empty());
        assert!(parsed.original_profile_v6_servers.is_empty());
        assert_eq!(parsed.prefix_len, 24);
    }

    #[test]
    fn user_sid_label_validation_rejects_injection() {
        assert!(validate_user_sid_label_for_test("S-1-5-21-123456-789012-345678-1001"));
        assert!(!validate_user_sid_label_for_test("S-1-5-21-123\\Software"));
        assert!(!validate_user_sid_label_for_test("S-1-5-18"));
        assert!(!validate_user_sid_label_for_test(""));
        assert!(!validate_user_sid_label_for_test("S-1-5-21-abc-1001"));
    }
}
