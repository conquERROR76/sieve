//! User-session updater. The repository is a transport, never a trust anchor.
use crate::update_format::{Release, MAX_SETUP};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sieve_core::paths::{atomic_write_string, has_reparse_point_in_chain, is_reparse_point};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PUBLIC: &[u8; 32] = include_bytes!("../../../assets/update-key.pub");
const DEFAULT_REPO: &str = "conquERROR76/sieve";
const MANIFEST_LIMIT: u64 = 4096;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const AUTO_CHECK_OK_SECS: u64 = 7_200;
const AUTO_CHECK_RETRY_SECS: u64 = 900;

#[derive(Serialize, Deserialize, Default, PartialEq)]
struct Settings {
    repo: String,
    enabled: bool,
}

fn build() -> u16 {
    sieve_core::BUILD.trim().parse().expect("BUILD_NUMBER")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Yerel uygulama klasörü yok.")?
        .join("Sieve");
    let path = base.join("Updates");
    if has_reparse_point_in_chain(&base) || has_reparse_point_in_chain(&path) {
        return Err("Geçersiz güncelleme klasörü.".into());
    }
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    if has_reparse_point_in_chain(&path) {
        return Err("Geçersiz güncelleme klasörü.".into());
    }
    Ok(path)
}
pub(crate) fn repo_id(raw: &str) -> Result<String, String> {
    let raw = raw.trim().trim_end_matches('/');
    let id = if raw.contains("://") {
        let url = reqwest::Url::parse(raw).map_err(|_| "Geçersiz GitHub adresi.")?;
        if url.scheme() != "https"
            || !url.host_str().is_some_and(|h| h.eq_ignore_ascii_case("github.com"))
            || url.port_or_known_default() != Some(443)
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Yalnızca https://github.com/kullanıcı/depo kabul edilir.".into());
        }
        let path = url.path().trim_matches('/');
        let path = path
            .strip_suffix("/releases/latest")
            .or_else(|| path.strip_suffix("/releases"))
            .unwrap_or(path);
        path.strip_suffix(".git").unwrap_or(path).to_string()
    } else {
        let s = raw
            .strip_suffix("/releases/latest")
            .or_else(|| raw.strip_suffix("/releases"))
            .unwrap_or(raw);
        s.strip_suffix(".git").unwrap_or(s).to_string()
    };
    let (owner, project) = id
        .split_once('/')
        .ok_or("GitHub adresi kullanıcı/depo biçiminde olmalı.")?;
    if project.contains('/') {
        return Err("Geçersiz GitHub deposu.".into());
    }
    for part in [owner, project] {
        if part.is_empty()
            || part.len() > 100
            || matches!(part, "." | "..")
            || !part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
        {
            return Err("Geçersiz GitHub deposu.".into());
        }
    }
    Ok(format!("{owner}/{project}"))
}
fn settings() -> Result<Settings, String> {
    let path = dir()?.join("source.json");
    if !path.exists() {
        return Ok(Settings {
            repo: DEFAULT_REPO.to_string(),
            enabled: true,
        });
    }
    let settings: Settings =
        serde_json::from_slice(&read_small(&path)?).map_err(|_| "Güncelleme ayarı okunamadı.")?;
    if !settings.repo.is_empty() && repo_id(&settings.repo)? != settings.repo {
        return Err("Geçersiz depo.".into());
    }
    Ok(settings)
}
fn read_small(path: &Path) -> Result<Vec<u8>, String> {
    if is_reparse_point(path) {
        return Err("Geçersiz dosya yolu.".into());
    }
    let mut bytes = vec![];
    File::open(path)
        .and_then(|f| f.take(MANIFEST_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > MANIFEST_LIMIT as usize {
        return Err("Dosya sınırı aşıldı.".into());
    }
    Ok(bytes)
}
fn write_json(path: &Path, value: impl Serialize) -> Result<(), String> {
    atomic_write_string(
        path,
        &serde_json::to_string(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn release(raw: &[u8], key: &[u8], current: u16) -> Result<Option<Release>, String> {
    let item: Release =
        serde_json::from_slice(raw).map_err(|_| "Güncelleme bildirimi okunamadı.")?;
    item.verify(key)?;
    Ok((item.build > current).then_some(item))
}

fn allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
                    | "github-releases.githubusercontent.com"
            )
        )
}

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(90))
        .user_agent("Sieve-v1-updater")
        .build()
        .map_err(|_| "HTTPS başlatılamadı.".into())
}

