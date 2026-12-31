use serde::{Deserialize, Serialize};
use std::io;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};

use crate::config::{HotspotMode, SieveConfig};
use crate::virtual_lan::LanProto;

pub const PIPE_NAME: &str = r"\\.\pipe\SieveControl";
pub const MAX_IPC_LINE_BYTES: usize = 256 * 1024;
const ERROR_PIPE_BUSY: i32 = 231;

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    GetStatus,
    StartEngine,
    StopEngine,
    /// Full stop: stops engine, restores DNS/PAC/Firewall, persists `user_stopped = true`,
    /// verifies ports are free, and returns a structured StopReport.
    FullStop,
    GetConfig,
    UpdateConfig { config: SieveConfig },
    ExportConfig,
    ImportConfig { json: String },
    TestDomain { domain: String },
    ResetStrategy { domain: String },
    ResetAllStrategies,
    RunHealthScan,
    PingDoh,
    BenchmarkDns,
    RunDnsLeakTest { #[serde(default)] extended: bool },
    AuditWifiSecurity,
    GetDailyStats,
    ScanMissingCdns { window_secs: u64 },
    GetLogs { #[serde(default)] since_seq: u64 },
    ClearLogs,
    FlushDns,
    EmergencyRestore,
    GetHotspotStatus,
    ToggleHotspot { enabled: bool, mode: HotspotMode, allow_lan: bool },
    GetAdapters,
    ScanConflicts,
    GetExclusionShield,
    GetStrategies,
    GetDiagnosticBundle,
    GetAppTraffic,
    ClearAppTraffic,
    RunGsbWifiProbe,
    SetGsbWifi { enabled: bool },
    DetectLocalRelays,
    BatchTestDomains { domains: Vec<String> },
    ToggleSocialCrisisMode { enabled: bool },
    ToggleEduroamGamingMode { enabled: bool },
    MarkDiagIssue { note: String },
    ExportDiagArchive,
    RunDiscordDiag,
    TestRelay { url: String },
    ToggleDiscordBridge { enabled: bool },
    ToggleAdBlock { enabled: bool },
    GetVirtualLanStatus,
    StartVirtualLanHost {
        room_name: String,
        game_port: u16,
        proto: LanProto,
        #[serde(default)]
        tunnel_port: Option<u16>,
    },
    JoinVirtualLan {
        invite_code: String,
        #[serde(default)]
        local_port: Option<u16>,
    },
    StopVirtualLan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub data: serde_json::Value,
}

impl IpcResponse {
    pub fn ok(data: serde_json::Value) -> Self {
        Self {
            ok: true,
            error: None,
            data,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(msg.into()),
            data: serde_json::Value::Null,
        }
    }
}

fn timeout_for_request(req: &IpcRequest) -> Duration {
    match req {
        IpcRequest::TestDomain { .. }
        | IpcRequest::BatchTestDomains { .. }
        | IpcRequest::RunHealthScan
        | IpcRequest::BenchmarkDns
        | IpcRequest::RunDnsLeakTest { .. }
        | IpcRequest::AuditWifiSecurity
        | IpcRequest::RunDiscordDiag
        | IpcRequest::TestRelay { .. }
        | IpcRequest::SetGsbWifi { .. }
        | IpcRequest::RunGsbWifiProbe
        | IpcRequest::PingDoh
        | IpcRequest::ScanMissingCdns { .. }
        | IpcRequest::StartEngine => Duration::from_secs(30),
        IpcRequest::UpdateConfig { .. }
        | IpcRequest::ToggleHotspot { .. }
        | IpcRequest::ToggleSocialCrisisMode { .. }
        | IpcRequest::ToggleEduroamGamingMode { .. }
        | IpcRequest::ExportDiagArchive
        | IpcRequest::ToggleDiscordBridge { .. }
        | IpcRequest::ToggleAdBlock { .. }
        | IpcRequest::StartVirtualLanHost { .. }
        | IpcRequest::JoinVirtualLan { .. }
        | IpcRequest::StopVirtualLan
        | IpcRequest::ImportConfig { .. }
        | IpcRequest::StopEngine
        | IpcRequest::FullStop
        | IpcRequest::EmergencyRestore => Duration::from_secs(20),
        _ => Duration::from_secs(5),
    }
}

#[cfg(windows)]
unsafe fn token_is_system_or_admin(tok: windows::Win32::Foundation::HANDLE) -> bool {
    use windows::Win32::Security::{
        GetTokenInformation, IsWellKnownSid, TokenGroups, TokenUser, WinBuiltinAdministratorsSid,
        WinLocalSystemSid, SID_AND_ATTRIBUTES, TOKEN_GROUPS, TOKEN_USER,
    };
    const SE_GROUP_ENABLED: u32 = 0x0000_0004;

    // 1. Check TokenUser for LocalSystem (works on both primary and impersonation tokens).
    let mut user_buf = [0u64; 16];
    let mut ret_len = 0u32;
    if GetTokenInformation(
        tok,
        TokenUser,
        Some(user_buf.as_mut_ptr().cast()),
        (user_buf.len() * std::mem::size_of::<u64>()) as u32,
        &mut ret_len,
    )
    .is_ok()
        && (ret_len as usize) >= std::mem::size_of::<TOKEN_USER>()
    {
        let user_ptr = user_buf.as_ptr() as *const TOKEN_USER;
        let user_sid = std::ptr::addr_of!((*user_ptr).User.Sid).read();
        if IsWellKnownSid(user_sid, WinLocalSystemSid).as_bool() {
            return true;
        }
    }

    // 2. Check TokenGroups for enabled Administrators membership (rejects unelevated UAC deny-only SIDs).
    let mut grp_len = 0u32;
    let _ = GetTokenInformation(tok, TokenGroups, None, 0, &mut grp_len);
    if grp_len == 0 || grp_len > 64 * 1024 {
        return false;
    }
    let mut grp_buf = vec![0u64; (grp_len as usize).div_ceil(8).max(1)];
    if GetTokenInformation(
        tok,
        TokenGroups,
        Some(grp_buf.as_mut_ptr().cast()),
        (grp_buf.len() * std::mem::size_of::<u64>()) as u32,
        &mut grp_len,
    )
    .is_err()
    {
        return false;
    }
    let byte_len = (grp_buf.len() * std::mem::size_of::<u64>()).min(grp_len as usize);
    let groups_off = std::mem::offset_of!(TOKEN_GROUPS, Groups);
    if byte_len < groups_off {
        return false;
    }
    let base = grp_buf.as_ptr() as *const TOKEN_GROUPS;
    let count = std::ptr::addr_of!((*base).GroupCount).read() as usize;
    let max_entries = byte_len.saturating_sub(groups_off) / std::mem::size_of::<SID_AND_ATTRIBUTES>();
    let entries_ptr = std::ptr::addr_of!((*base).Groups) as *const SID_AND_ATTRIBUTES;
    let entries = std::slice::from_raw_parts(entries_ptr, count.min(max_entries));
    for entry in entries {
        if (entry.Attributes & SE_GROUP_ENABLED) != 0
            && IsWellKnownSid(entry.Sid, WinBuiltinAdministratorsSid).as_bool()
        {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn open_secure_pipe_client() -> io::Result<NamedPipeClient> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, HANDLE, HLOCAL,
        INVALID_HANDLE_VALUE,
    };
    use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
    use windows::Win32::Security::{
        IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid,
        OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, TOKEN_QUERY,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE,
        OPEN_EXISTING, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    };
    use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
    use windows::Win32::System::Threading::{
        OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    // Explicitly request R/W data + attrs + READ_CONTROL + SYNCHRONIZE without FILE_APPEND_DATA (0x0004),
    // and lock impersonation level to SECURITY_IDENTIFICATION so rogue servers cannot impersonate us.
    const PIPE_CLIENT_ACCESS: u32 = 0x0012_0183;
    let wide: Vec<u16> = std::ffi::OsStr::new(PIPE_NAME)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let flags = FILE_FLAGS_AND_ATTRIBUTES(
        FILE_FLAG_OVERLAPPED.0 | SECURITY_SQOS_PRESENT.0 | SECURITY_IDENTIFICATION.0,
    );

    let handle: HANDLE = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            PIPE_CLIENT_ACCESS,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            flags,
            HANDLE::default(),
        )
        .map_err(|_| io::Error::from_raw_os_error(GetLastError().0 as i32))?
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_invalid() {
        return Err(io::Error::last_os_error());
    }

    // Verify the pipe object owner is LocalSystem or Administrators first so a rogue pipe from
    // another non-admin user on a multi-user PC is reliably rejected instead of passing via
    // OpenProcess ERROR_ACCESS_DENIED.
    let verified = unsafe {
        let mut owner_sid = PSID::default();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let sec_err = GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner_sid),
            None,
            None,
            None,
            Some(&mut sd),
        );
        let owner_check = if sec_err.0 == 0 && !owner_sid.0.is_null() {
            Some(
                IsWellKnownSid(owner_sid, WinLocalSystemSid).as_bool()
                    || IsWellKnownSid(owner_sid, WinBuiltinAdministratorsSid).as_bool(),
            )
        } else {
            None
        };
        if !sd.0.is_null() {
            let _ = LocalFree(HLOCAL(sd.0));
        }

        if let Some(owner_ok) = owner_check {
            owner_ok
        } else {
            let mut server_pid = 0u32;
            if GetNamedPipeServerProcessId(handle, &mut server_pid).is_err() || server_pid == 0 {
                false
            } else {
                match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, server_pid) {
                    Err(e) => (e.code().0 as u32 & 0xFFFF) == ERROR_ACCESS_DENIED.0,
                    Ok(proc_h) => {
                        let mut tok = HANDLE::default();
                        let ok = match OpenProcessToken(proc_h, TOKEN_QUERY, &mut tok) {
                            Err(e) => (e.code().0 as u32 & 0xFFFF) == ERROR_ACCESS_DENIED.0,
                            Ok(()) => {
                                let privileged = token_is_system_or_admin(tok);
                                let _ = CloseHandle(tok);
                                privileged
                            }
                        };
                        let _ = CloseHandle(proc_h);
                        ok
                    }
                }
            }
        }
    };
    if !verified {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Pipe server identity verification failed",
        ));
    }

    match unsafe { NamedPipeClient::from_raw_handle(handle.0) } {
        Ok(client) => Ok(client),
        Err(e) => {
            unsafe {
                let _ = CloseHandle(handle);
            }
            Err(e)
        }
    }
}

