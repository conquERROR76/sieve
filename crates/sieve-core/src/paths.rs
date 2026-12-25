use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub base_dir: PathBuf,
    pub data_dir: PathBuf,
}

static GLOBAL_PATHS: OnceLock<AppPaths> = OnceLock::new();

impl AppPaths {
    pub fn get() -> &'static AppPaths {
        GLOBAL_PATHS.get_or_init(Self::detect)
    }

    pub fn detect() -> Self {
        #[cfg(windows)]
        let is_system = crate::win_net::is_running_as_local_system();
        #[cfg(not(windows))]
        let is_system = false;

        // Never honor user-controlled SIEVE_DATA_DIR when running as LocalSystem.
        if !is_system {
            if let Ok(custom) = env::var("SIEVE_DATA_DIR") {
                let trimmed = custom.trim();
                if !trimmed.is_empty() {
                    let data_dir = PathBuf::from(trimmed);
                    if !has_reparse_point_in_chain(&data_dir) {
                        let _ = fs::create_dir_all(&data_dir);
                        if !has_reparse_point_in_chain(&data_dir) {
                            return Self {
                                base_dir: data_dir.clone(),
                                data_dir,
                            };
                        }
                    }
                }
            }
        }

        let exe_dir = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        if !is_system && exe_dir.join("portable.flag").exists() {
            let data_dir = exe_dir.join("data");
            if !has_reparse_point_in_chain(&data_dir) {
                let _ = fs::create_dir_all(&data_dir);
                if !has_reparse_point_in_chain(&data_dir) {
                    return Self {
                        base_dir: exe_dir,
                        data_dir,
                    };
                }
            }
        }

        let program_data = env::var("PROGRAMDATA")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let shared_dir = program_data.join("Sieve");

        // Refuse junctions/symlinks anywhere along %ProgramData%\Sieve to prevent SYSTEM LPE.
        if !has_reparse_point_in_chain(&shared_dir) {
            if !shared_dir.exists() {
                let _ = fs::create_dir_all(&shared_dir);
            }
            if !has_reparse_point_in_chain(&shared_dir) && shared_dir.exists() {
                return Self {
                    base_dir: exe_dir,
                    data_dir: shared_dir,
                };
            }
        }

        let local_app = env::var("LOCALAPPDATA")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| exe_dir.clone());
        let fallback_dir = local_app.join("Sieve");
        if !has_reparse_point_in_chain(&fallback_dir) {
            let _ = fs::create_dir_all(&fallback_dir);
        }
        Self {
            base_dir: exe_dir,
            data_dir: fallback_dir,
        }
    }

    pub fn from_dir(dir: impl Into<PathBuf>) -> Self {
        let data_dir = dir.into();
        if !has_reparse_point_in_chain(&data_dir) {
            let _ = fs::create_dir_all(&data_dir);
        }
        Self {
            base_dir: data_dir.clone(),
            data_dir,
        }
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    pub fn strategies_path(&self) -> PathBuf {
        self.data_dir.join("strategies.json")
    }

    pub fn dns_backup_path(&self) -> PathBuf {
        self.data_dir.join("dns-backup.json")
    }

    pub fn proxy_backup_path(&self) -> PathBuf {
        self.data_dir.join("proxy-backup.json")
    }

    pub fn log_path(&self) -> PathBuf {
        self.data_dir.join("sieve.log")
    }

    pub fn ensure_data_dir(&self) -> std::io::Result<()> {
        if has_reparse_point_in_chain(&self.data_dir) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Refusing reparse point data directory",
            ));
        }
        fs::create_dir_all(&self.data_dir)
    }
}

/// Returns true if `path` or any existing ancestor directory is a symlink/junction/reparse point.
pub fn has_reparse_point_in_chain(path: &Path) -> bool {
    for anc in path.ancestors() {
        if anc.as_os_str().is_empty() {
            continue;
        }
        if is_reparse_point(anc) {
            return true;
        }
    }
    false
}