// The normal asset URL bypasses api.github.com entirely. On throttling,
// resolve the web redirect without following it and pin both downloads.
fn release_base(repo: &str, location: &str) -> Result<String, String> {
    let prefix = format!("https://github.com/{repo}/releases/tag/");
    let tag = location.strip_prefix(&prefix).filter(|tag| {
        !matches!(*tag, "" | "." | "..") && tag.bytes().all(|b|
            b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
    }).ok_or("GitHub sürüm yönlendirmesi geçersiz.")?;
    Ok(format!("https://github.com/{repo}/releases/download/{tag}"))
}

async fn latest_base(repo: &str) -> Result<String, String> {
    let response = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .user_agent("Sieve-v1-updater")
        .build().map_err(|_| "HTTPS başlatılamadı.")?
        .get(format!("https://github.com/{repo}/releases/latest"))
        .send().await.map_err(|_| "GitHub bağlantısı kurulamadı.")?;
    if !response.status().is_redirection() {
        return Err(format!("GitHub Releases · HTTP {}", response.status()));
    }
    let location = response.headers().get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok()).ok_or("GitHub sürüm etiketi eksik.")?;
    release_base(repo, location)
}

async fn asset(repo: &str, base: &mut String, file: &str) -> Result<reqwest::Response, String> {
    let client = build_client()?;
    let mut response = client.get(format!("{base}/{file}")).send().await
        .map_err(|_| "GitHub bağlantısı kurulamadı.")?;
    if matches!(response.status().as_u16(), 403 | 429) && base.ends_with("/releases/latest/download") {
        *base = latest_base(repo).await?;
        response = client.get(format!("{base}/{file}")).send().await
            .map_err(|_| "GitHub bağlantısı kurulamadı.")?;
    }
    if response.status() != reqwest::StatusCode::OK {
        return Err(format!("GitHub Releases · HTTP {}", response.status().as_u16()));
    }
    Ok(response)
}