/// Checks whether the connected Named Pipe client holds Administrators or SYSTEM membership.
/// Must be called after at least one read from `pipe`.
#[cfg(windows)]
pub fn is_pipe_client_admin(pipe: &NamedPipeServer) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{RevertToSelf, TOKEN_QUERY};
    use windows::Win32::System::Pipes::ImpersonateNamedPipeClient;
    use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

    struct RevertGuard;
    impl Drop for RevertGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = RevertToSelf();
            }
        }
    }

    unsafe {
        if ImpersonateNamedPipeClient(HANDLE(pipe.as_raw_handle())).is_err() {
            return false;
        }
        let _guard = RevertGuard;
        let mut tok = HANDLE::default();
        if OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut tok).is_err() {
            return false;
        }
        let is_admin = token_is_system_or_admin(tok);
        let _ = CloseHandle(tok);
        is_admin
    }
}

#[cfg(not(windows))]
pub fn is_pipe_client_admin(_pipe: &NamedPipeServer) -> bool {
    false
}

/// Returns the string SID of the user on the other end of the pipe.
#[cfg(windows)]
pub fn pipe_client_sid(pipe: &NamedPipeServer) -> Option<String> {
    use std::os::windows::io::AsRawHandle;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{
        GetTokenInformation, RevertToSelf, TokenUser, TOKEN_QUERY, TOKEN_USER,
    };
    use windows::Win32::System::Pipes::ImpersonateNamedPipeClient;
    use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

    unsafe {
        ImpersonateNamedPipeClient(HANDLE(pipe.as_raw_handle())).ok()?;
        let mut tok = HANDLE::default();
        let opened = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut tok);
        let _ = RevertToSelf();
        opened.ok()?;

        let mut buf = [0u64; 16];
        let mut len = 0u32;
        let got = GetTokenInformation(
            tok,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            std::mem::size_of_val(&buf) as u32,
            &mut len,
        );
        let _ = CloseHandle(tok);
        got.ok()?;
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        let _ = LocalFree(HLOCAL(text.0.cast()));
        sid
    }
}