/// Sets Owner = BUILTIN\Administrators and a protected DACL granting Full Control strictly
/// to NT AUTHORITY\SYSTEM and BUILTIN\Administrators (blocks non-admin read/write/hijack).
#[cfg(windows)]
pub fn harden_data_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
        SetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use windows::Win32::Security::{
        GetSecurityDescriptorDacl, ACL, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
        PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    };

    if has_reparse_point_in_chain(dir) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Refusing to harden reparse point directory",
        ));
    }
    fs::create_dir_all(dir)?;
    if has_reparse_point_in_chain(dir) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Directory became a reparse point during creation",
        ));
    }

    let mut dir_w: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let admin_sid_w: Vec<u16> = "S-1-5-32-544\0".encode_utf16().collect();
    let sddl_w: Vec<u16> = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)\0"
        .encode_utf16()
        .collect();

    unsafe {
        let mut admin_sid = PSID::default();
        ConvertStringSidToSidW(PCWSTR(admin_sid_w.as_ptr()), &mut admin_sid).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("SID error: {e}"))
        })?;

        let mut sd = PSECURITY_DESCRIPTOR::default();
        if let Err(e) = ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl_w.as_ptr()),
            1,
            &mut sd,
            None,
        ) {
            if !admin_sid.0.is_null() {
                let _ = LocalFree(HLOCAL(admin_sid.0));
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("SDDL error: {e}"),
            ));
        }

        let mut dacl_present = false.into();
        let mut dacl_defaulted = false.into();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let dacl_res = GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl, &mut dacl_defaulted);
        let status = if dacl_res.is_ok() && dacl_present.as_bool() && !dacl.is_null() {
            let err = SetNamedSecurityInfoW(
                PWSTR(dir_w.as_mut_ptr()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION
                    | DACL_SECURITY_INFORMATION
                    | PROTECTED_DACL_SECURITY_INFORMATION,
                admin_sid,
                PSID::default(),
                Some(dacl),
                None,
            );
            if err.0 == 0 {
                Ok(())
            } else {
                Err(std::io::Error::from_raw_os_error(err.0 as i32))
            }
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Failed to extract protected DACL",
            ))
        };

        if !sd.0.is_null() {
            let _ = LocalFree(HLOCAL(sd.0));
        }
        if !admin_sid.0.is_null() {
            let _ = LocalFree(HLOCAL(admin_sid.0));
        }
        status
    }
}

#[cfg(not(windows))]
pub fn harden_data_dir(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Returns true if `path` exists and is an NTFS symlink, junction, or other reparse point.
#[cfg(windows)]
pub fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        GetFileAttributesW, FILE_ATTRIBUTE_REPARSE_POINT, INVALID_FILE_ATTRIBUTES,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0
}

#[cfg(not(windows))]
pub fn is_reparse_point(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Atomically writes UTF-8 text to disk using temp file + fsync + MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH.
/// Refuses symlinks/junctions on parent directory or target file to block SYSTEM LPE attacks.
pub fn atomic_write_string(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if has_reparse_point_in_chain(parent) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Refusing atomic write into reparse point directory",
                ));
            }
            fs::create_dir_all(parent)?;
        }
    }
    if is_reparse_point(path) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Refusing atomic write over reparse point file",
        ));
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sieve.tmp");
    let tmp_path = path.with_file_name(format!(
        "{}.tmp.{}.{}",
        file_name,
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));

    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
    }

    let res = replace_file_atomic(&tmp_path, path);
    if res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    res
}

#[cfg(windows)]
fn replace_file_atomic(tmp: &Path, dst: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    if is_reparse_point(dst) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Destination became a reparse point",
        ));
    }

    let tmp_w: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();

    let mut last_err = None;
    for delay_ms in [0u64, 25, 50, 100] {
        if delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }
        if is_reparse_point(dst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Destination became a reparse point",
            ));
        }
        let res = unsafe {
            MoveFileExW(
                PCWSTR(tmp_w.as_ptr()),
                PCWSTR(dst_w.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        match res {
            Ok(()) => return Ok(()),
            Err(e) => {
                let code = e.code().0 & 0xFFFF;
                let io_err = std::io::Error::from_raw_os_error(code);
                if matches!(code, 5 | 32) {
                    last_err = Some(io_err);
                    continue;
                }
                return Err(io_err);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("MoveFileExW failed")))
}

#[cfg(not(windows))]
fn replace_file_atomic(tmp: &Path, dst: &Path) -> std::io::Result<()> {
    fs::rename(tmp, dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_existing_cleanly() {
        let dir = std::env::temp_dir().join(format!("sieve_paths_test_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("backup.json");

        atomic_write_string(&target, "{\"active\":true}").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "{\"active\":true}");

        atomic_write_string(&target, "{\"active\":false}").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "{\"active\":false}");

        if std::env::var_os("SIEVE_KEEP_TEST_FILES").is_none() {
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