async fn manifest(repo: &str, base: &mut String) -> Result<Vec<u8>, String> {
    let mut response = asset(repo, base, "sieve-update.json").await?;
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await.map_err(|_| "İndirme kesildi.")? {
        if (bytes.len() + chunk.len()) as u64 > MANIFEST_LIMIT {
            return Err("İndirme boyutu geçersiz.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn random_hex_suffix() -> String {
    let mut raw = [0u8; 8];
    let _ = SystemRandom::new().fill(&mut raw);
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

fn replace_file_atomic(part: &Path, path: &Path) -> Result<(), String> {
    let src: Vec<u16> = part.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        use windows::{
            core::PCWSTR,
            Win32::Storage::FileSystem::{
                MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
            },
        };
        MoveFileExW(
            PCWSTR(src.as_ptr()),
            PCWSTR(dst.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|e| format!("Güncelleme paketi yerleştirilemedi: {e}"))?;
    }
    Ok(())
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

async fn download_and_verify(repo: &str, base: &mut String, item: &Release, dest: &Path) -> Result<(), String> {
    if is_reparse_point(dest) {
        return Err("Paket yolu geçersiz.".into());
    }
    let mut response = asset(repo, base, &item.filename()).await?;
    let expected_bytes = item.bytes;
    let expected_sha = item.sha256.clone();
    let part = dest.with_file_name(format!(
        "{}.{}.part",
        dest.file_name().and_then(|n| n.to_str()).unwrap_or("update"),
        random_hex_suffix()
    ));
    let part_writer = part.clone();
    let dest_owned = dest.to_path_buf();

    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(8);
    let writer_handle = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let cleanup = |p: &Path| {
            let _ = fs::remove_file(p);
        };
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&part_writer)
        {
            Ok(f) => f,
            Err(e) => return Err(e.to_string()),
        };
        let mut hasher = digest::Context::new(&digest::SHA256);
        let mut total = 0u64;
        while let Some(chunk) = rx.blocking_recv() {
            total = total.saturating_add(chunk.len() as u64);
            if total > expected_bytes || total > MAX_SETUP {
                drop(file);
                cleanup(&part_writer);
                return Err("İndirme boyutu geçersiz.".into());
            }
            if let Err(e) = file.write_all(&chunk) {
                drop(file);
                cleanup(&part_writer);
                return Err(e.to_string());
            }
            hasher.update(&chunk);
        }
        if total != expected_bytes {
            drop(file);
            cleanup(&part_writer);
            return Err("İndirme tamamlanamadı.".into());
        }
        let actual_sha = hex_lower(hasher.finish().as_ref());
        if !actual_sha.eq_ignore_ascii_case(&expected_sha) {
            drop(file);
            cleanup(&part_writer);
            return Err("Güncelleme paketi doğrulanamadı.".into());
        }
        if let Err(e) = file.sync_all() {
            drop(file);
            cleanup(&part_writer);
            return Err(e.to_string());
        }
        drop(file);
        if is_reparse_point(&dest_owned) {
            cleanup(&part_writer);
            return Err("Paket yolu geçersiz.".into());
        }
        if let Err(e) = replace_file_atomic(&part_writer, &dest_owned) {
            cleanup(&part_writer);
            return Err(e);
        }
        Ok(())
    });

    let mut download_err: Option<String> = None;
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if tx.send(chunk.to_vec()).await.is_err() {
                    download_err = Some("İndirme doğrulama hatası.".into());
                    break;
                }
            }
            Ok(None) => break,
            Err(_) => {
                download_err = Some("İndirme kesildi.".into());
                break;
            }
        }
    }
    drop(tx);
    let writer_res = writer_handle.await.map_err(|e| e.to_string())?;
    if let Some(err) = download_err {
        let _ = writer_res;
        return Err(err);
    }
    writer_res?;
    let item_clone = item.clone();
    let verify_path = dest.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || verified_file(&verify_path, &item_clone))
        .await
        .map_err(|e| e.to_string())??;
    Ok(())
}

fn canonical_final_path(file: &File) -> Result<PathBuf, String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{GetFinalPathNameByHandleW, VOLUME_NAME_DOS},
    };
    let handle = HANDLE(file.as_raw_handle());
    let mut buf = vec![0u16; 512];
    loop {
        let len = unsafe { GetFinalPathNameByHandleW(handle, &mut buf, VOLUME_NAME_DOS) } as usize;
        if len == 0 {
            return Err("Paket gerçek yolu okunamadı.".into());
        }
        if len < buf.len() {
            let path_str = String::from_utf16_lossy(&buf[..len]);
            return Ok(PathBuf::from(path_str));
        }
        buf.resize(len + 1, 0);
    }
}

fn ensure_not_reparse_handle(file: &File) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)
            .map_err(|_| "Paket bilgileri okunamadı.".to_string())?;
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err("Paket yolu geçersiz.".into());
    }
    Ok(())
}

// Keep write/delete sharing disabled through ShellExecute, including the UAC prompt.
fn verified_file(path: &Path, item: &Release) -> Result<(File, PathBuf), String> {
    verified_file_in_dir(path, item, &dir()?)
}

fn verified_file_in_dir(
    path: &Path,
    item: &Release,
    allowed_dir: &Path,
) -> Result<(File, PathBuf), String> {
    if is_reparse_point(path) {
        return Err("Paket yolu geçersiz.".into());
    }
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|e| e.to_string())?;
    ensure_not_reparse_handle(&file)?;
    let final_path = canonical_final_path(&file)?;
    let canonical_dir = fs::canonicalize(allowed_dir).map_err(|e| e.to_string())?;
    let parent_ok = final_path
        .parent()
        .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&canonical_dir.to_string_lossy()));
    if !parent_ok {
        return Err("Paket klasör dışına işaret ediyor.".into());
    }
    let mut hasher = digest::Context::new(&digest::SHA256);
    let mut buf = [0u8; 32 * 1024];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        if total > MAX_SETUP || total > item.bytes {
            return Err("Kurulum dosyası boyutu geçersiz.".into());
        }
        hasher.update(&buf[..n]);
    }
    let sha = hex_lower(hasher.finish().as_ref());
    if total != item.bytes || !sha.eq_ignore_ascii_case(&item.sha256) {
        return Err("Kurulum dosyası imzalı özetle uyuşmuyor.".into());
    }
    Ok((file, final_path))
}