#[cfg(not(windows))]
pub fn pipe_client_sid(_pipe: &NamedPipeServer) -> Option<String> {
    None
}

/// Sends a single JSON-RPC request over the Windows Named Pipe with `ERROR_PIPE_BUSY` / transient
/// `ERROR_FILE_NOT_FOUND` retry + timeout + server identity verification.
pub async fn send_request(req: &IpcRequest) -> io::Result<IpcResponse> {
    let mut backoff_ms = 25u64;
    let mut not_found_retried = false;
    let client = loop {
        #[cfg(windows)]
        let open_res = open_secure_pipe_client();
        #[cfg(not(windows))]
        let open_res = tokio::net::windows::named_pipe::ClientOptions::new().open(PIPE_NAME);

        match open_res {
            Ok(c) => break c,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && backoff_ms <= 400 => {
                tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                backoff_ms *= 2;
            }
            Err(e) if e.raw_os_error() == Some(2) && !not_found_retried => {
                not_found_retried = true;
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
            Err(e) => return Err(e),
        }
    };

    let dur = timeout_for_request(req);
    tokio::time::timeout(dur, async move {
        let (read_half, mut write_half) = tokio::io::split(client);
        let mut line = serde_json::to_string(req)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        line.push('\n');
        write_half.write_all(line.as_bytes()).await?;
        write_half.flush().await?;

        let mut reader = BufReader::new(read_half.take((MAX_IPC_LINE_BYTES * 2) as u64));
        let mut resp_line = String::new();
        reader.read_line(&mut resp_line).await?;
        if resp_line.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Empty IPC response from SieveService",
            ));
        }
        serde_json::from_str::<IpcResponse>(&resp_line)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    })
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "IPC timeout waiting for SieveService"))?
}

