use std::{fs, io, io::Write, os::unix::fs::OpenOptionsExt, path::Path, process::Command};

pub fn root() -> bool {
    unsafe { libc::geteuid() == 0 }
}
pub fn backend() -> &'static str {
    for (bin, label) in [
        ("resolvectl", "systemd-resolved"),
        ("nmcli", "NetworkManager"),
    ] {
        if ["/usr/bin", "/bin"]
            .iter()
            .any(|p| Path::new(p).join(bin).is_file())
        {
            return label;
        }
    }
    "/etc/resolv.conf"
}

const LOCAL: &str = "# Managed by Sieve Linux v1\nnameserver 127.0.0.1\n";
const RESOLV: &str = "/etc/resolv.conf";

// Hard-link the directory entry itself, including symlinks. Never write through
// a link into NetworkManager's or resolved's generated file.
fn switch(path: &Path, enable: bool) -> io::Result<()> {
    let backup = path.with_extension("conf.sieve-backup");
    let staged = path.with_extension("conf.sieve-new");
    let saved = match backup.symlink_metadata() {
        Ok(_) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    };
    if !enable {
        if !saved {
            return Ok(());
        }
        if path.symlink_metadata()?.is_symlink() || fs::read(path)? != LOCAL.as_bytes() {
            return Err(io::Error::other(
                "DNS changed externally. Inspect resolv.conf.sieve-backup",
            ));
        }
        return fs::rename(backup, path);
    }
    if saved {
        return Err(io::Error::other(
            "DNS backup exists. Run --restore-dns first",
        ));
    }
    // Left over from an interrupted run. It is ours and never the live file.
    match fs::remove_file(&staged) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut linked = false;
    let result = (|| {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&staged)?;
        f.write_all(LOCAL.as_bytes())?;
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(fs::Permissions::from_mode(0o644))?;
        f.sync_all()?;
        fs::hard_link(path, &backup)?;
        linked = true;
        fs::rename(&staged, path)
    })();
    if result.is_err() {
        // `path` is untouched here, so a retry must not find our half-finished files.
        let _ = fs::remove_file(&staged);
        if linked {
            let _ = fs::remove_file(&backup);
        }
    }
    result
}
pub fn dns(enable: bool) -> Result<(), String> {
    if !root() {
        return Err("root required".into());
    }
    switch(Path::new(RESOLV), enable).map_err(|e| e.to_string())
}
pub fn service(install: bool) -> io::Result<()> {
    if !root() {
        return Err(io::Error::other("root required"));
    }
    let unit = Path::new("/etc/systemd/system/sieve.service");
    let ctl = |args: &[&str]| -> io::Result<()> {
        if Command::new("/usr/bin/systemctl")
            .args(args)
            .status()?
            .success()
        {
            Ok(())
        } else {
            Err(io::Error::other(format!("systemctl {args:?} failed")))
        }
    };
    let content = include_str!("../../../linux/sieve.service");
    if unit.symlink_metadata().is_ok()
        && (unit.is_symlink() || !fs::read_to_string(unit)?.starts_with("# Sieve Linux unit\n"))
    {
        return Err(io::Error::other("Unmanaged sieve.service"));
    }
    if install {
        if !Path::new("/usr/local/bin/sieve-linux").is_file() {
            return Err(io::Error::other("Run linux/install.sh first"));
        }
        let existed = unit.exists();
        let was_enabled = existed
            && Command::new("/usr/bin/systemctl")
                .args(["is-enabled", "--quiet", "sieve.service"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
        let user_stopped = sieve_core::config::SieveConfig::load_from(Path::new(
            "/var/lib/sieve/config.json",
        ))
        .user_stopped;
        sieve_core::paths::atomic_write_string(unit, content)?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(unit, fs::Permissions::from_mode(0o644))?;
        ctl(&["daemon-reload"])?;
        if user_stopped || (existed && !was_enabled) {
            Ok(())
        } else {
            ctl(&["enable", "--now", "sieve.service"])
        }
    } else {
        if unit.exists() {
            ctl(&["disable", "--now", "sieve.service"])?;
            fs::remove_file(unit)?;
            ctl(&["daemon-reload"])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_preserves_symlink_and_external_edits() {
        let dir = std::env::temp_dir().join(format!(
            "sieve-dns-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let p = dir.join("resolv.conf");
        fs::write(dir.join("source"), "original").unwrap();
        std::os::unix::fs::symlink("source", &p).unwrap();
        switch(&p, true).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), LOCAL);
        assert!(switch(&p, true).is_err());
        fs::write(&p, "external").unwrap();
        assert!(switch(&p, false).is_err());
        fs::write(&p, LOCAL).unwrap();
        switch(&p, false).unwrap();
        assert_eq!(fs::read_link(&p).unwrap(), Path::new("source"));
        assert_eq!(fs::read_to_string(&p).unwrap(), "original");
    }
}