#[derive(Serialize, Deserialize, Default)]
struct State {
    repo: String,
    checked: u64,
    #[serde(default)]
    last_error_at: u64,
    message: String,
    ready: Option<Release>,
}
fn last(repo: &str) -> State {
    let state = dir()
        .and_then(|p| read_small(&p.join("state.json")))
        .ok()
        .and_then(|raw| serde_json::from_slice::<State>(&raw).ok());
    state.filter(|s| s.repo == repo).unwrap_or_default()
}
fn status() -> Result<Value, String> {
    let source = settings()?;
    let state = last(&source.repo);
    let ready = state
        .ready
        .filter(|r| r.build > build() && r.verify(PUBLIC).is_ok())
        .map(|r| r.build);
    Ok(
        json!({"build":build(),"repo":source.repo,"enabled":source.enabled,
        "checked":state.checked,"message":state.message,"ready":ready}),
    )
}

#[cfg(test)]
fn write_verified_replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if is_reparse_point(path) {
        return Err("Paket yolu geçersiz.".into());
    }
    let part = path.with_file_name(format!(
        "{}.{}.part",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("update"),
        random_hex_suffix()
    ));
    let res = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&part)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        replace_file_atomic(&part, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&part);
    }
    res
}

#[cfg(test)]
fn cache_or_replace(
    path: &Path,
    item: &Release,
    bytes: &[u8],
    allowed_dir: &Path,
) -> Result<(), String> {
    if !item.matches(bytes) {
        return Err("Güncelleme paketi doğrulanamadı.".into());
    }
    write_verified_replace(path, bytes)?;
    let _ = verified_file_in_dir(path, item, allowed_dir)?;
    Ok(())
}

fn prune_old_setups(folder: &Path, current_build: u16) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if is_reparse_point(&p) {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(rest) = name.strip_prefix("SieveSetup-v1-b") {
            if let Some(num_str) = rest.strip_suffix("-x64.exe") {
                if let Ok(b) = num_str.parse::<u16>() {
                    if b <= current_build {
                        let _ = fs::remove_file(&p);
                    }
                }
            }
        }
    }
}

async fn fetch(repo: &str) -> Result<Option<Release>, String> {
    let repo = repo_id(repo)?;
    let mut base = format!("https://github.com/{repo}/releases/latest/download");
    let manifest = manifest(&repo, &mut base).await?;
    let Some(item) = release(&manifest, PUBLIC, build())? else {
        return Ok(None);
    };
    let folder = dir()?;
    let path = folder.join(item.filename());
    let cached_ok = if path.exists() {
        let p_check = path.clone();
        let i_check = item.clone();
        let f_check = folder.clone();
        tokio::task::spawn_blocking(move || verified_file_in_dir(&p_check, &i_check, &f_check).is_ok())
            .await
            .unwrap_or(false)
    } else {
        false
    };
    if cached_ok {
        return Ok(Some(item));
    }
    download_and_verify(&repo, &mut base, &item, &path).await?;
    Ok(Some(item))
}