/// Creates a Named Pipe server with hardened SDDL (SYSTEM + Admins full, Interactive Users R/W
/// WITHOUT `FILE_CREATE_PIPE_INSTANCE` bit 0x0004, Medium Integrity label blocking Low Integrity)
/// + `reject_remote_clients(true)`. Fails CLOSED if the security descriptor cannot be created!
#[cfg(windows)]
pub fn create_secure_pipe_server(first_instance: bool) -> io::Result<NamedPipeServer> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};

    // 0x0012019B = FILE_READ_DATA|FILE_WRITE_DATA|FILE_READ_EA|FILE_WRITE_EA|FILE_READ_ATTRIBUTES|FILE_WRITE_ATTRIBUTES|READ_CONTROL|SYNCHRONIZE
    // Explicitly omits 0x0004 (FILE_CREATE_PIPE_INSTANCE) so non-admins cannot attach rogue pipe servers.
    let sddl: Vec<u16> = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x0012019B;;;IU)S:(ML;;NWNR;;;ME)\0"
        .encode_utf16()
        .collect();
    let mut sd = PSECURITY_DESCRIPTOR::default();

    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            1, // SDDL_REVISION_1
            &mut sd,
            None,
        )
        .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, format!("SDDL failed: {}", e)))?;

        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let res = ServerOptions::new()
            .first_pipe_instance(first_instance)
            .reject_remote_clients(true)
            .max_instances(16)
            .create_with_security_attributes_raw(
                PIPE_NAME,
                &mut sa as *mut SECURITY_ATTRIBUTES as *mut c_void,
            );
        if !sd.0.is_null() {
            let _ = LocalFree(HLOCAL(sd.0));
        }
        res
    }
}

#[cfg(not(windows))]
pub fn create_secure_pipe_server(first_instance: bool) -> io::Result<NamedPipeServer> {
    ServerOptions::new()
        .first_pipe_instance(first_instance)
        .max_instances(16)
        .create(PIPE_NAME)
}