async fn check(automatic: bool) -> Result<Value, String> {
    let folder = dir()?;
    let lock_path = folder.join("check.lock");
    if is_reparse_point(&lock_path) {
        return Err("Geçersiz kilit dosyası yolu.".into());
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&lock_path)
        .map_err(|e| e.to_string())?;
    ensure_not_reparse_handle(&lock)?;
    lock.try_lock()
        .map_err(|_| "Güncelleme kontrolü zaten sürüyor.")?;
    let source = settings()?;
    let previous = last(&source.repo);
    let ts = now();
    if automatic {
        if !source.enabled {
            return status();
        }
        if previous.last_error_at > previous.checked
            && ts.saturating_sub(previous.last_error_at) < AUTO_CHECK_RETRY_SECS
        {
            return status();
        }
        if previous.last_error_at <= previous.checked
            && ts.saturating_sub(previous.checked) < AUTO_CHECK_OK_SECS
        {
            return status();
        }
    }
    if source.repo.is_empty() {
        return Err("Önce GitHub deposunu kaydedin.".into());
    }
    let outcome = fetch(&source.repo).await;
    if settings()? != source {
        return Err("Güncelleme kaynağı değişti.".into());
    }
    let finish_ts = now();
    let (checked, last_error_at, message, ready) = match outcome {
        Ok(None) => {
            prune_old_setups(&folder, build());
            let stale_v1 = folder.join("SieveSetup-v1.exe");
            if stale_v1.exists() && !is_reparse_point(&stale_v1) {
                let _ = fs::remove_file(&stale_v1);
            }
            (finish_ts, 0, "Sieve güncel.".into(), None)
        }
        Ok(Some(item)) => {
            prune_old_setups(&folder, build());
            (
                finish_ts,
                0,
                "Güncelleme indirildi ve imzası doğrulandı.".into(),
                Some(item),
            )
        }
        Err(error) => (previous.checked, finish_ts, error, previous.ready),
    };
    write_json(
        &folder.join("state.json"),
        State {
            repo: source.repo,
            checked,
            last_error_at,
            message,
            ready,
        },
    )?;
    status()
}

fn install(expected: u64) -> Result<Value, String> {
    use windows::{
        core::PCWSTR,
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let repo = settings()?.repo;
    if repo.is_empty() {
        return Err("Kaynak ayarlanmamış.".into());
    }
    let item = last(&repo)
        .ready
        .filter(|r| r.build > build() && u64::from(r.build) == expected)
        .ok_or("Kurulabilir yeni sürüm bulunamadı.")?;
    item.verify(PUBLIC)?;
    let path = dir()?.join(item.filename());
    let (_lock, final_path) = verified_file(&path, &item)?;
    let final_str = final_path.to_string_lossy();
    let launch_path = if let Some(stripped) = final_str.strip_prefix(r"\\?\") {
        let b = stripped.as_bytes();
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
            stripped.to_string()
        } else {
            return Err("Desteklenmeyen paket yolu.".into());
        }
    } else {
        final_str.into_owned()
    };
    let wide: Vec<u16> = launch_path.encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            windows::core::w!("runas"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) <= 32 {
        return Err("Windows kurulumu başlatmadı veya onay verilmedi.".into());
    }
    Ok(json!({"started":true}))
}

pub async fn handle(command: &str, payload: &Value) -> Result<Value, String> {
    match command {
        "update_status" => status(),
        "update_save" => {
            let raw = payload["repo"].as_str().ok_or("Depo eksik.")?;
            let repo = if raw.trim().is_empty() {
                String::new()
            } else {
                repo_id(raw)?
            };
            let enabled = !repo.is_empty() && payload["enabled"].as_bool() == Some(true);
            write_json(&dir()?.join("source.json"), Settings { repo, enabled })?;
            status()
        }
        "update_check" => check(false).await,
        "update_auto_check" => check(true).await,
        "update_install" => {
            let expected = payload["build"].as_u64().ok_or("Derleme eksik.")?;
            tokio::task::spawn_blocking(move || install(expected))
                .await
                .map_err(|e| e.to_string())?
        }
        _ => Err("Bilinmeyen güncelleme işlemi.".into()),
    }
}
pub async fn monitor(notify: impl Fn(u64)) {
    let mut announced = None;
    loop {
        if settings().is_ok_and(|s| s.enabled) {
            if let Ok(state) = check(true).await {
                if let Some(build) = state["ready"].as_u64() {
                    if announced != Some(build) {
                        notify(build);
                        announced = Some(build);
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    #[test]
    fn redirect_stays_in_configured_repository() {
        let prefix = "https://github.com/org/project/releases/tag/";
        assert_eq!(release_base("org/project", &format!("{prefix}v1.1.0")).unwrap(),
            "https://github.com/org/project/releases/download/v1.1.0");
        for tag in ["", "..", "../other", "v1?x", "%2f", "v1#x"] {
            assert!(release_base("org/project", &format!("{prefix}{tag}")).is_err());
        }
        assert!(release_base("other/repo", &format!("{prefix}v1")).is_err());
    }

    #[test]
    fn only_github_release_paths() {
        assert_eq!(
            repo_id("https://github.com/org/project/releases/").unwrap(),
            "org/project"
        );
        assert_eq!(
            repo_id("https://GITHUB.COM/org/project/releases/latest/").unwrap(),
            "org/project"
        );
        assert_eq!(
            repo_id("https://github.com/org/project.git").unwrap(),
            "org/project"
        );
        assert_eq!(
            repo_id("org/project/releases").unwrap(),
            "org/project"
        );
        assert_eq!(
            repo_id("org/project.git").unwrap(),
            "org/project"
        );
        for bad in [
            "../t",
            "a/b/z",
            "a/b?x",
            "a/%23",
            "a/b#x",
            "http://github.com/a/b",
            "https://evil.com/a/b",
            "https://u@github.com/a/b",
            "https://github.com:8443/a/b",
            "a/b\\c",
        ] {
            assert!(repo_id(bad).is_err(), "expected error for {bad}");
        }
        for bad in [
            "https://github.com.fake.tld/",
            "http://github.com/",
            "https://github.com:8443/",
            "https://u@github.com/",
        ] {
            assert!(!allowed(&reqwest::Url::parse(bad).unwrap()));
        }
        assert!(allowed(
            &reqwest::Url::parse("https://release-assets.githubusercontent.com/ok").unwrap()
        ));
    }
    #[test]
    fn signed_release_gate() {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let public = key.public_key().as_ref();
        let mut r = Release {
            build: 4,
            filename: Some(crate::update_format::default_setup_filename()),
            bytes: 3,
            sha256: crate::update_format::sha256(b"abc"),
            signature: String::new(),
        };
        r.signature = STANDARD.encode(key.sign(r.message().as_bytes()).as_ref());
        let bytes = serde_json::to_vec(&r).unwrap();
        let item = release(&bytes, public, 3).unwrap().unwrap();
        assert!(item.matches(b"abc"));
        assert!(!item.matches(b"xyz"));
        assert!(release(&bytes, public, 4).unwrap().is_none());
        assert!(release(&bytes, public, 5).unwrap().is_none());
        assert!(release(&bytes, PUBLIC, 3).is_err());
        r.build = 5;
        assert!(release(&serde_json::to_vec(&r).unwrap(), public, 3).is_err());
        assert!(release(b"{}", public, 3).is_err());
    }
    #[test]
    fn corrupt_cached_setup_is_atomically_replaced() {
        let folder = std::env::temp_dir().join(format!(
            "sieve-update-test-{}-{}",
            std::process::id(),
            random_hex_suffix()
        ));
        fs::create_dir_all(&folder).unwrap();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let good = b"valid-installer-bytes";
        let mut item = Release {
            build: 4,
            filename: Some(crate::update_format::default_setup_filename()),
            bytes: good.len() as u64,
            sha256: crate::update_format::sha256(good),
            signature: String::new(),
        };
        item.signature = STANDARD.encode(key.sign(item.message().as_bytes()).as_ref());
        let path = folder.join("cached-release.bin");
        fs::write(&path, b"corrupt-partial").unwrap();
        assert!(verified_file_in_dir(&path, &item, &folder).is_err());
        assert!(cache_or_replace(&path, &item, b"wrong-bytes", &folder).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"corrupt-partial");
        cache_or_replace(&path, &item, good, &folder).unwrap();
        assert!(verified_file_in_dir(&path, &item, &folder).is_ok());
        assert_eq!(fs::read(&path).unwrap(), good);
    }
}
