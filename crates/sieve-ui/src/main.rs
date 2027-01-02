#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod flyout;
mod qr;
mod history;
mod update_format;
mod updates;
#[cfg(windows)]
mod tray_labels;

use serde::{Deserialize, Serialize};
use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, WindowBuilder};
use wry::{PageLoadEvent, WebContext, WebViewBuilder};
#[cfg(windows)]
use wry::{WebViewBuilderExtWindows, WebViewExtWindows};

use sieve_core::config::{normalize_domain, suggest_root_domain, HotspotMode, SieveConfig};
use sieve_core::diagnostics;
use sieve_core::doh::DohClient;
use sieve_core::ipc::{self, IpcRequest, IpcResponse};
use sieve_core::log_bus::LogBus;
use sieve_core::matcher::{DomainMatcher, ExclusionShield};
use sieve_core::sni_proxy::SniProxy;
use sieve_core::strategies::StrategyStore;
use sieve_core::win_net;

fn speed_cancel() -> &'static tokio::sync::watch::Sender<()> {
    static CHANNEL: std::sync::OnceLock<tokio::sync::watch::Sender<()>> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| tokio::sync::watch::channel(()).0)
}

const DASHBOARD_HTML: &str = include_str!("../ui/index.html");
const WEBVIEW2_BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

const TRAY_MUTEX: &str = "Local\\Sieve_Tray_Mutex";
const TRAY_QUIT_EVENT: &str = "Local\\Sieve_Tray_Quit";
const TRAY_MINIMIZED_NOTICE_EVENT: &str = "Local\\Sieve_Tray_Minimized_Notice";
const LEGACY_V2_TRAY_QUIT_EVENT: &str = "Local\\Sieve_V2_Tray_Quit";
const DASHBOARD_MUTEX: &str = "Local\\Sieve_Dashboard_Mutex";
const DASHBOARD_SHOW_EVENT: &str = "Local\\Sieve_Dashboard_Show";
const DASHBOARD_QUIT_EVENT: &str = "Local\\Sieve_Dashboard_Quit";

#[derive(Debug, Deserialize)]
struct UiBridgeRequest {
    id: u64,
    cmd: String,
    #[serde(default)]
    payload: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct UiBridgeResponse {
    id: u64,
    ok: bool,
    error: Option<String>,
    data: serde_json::Value,
}

#[derive(Debug)]
enum UserEvent {
    JsResponse(String),
    WebViewReady,
    UpdateIcon(bool),
    UpdateIconStage(u8),
    SetTheme(String),
    ShowWindow,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    QuitAll,
}

fn main() {
    // Non-elevated UI process should never hammer %ProgramData%\Sieve\sieve.log
    LogBus::global().set_file_enabled(false);

    let args: Vec<String> = env::args().collect();
    let first = args
        .get(1)
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if first == "--version" || first == "--check-ui" {
        attach_parent_console();
        println!(
            "Sieve UI v{} · Derleme {}",
            env!("CARGO_PKG_VERSION"),
            sieve_core::BUILD.trim()
        );
        return;
    }

    if first == "--quit-tray" || first == "--quit-all" {
        #[cfg(windows)]
        {
            win_sync::signal_named_event(DASHBOARD_QUIT_EVENT);
            win_sync::signal_named_event(TRAY_QUIT_EVENT);
            win_sync::signal_named_event(LEGACY_V2_TRAY_QUIT_EVENT);
            // Wait up to 3s for existing processes to actually exit so installer overwrites cleanly
            if first == "--quit-all" {
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(3) {
                    let tray_free = !win_sync::mutex_exists(TRAY_MUTEX);
                    let dash_free = !win_sync::mutex_exists(DASHBOARD_MUTEX);
                    if tray_free && dash_free {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        return;
    }

    if first == "--elevate-restore-dns" {
        elevate_restore_dns();
        return;
    }

    if first == "--apply-admin-config" {
        let exit_code = match args.get(2) {
            Some(path) => apply_admin_config_file(std::path::Path::new(path)),
            None => 2,
        };
        std::process::exit(exit_code);
    }

    if first == "--tray" {
        run_tray_mode();
        return;
    }

    run_dashboard_mode();
}

#[cfg(windows)]
fn resolve_service_exe() -> Result<PathBuf, String> {
    let beside = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("sieve-service.exe")));
    let prog_files = env::var("ProgramFiles")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let fallback = prog_files.join("Sieve").join("sieve-service.exe");
    if let Some(p) = beside.filter(|p| p.exists()) {
        Ok(p)
    } else if fallback.exists() {
        Ok(fallback)
    } else {
        Err("sieve-service.exe bulunamadı. Lütfen SieveSetup-v1.exe ile kurun.".to_string())
    }
}

#[cfg(windows)]
fn elevate_restore_dns() {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let svc_path = match resolve_service_exe() {
        Ok(p) => p,
        Err(e) => {
            show_fatal_error_dialog(&e);
            return;
        }
    };
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = svc_path
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let params: Vec<u16> = "--restore-dns\0".encode_utf16().collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
fn elevate_restore_dns() {}

#[cfg(windows)]
fn apply_admin_config_file(path: &std::path::Path) -> i32 {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };

    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    const MAX_CFG_BYTES: u64 = 512 * 1024;

    if sieve_core::paths::is_reparse_point(path) {
        return 3;
    }
    let Ok(file) = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        return 4;
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.is_err()
        || (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    {
        return 5;
    }
    let mut buf = Vec::new();
    if file.take(MAX_CFG_BYTES + 1).read_to_end(&mut buf).is_err()
        || buf.len() as u64 > MAX_CFG_BYTES
    {
        return 6;
    }
    let Ok(cfg) = serde_json::from_slice::<SieveConfig>(&buf) else {
        return 7;
    };
    if cfg.validate().is_err() {
        return 8;
    }
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return 9;
    };
    match rt.block_on(async {
        tokio::time::timeout(
            Duration::from_secs(10),
            ipc::send_request(&IpcRequest::UpdateConfig { config: cfg }),
        )
        .await
    }) {
        Ok(Ok(IpcResponse { ok: true, .. })) => {
            win_net::notify_internet_settings_changed();
            0
        }
        _ => 10,
    }
}

#[cfg(not(windows))]
fn apply_admin_config_file(_path: &std::path::Path) -> i32 {
    1
}

#[cfg(windows)]
fn elevate_apply_config(cfg: &SieveConfig) -> Result<(), String> {
    use ring::rand::{SecureRandom, SystemRandom};
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    cfg.validate()?;
    let json = serde_json::to_vec(cfg).map_err(|e| e.to_string())?;
    let mut rand_bytes = [0u8; 8];
    let _ = SystemRandom::new().fill(&mut rand_bytes);
    let suffix: String = rand_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let dir = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(env::temp_dir)
        .join("Sieve");
    if sieve_core::paths::has_reparse_point_in_chain(&dir) {
        return Err("Geçersiz geçici ayar klasörü.".into());
    }
    let _ = std::fs::create_dir_all(&dir);
    let tmp_path = dir.join(format!("admin-cfg-{suffix}.json"));
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&tmp_path)
            .map_err(|e| e.to_string())?;
        f.write_all(&json)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
    }
    let read_lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&tmp_path);

    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let params_str = format!("--apply-admin-config \"{}\"", tmp_path.to_string_lossy());
    let params: Vec<u16> = params_str.encode_utf16().chain(Some(0)).collect();
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let launch_res = unsafe { ShellExecuteExW(&mut sei) };
    let result = if launch_res.is_err() || sei.hProcess.is_invalid() {
        Err("Yönetici (UAC) onayı verilmedi.".into())
    } else {
        unsafe {
            let _ = WaitForSingleObject(sei.hProcess, INFINITE);
            let mut code: u32 = 1;
            let ok = GetExitCodeProcess(sei.hProcess, &mut code).is_ok() && code == 0;
            let _ = CloseHandle(sei.hProcess);
            if ok {
                win_net::notify_internet_settings_changed();
                Ok(())
            } else {
                Err(format!("Yönetici ayar uygulaması başarısız (kod {code})."))
            }
        }
    };
    drop(read_lock);
    let _ = std::fs::remove_file(&tmp_path);
    result
}

#[cfg(not(windows))]
fn elevate_apply_config(_cfg: &SieveConfig) -> Result<(), String> {
    Err("Yalnızca Windows üzerinde desteklenir.".into())
}

#[cfg(windows)]
fn elevate_service_command(arg: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let svc_path = resolve_service_exe()?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = svc_path
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let params: Vec<u16> = arg.encode_utf16().chain(Some(0)).collect();
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let launch_res = unsafe { ShellExecuteExW(&mut sei) };
    if launch_res.is_err() || sei.hProcess.is_invalid() {
        return Err("Yönetici (UAC) onayı verilmedi veya servis işlemi başlatılamadı.".into());
    }
    unsafe {
        let _ = WaitForSingleObject(sei.hProcess, INFINITE);
        let mut code: u32 = 1;
        let ok = GetExitCodeProcess(sei.hProcess, &mut code).is_ok() && code == 0;
        let _ = CloseHandle(sei.hProcess);
        if ok {
            Ok(())
        } else {
            Err(format!("Servis işlemi tamamlanamadı (çıkış kodu: {code})."))
        }
    }
}

#[cfg(windows)]
fn elevate_start_service() -> Result<(), String> {
    elevate_service_command("--start-service")
}

#[cfg(windows)]
fn elevate_stop_full() -> Result<(), String> {
    elevate_service_command("--stop-full")
}

#[cfg(not(windows))]
fn elevate_start_service() -> Result<(), String> {
    Err("Yalnızca Windows üzerinde desteklenir.".into())
}

#[cfg(not(windows))]
fn elevate_stop_full() -> Result<(), String> {
    Err("Yalnızca Windows üzerinde desteklenir.".into())
}

#[cfg(windows)]
fn attach_parent_console() {
    use windows::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_UNKNOWN};
    use windows::Win32::System::Console::{AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
    unsafe {
        if let Ok(h) = GetStdHandle(STD_OUTPUT_HANDLE) {
            if !h.is_invalid() && GetFileType(h) != FILE_TYPE_UNKNOWN {
                return;
            }
        }
        let _ = AttachConsole(u32::MAX);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn webview_data_dir() -> PathBuf {
    let dir = env::var("LOCALAPPDATA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Sieve")
        .join("WebView2");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn show_fatal_error_dialog(msg: &str) {
    let log_dir = env::var("LOCALAPPDATA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Sieve");
    let _ = std::fs::create_dir_all(&log_dir);
    let _ = std::fs::write(log_dir.join("ui-error.log"), msg);

    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let title: Vec<u16> = "Sieve Hata\0".encode_utf16().collect();
        let body: Vec<u16> = msg.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let _ = MessageBoxW(
                None,
                PCWSTR(body.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn ensure_tray_running() {
    #[cfg(windows)]
    if win_sync::mutex_exists(TRAY_MUTEX) {
        return;
    }
    if let Ok(exe) = env::current_exe() {
        let _ = Command::new(exe).arg("--tray").spawn();
    }
}

#[cfg(windows)]
fn has_webview2_runtime() -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
    use winreg::RegKey;

    const SUBKEY: &str =
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

    let checks = [
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_32KEY),
    ];
    for (hive, flags) in checks {
        if let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(SUBKEY, flags) {
            if let Ok(ver) = key.get_value::<String, _>("pv") {
                let v = ver.trim();
                if !v.is_empty() && v != "0.0.0.0" {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn has_webview2_runtime() -> bool {
    true
}

#[cfg(windows)]
fn offer_webview2_download(detail: Option<&str>) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONWARNING, MB_YESNO, SW_SHOWNORMAL,
    };

    let mut msg = String::from(
        "Sieve kontrol paneli için Microsoft Edge WebView2 Runtime gereklidir \
         (Windows 11'de hazır gelir; bazı Windows 10 sürümlerinde kurulu olmayabilir).\n\n\
         Resmi Microsoft WebView2 Evergreen kurulum dosyasını şimdi indirmek ister misiniz?",
    );
    if let Some(d) = detail {
        msg.push_str("\n\nTeknik detay: ");
        msg.push_str(d);
    }
    let title: Vec<u16> = "Sieve — WebView2 Runtime Gerekli\0".encode_utf16().collect();
    let body: Vec<u16> = msg.encode_utf16().chain(Some(0)).collect();
    unsafe {
        if MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_YESNO | MB_ICONWARNING,
        ) == IDYES
        {
            let verb: Vec<u16> = "open\0".encode_utf16().collect();
            let url: Vec<u16> = WEBVIEW2_BOOTSTRAPPER_URL
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let _ = ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(url.as_ptr()),
                PCWSTR::null(),
                None,
                SW_SHOWNORMAL,
            );
        }
    }
}

#[cfg(not(windows))]
fn offer_webview2_download(_detail: Option<&str>) {}

#[cfg(windows)]
mod splash {
    use std::sync::Mutex;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDeviceCaps,
        InvalidateRect, SelectObject, SetBkMode, SetDIBitsToDevice, SetTextColor, UpdateWindow,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DIB_RGB_COLORS,
        DT_CENTER, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_NORMAL, LOGPIXELSX, PAINTSTRUCT,
        SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, SetPropW, WM_ERASEBKGND, WM_PAINT,
    };

    const SPLASH_SUBCLASS_ID: usize = 0x51E7;
    const BG_COLOR: COLORREF = COLORREF(0x000F0D0D); // #0D0D0F (ByKyo black) in BGR
    const BG_RGB: [u8; 3] = [13, 13, 15];
    const TEXT_COLOR: COLORREF = COLORREF(0x00F7F5F5); // #F5F5F7 in BGR
    const MUTED_COLOR: COLORREF = COLORREF(0x0000DDFF); // #FFDD00 (ByKyo yellow) in BGR
    const CAPTION_COLOR: u32 = 0x000F0C0C; // #0c0c0f in BGR
    const WINDOW_BORDER_COLOR: u32 = 0x002F2727; // #27272f in BGR

    static LOGO_CACHE: Mutex<Option<(usize, Vec<u8>)>> = Mutex::new(None);

    fn cached_badge_bgra(size: usize) -> Vec<u8> {
        let mut guard = LOGO_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((cached_sz, ref bytes)) = *guard {
            if cached_sz == size {
                return bytes.clone();
            }
        }
        let rgba = crate::render_elek_rgba(size, true);
        let mut bgra = vec![0u8; size * size * 4];
        for i in 0..(size * size) {
            let s = i * 4;
            let a = rgba[s + 3] as f32 / 255.0;
            let r = (rgba[s] as f32 * a + BG_RGB[0] as f32 * (1.0 - a)).round() as u8;
            let g = (rgba[s + 1] as f32 * a + BG_RGB[1] as f32 * (1.0 - a)).round() as u8;
            let b = (rgba[s + 2] as f32 * a + BG_RGB[2] as f32 * (1.0 - a)).round() as u8;
            bgra[s] = b;
            bgra[s + 1] = g;
            bgra[s + 2] = r;
            bgra[s + 3] = 255;
        }
        *guard = Some((size, bgra.clone()));
        bgra
    }

    /// Applies dark or light titlebar & window chrome across Windows 10 (1809–22H2) and Windows 11 (21H2–25H2).
    pub fn apply_window_theme(raw_hwnd: isize, dark: bool) {
        let hwnd = HWND(raw_hwnd as *mut _);
        unsafe {
            let flag: i32 = if dark { 1 } else { 0 };
            if DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(20),
                &flag as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            )
            .is_err()
            {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(19),
                    &flag as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
            }
            let prop: Vec<u16> = "UseImmersiveDarkModeColors\0".encode_utf16().collect();
            let _ = SetPropW(
                hwnd,
                PCWSTR(prop.as_ptr()),
                HANDLE(if dark { 1 } else { 0 } as *mut _),
            );
            let cap = if dark { CAPTION_COLOR } else { 0x00F6F2EEu32 };
            let bdr = if dark { WINDOW_BORDER_COLOR } else { 0x00E1D5CBu32 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(35),
                &cap as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(34),
                &bdr as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    pub fn apply_dark_window_chrome(raw_hwnd: isize) {
        apply_window_theme(raw_hwnd, true);
    }

    pub fn install(raw_hwnd: isize) {
        let hwnd = HWND(raw_hwnd as *mut _);
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(splash_proc), SPLASH_SUBCLASS_ID, 0);
            let _ = InvalidateRect(hwnd, None, true);
            let _ = UpdateWindow(hwnd);
        }
    }

    pub fn remove(raw_hwnd: isize) {
        let hwnd = HWND(raw_hwnd as *mut _);
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(splash_proc), SPLASH_SUBCLASS_ID);
            let _ = InvalidateRect(hwnd, None, false);
        }
        if let Ok(mut g) = LOGO_CACHE.lock() {
            *g = None;
        }
    }

    unsafe extern "system" fn splash_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);

                let mem_dc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, w, h);
                let old_bmp = SelectObject(mem_dc, bmp);

                let bg_brush = CreateSolidBrush(BG_COLOR);
                let _ = FillRect(mem_dc, &rc, bg_brush);
                let _ = DeleteObject(bg_brush);

                let dpi = GetDeviceCaps(hdc, LOGPIXELSX).clamp(72, 288);
                let badge_px = ((72 * dpi + 48) / 96).clamp(56, 160);
                let badge_half = badge_px / 2;
                let cx = w / 2;
                let cy = h / 2 - ((20 * dpi + 48) / 96);

                let bgra = cached_badge_bgra(badge_px as usize);
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: badge_px,
                        biHeight: -badge_px,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    bmiColors: [Default::default()],
                };
                SetDIBitsToDevice(
                    mem_dc,
                    cx - badge_half,
                    cy - badge_half,
                    badge_px as u32,
                    badge_px as u32,
                    0,
                    0,
                    0,
                    badge_px as u32,
                    bgra.as_ptr().cast(),
                    &bmi,
                    DIB_RGB_COLORS,
                );

                let _ = SetBkMode(mem_dc, TRANSPARENT);
                let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();

                let title_h = (22 * dpi + 48) / 96;
                let title_font = CreateFontW(
                    -title_h,
                    0,
                    0,
                    0,
                    FW_BOLD.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET.0 as u32,
                    0,
                    0,
                    CLEARTYPE_QUALITY.0 as u32,
                    0,
                    PCWSTR(face.as_ptr()),
                );
                let old_font = SelectObject(mem_dc, title_font);
                let _ = SetTextColor(mem_dc, TEXT_COLOR);
                let mut title_txt: Vec<u16> = "Sieve".encode_utf16().collect();
                let title_top = cy + badge_half + ((10 * dpi + 48) / 96);
                let title_bot = title_top + ((34 * dpi + 48) / 96);
                let mut title_rc = RECT {
                    left: 0,
                    top: title_top,
                    right: w,
                    bottom: title_bot,
                };
                let _ = DrawTextW(
                    mem_dc,
                    &mut title_txt,
                    &mut title_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(mem_dc, old_font);
                let _ = DeleteObject(title_font);

                let sub_h = (13 * dpi + 48) / 96;
                let sub_font = CreateFontW(
                    -sub_h,
                    0,
                    0,
                    0,
                    FW_NORMAL.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET.0 as u32,
                    0,
                    0,
                    CLEARTYPE_QUALITY.0 as u32,
                    0,
                    PCWSTR(face.as_ptr()),
                );
                let old_font2 = SelectObject(mem_dc, sub_font);
                let _ = SetTextColor(mem_dc, MUTED_COLOR);
                let mut sub_txt: Vec<u16> = "Arayüz hazırlanıyor…".encode_utf16().collect();
                let mut sub_rc = RECT {
                    left: 0,
                    top: title_bot,
                    right: w,
                    bottom: title_bot + ((26 * dpi + 48) / 96),
                };
                let _ = DrawTextW(
                    mem_dc,
                    &mut sub_txt,
                    &mut sub_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(mem_dc, old_font2);
                let _ = DeleteObject(sub_font);

                let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
                SelectObject(mem_dc, old_bmp);
                let _ = DeleteObject(bmp);
                let _ = DeleteDC(mem_dc);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
        }
    }
}

fn allow_webview_navigation(uri: &str, allow_initial_html: &AtomicBool) -> bool {
    if uri.is_empty() || uri == "about:blank" {
        return true;
    }
    // Edge WebView2 fires NavigationStarting with `data:text/html;...` for NavigateToString().
    // Allow it strictly once for the bundled DASHBOARD_HTML, then reject all subsequent data: or external navigations.
    if uri.starts_with("data:text/html") && allow_initial_html.swap(false, Ordering::SeqCst) {
        return true;
    }
    false
}

fn run_dashboard_mode() {
    #[cfg(windows)]
    let _single_guard = {
        match win_sync::try_acquire_mutex(DASHBOARD_MUTEX) {
            Some(g) => g,
            None => {
                win_sync::signal_named_event(DASHBOARD_SHOW_EVENT);
                return;
            }
        }
    };

    if !has_webview2_runtime() {
        offer_webview2_download(None);
        return;
    }

    // Lightweight 2-worker Tokio runtime (instead of scaling to all CPU cores)
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("ui tokio runtime"),
    );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    #[cfg(windows)]
    {
        let show_proxy = proxy.clone();
        std::thread::spawn(move || {
            if let Some(ev) = win_sync::open_or_create_event(DASHBOARD_SHOW_EVENT) {
                while win_sync::wait_event(ev.0, u32::MAX) {
                    let _ = show_proxy.send_event(UserEvent::ShowWindow);
                }
            }
        });

        let quit_proxy = proxy.clone();
        std::thread::spawn(move || {
            if let Some(ev) = win_sync::open_or_create_event(DASHBOARD_QUIT_EVENT) {
                if win_sync::wait_event(ev.0, u32::MAX) {
                    let _ = quit_proxy.send_event(UserEvent::QuitAll);
                }
            }
        });
    }

    let mut wb = WindowBuilder::new()
        .with_title("Sieve — Gürültüyü süz, İnterneti özgürleştir.")
        .with_decorations(false)
        .with_resizable(true)
        .with_inner_size(tao::dpi::LogicalSize::new(1080.0, 730.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(900.0, 620.0))
        .with_visible(false)
        .with_background_color((13, 13, 15, 255))
        .with_theme(Some(tao::window::Theme::Dark));

    if let Some(icon) = load_window_icon(false) {
        wb = wb.with_window_icon(Some(icon));
    }

    let window = match wb.build(&event_loop) {
        Ok(w) => w,
        Err(e) => {
            show_fatal_error_dialog(&format!("Sieve penceresi oluşturulamadı:\n{}", e));
            return;
        }
    };

    // Paint instant dark branded native splash (~30ms) with ZERO white flash before WebView2 boots!
    #[cfg(windows)]
    let raw_hwnd = {
        use tao::platform::windows::WindowExtWindows;
        let h = window.hwnd();
        splash::apply_dark_window_chrome(h);
        splash::install(h);
        window.set_visible(true);
        window.set_theme(Some(tao::window::Theme::Dark));
        h
    };
    #[cfg(not(windows))]
    window.set_visible(true);

    #[cfg(windows)]
    let mut window_hicons = (
        windows::Win32::UI::WindowsAndMessaging::HICON::default(),
        windows::Win32::UI::WindowsAndMessaging::HICON::default(),
    );
    #[cfg(windows)]
    apply_window_hicons_stage(raw_hwnd, 0, &mut window_hicons);

    let rt_ipc = Arc::clone(&rt);
    let ipc_proxy = proxy.clone();
    let ready_proxy = proxy.clone();
    let icon_proxy = proxy.clone();
    let allow_initial_html = Arc::new(AtomicBool::new(true));
    let nav_allow = Arc::clone(&allow_initial_html);
    let load_allow = Arc::clone(&allow_initial_html);
    let ready_allow = Arc::clone(&allow_initial_html);
    let rt_tray = Arc::clone(&rt);
    let mut web_context = WebContext::new(Some(webview_data_dir()));
    let mut wv_builder = WebViewBuilder::with_web_context(&mut web_context)
        // Hide child WebView2 HWND until HTML is painted so our dark native splash stays visible!
        .with_visible(false)
        // Inline HTML avoids Network Service, WPAD/PAC lookup, DNS, and custom protocol round-trips completely!
        .with_html(DASHBOARD_HTML)
        .with_background_color((13, 13, 15, 255))
        .with_devtools(false)
        .with_drag_drop_handler(|_| true)
        .with_navigation_handler(move |uri| allow_webview_navigation(&uri, &nav_allow))
        .with_new_window_req_handler(|_| false)
        .with_on_page_load_handler(move |ev, _| {
            if matches!(ev, PageLoadEvent::Finished) {
                load_allow.store(false, Ordering::SeqCst);
                let _ = ready_proxy.send_event(UserEvent::WebViewReady);
            }
        })
        .with_ipc_handler(move |req| {
            let body = req.body().to_string();
            let rt_inner = Arc::clone(&rt_ipc);
            let p_inner = ipc_proxy.clone();
            let ip_inner = icon_proxy.clone();
            if body.contains("\"ui_ready\"") {
                let _ = p_inner.send_event(UserEvent::WebViewReady);
            }
            rt_inner.spawn(async move {
                let parsed = match serde_json::from_str::<UiBridgeRequest>(&body) {
                    Ok(r) => r,
                    Err(e) => {
                        let resp = UiBridgeResponse {
                            id: 0,
                            ok: false,
                            error: Some(e.to_string()),
                            data: serde_json::Value::Null,
                        };
                        if let Ok(json) = serde_json::to_string(&resp) {
                            let _ = p_inner.send_event(UserEvent::JsResponse(json));
                        }
                        return;
                    }
                };

                let cmd_name = parsed.cmd.clone();
                if matches!(
                    cmd_name.as_str(),
                    "set_window_theme"
                        | "window_drag"
                        | "window_minimize"
                        | "window_toggle_maximize"
                        | "window_close"
                ) {
                    match cmd_name.as_str() {
                        "set_window_theme" => {
                            let t = parsed
                                .payload
                                .get("theme")
                                .and_then(|v| v.as_str())
                                .unwrap_or("dark")
                                .to_string();
                            let _ = ip_inner.send_event(UserEvent::SetTheme(t));
                        }
                        "window_drag" => {
                            let _ = ip_inner.send_event(UserEvent::WindowDrag);
                        }
                        "window_minimize" => {
                            let _ = ip_inner.send_event(UserEvent::WindowMinimize);
                        }
                        "window_toggle_maximize" => {
                            let _ = ip_inner.send_event(UserEvent::WindowToggleMaximize);
                        }
                        "window_close" => {
                            let _ = ip_inner.send_event(UserEvent::WindowClose);
                        }
                        _ => {}
                    }
                    let resp = UiBridgeResponse {
                        id: parsed.id,
                        ok: true,
                        error: None,
                        data: serde_json::json!({ "ok": true }),
                    };
                    if let Ok(json) = serde_json::to_string(&resp) {
                        let _ = p_inner.send_event(UserEvent::JsResponse(json));
                    }
                    return;
                }
                let resp = handle_ui_command(parsed).await;
                if matches!(
                    cmd_name.as_str(),
                    "get_status"
                        | "start_engine"
                        | "stop_engine"
                        | "emergency_restore"
                        | "set_gsb_wifi" | "toggle_social_crisis_mode" | "toggle_eduroam_gaming_mode"
                ) && resp.ok
                {
                    if let Some(running) = resp.data.get("running").and_then(|v| v.as_bool()) {
                        let _ = ip_inner.send_event(UserEvent::UpdateIcon(running));
                    }
                }
                if let Ok(json) = serde_json::to_string(&resp) {
                    let _ = p_inner.send_event(UserEvent::JsResponse(json));
                }
            });
        });

    #[cfg(windows)]
    {
        wv_builder = wv_builder
            .with_theme(wry::Theme::Dark)
            .with_browser_accelerator_keys(false)
            .with_additional_browser_args(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,OptimizationHints,MediaRouter,CalculateNativeWinOcclusion \
                 --no-proxy-server --disable-background-networking --disable-extensions --disable-plugins \
                 --disable-default-apps --disable-component-update --disable-sync --no-first-run",
            );
    }

    let webview = match wv_builder.build(&window) {
        Ok(wv) => wv,
        Err(e) => {
            #[cfg(windows)]
            splash::remove(raw_hwnd);
            let msg = e.to_string();
            if !has_webview2_runtime() || msg.contains("0x80070002") || msg.to_lowercase().contains("webview2") {
                offer_webview2_download(Some(&msg));
            } else {
                show_fatal_error_dialog(&format!(
                    "Sieve arayüzü (WebView2) başlatılamadı:\n{}\n\nMicrosoft Edge WebView2 Runtime kurulu olduğundan emin olun.",
                    msg
                ));
            }
            return;
        }
    };

    // Fallback reveal timer in case a WebView2 build delays PageLoadEvent::Finished
    let fallback_proxy = proxy.clone();
    let anim_proxy = proxy.clone();
    let rt_anim = Arc::clone(&rt);
    rt.spawn(async move {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let _ = fallback_proxy.send_event(UserEvent::WebViewReady);
    });

    let forced_quit = Arc::new(AtomicBool::new(false));
    let mut webview_shown = false;
    let mut last_icon_running: Option<bool> = Some(false);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::WebViewReady) => {
                ready_allow.store(false, Ordering::SeqCst);
                if !webview_shown {
                    webview_shown = true;
                    let _ = webview.set_visible(true);
                    let _ = webview.focus();
                    #[cfg(windows)]
                    splash::remove(raw_hwnd);
                    rt_tray.spawn(async {
                        let (min_to_tray, user_stopped) = match tokio::time::timeout(
                            Duration::from_millis(1200),
                            ipc::send_request(&IpcRequest::GetConfig),
                        )
                        .await
                        {
                            Ok(Ok(IpcResponse { ok: true, data, .. })) => (
                                data.get("minimize_to_tray_on_close")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(true),
                                data.get("user_stopped")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false),
                            ),
                            _ => {
                                let c = SieveConfig::load();
                                let stopped = win_net::read_user_stopped_state().unwrap_or(c.user_stopped);
                                (c.minimize_to_tray_on_close, stopped)
                            }
                        };
                        if min_to_tray && !user_stopped {
                            ensure_tray_running();
                        }
                    });
                }
            }
            Event::UserEvent(UserEvent::UpdateIcon(running)) => {
                if last_icon_running != Some(running) {
                    last_icon_running = Some(running);
                    if running {
                        let p = anim_proxy.clone();
                        rt_anim.spawn(async move {
                            for stage in 1u8..=4u8 {
                                let _ = p.send_event(UserEvent::UpdateIconStage(stage));
                                if stage < 4 {
                                    tokio::time::sleep(Duration::from_millis(130)).await;
                                }
                            }
                        });
                    } else {
                        let _ = anim_proxy.send_event(UserEvent::UpdateIconStage(0));
                    }
                }
            }
            Event::UserEvent(UserEvent::UpdateIconStage(stage)) => {
                #[cfg(windows)]
                apply_window_hicons_stage(raw_hwnd, stage, &mut window_hicons);
                #[cfg(not(windows))]
                if let Some(icon) = load_window_icon_stage(stage) {
                    window.set_window_icon(Some(icon));
                }
            }
            Event::UserEvent(UserEvent::SetTheme(theme_name)) => {
                let (tao_theme, is_dark) = match theme_name.as_str() {
                    "light" => (Some(tao::window::Theme::Light), false),
                    "system" => (None, !win_prefers_light_theme()),
                    _ => (Some(tao::window::Theme::Dark), true),
                };
                window.set_theme(tao_theme);
                #[cfg(windows)]
                {
                    splash::apply_window_theme(raw_hwnd, is_dark);
                    let _ = webview.set_theme(if is_dark {
                        wry::Theme::Dark
                    } else {
                        wry::Theme::Light
                    });
                }
                let _ = is_dark;
            }
            Event::UserEvent(UserEvent::JsResponse(json)) => {
                let safe_json = json
                    .replace('\u{2028}', "\\u2028")
                    .replace('\u{2029}', "\\u2029")
                    .replace('<', "\\u003c");
                let script = format!("window.__sieveReply && window.__sieveReply({});", safe_json);
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::ShowWindow) => {
                window.set_minimized(false);
                window.set_visible(true);
                window.set_focus();
            }
            Event::UserEvent(UserEvent::WindowDrag) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::WindowMinimize) => {
                window.set_minimized(true);
            }
            Event::UserEvent(UserEvent::WindowToggleMaximize) => {
                window.set_maximized(!window.is_maximized());
            }
            Event::UserEvent(UserEvent::QuitAll) => {
                forced_quit.store(true, Ordering::SeqCst);
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::WindowClose)
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let _ = &web_context;
                if forced_quit.load(Ordering::SeqCst) {
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                let rt_cfg = Arc::clone(&rt);
                let (min_to_tray, is_running, user_stopped) = rt_cfg.block_on(async {
                    let running = match tokio::time::timeout(
                        Duration::from_millis(1000),
                        ipc::send_request(&IpcRequest::GetStatus),
                    )
                    .await
                    {
                        Ok(Ok(IpcResponse { ok: true, data, .. })) => data
                            .get("running")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        _ => false,
                    };
                    let (min_tray, stopped) = match tokio::time::timeout(
                        Duration::from_millis(1000),
                        ipc::send_request(&IpcRequest::GetConfig),
                    )
                    .await
                    {
                        Ok(Ok(IpcResponse { ok: true, data, .. })) => (
                            data.get("minimize_to_tray_on_close")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(true),
                            data.get("user_stopped")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false),
                        ),
                        _ => {
                            let c = SieveConfig::load();
                            let stopped = win_net::read_user_stopped_state().unwrap_or(c.user_stopped);
                            (c.minimize_to_tray_on_close, stopped)
                        }
                    };
                    (min_tray, running, stopped)
                });
                if user_stopped || !is_running {
                    #[cfg(windows)]
                    if user_stopped {
                        win_sync::signal_named_event(TRAY_QUIT_EVENT);
                        win_sync::signal_named_event(LEGACY_V2_TRAY_QUIT_EVENT);
                    }
                } else if min_to_tray {
                    ensure_tray_running();
                    #[cfg(windows)]
                    {
                        let wait_start = Instant::now();
                        while !win_sync::mutex_exists(TRAY_MUTEX)
                            && wait_start.elapsed() < Duration::from_millis(1500)
                        {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        std::thread::sleep(Duration::from_millis(120));
                        win_sync::signal_named_event(TRAY_MINIMIZED_NOTICE_EVENT);
                    }
                } else {
                    let rt_stop = Arc::clone(&rt);
                    rt_stop.block_on(async {
                        let _ = tokio::time::timeout(
                            Duration::from_secs(6),
                            ipc::send_request(&IpcRequest::FullStop),
                        )
                        .await;
                    });
                    if let Err(e) = elevate_stop_full() {
                        show_fatal_error_dialog(&format!(
                            "Sieve tamamen durdurulamadı:\n{e}\n\nPencere açık bırakıldı."
                        ));
                        return;
                    }
                    win_net::notify_internet_settings_changed();
                    #[cfg(windows)]
                    {
                        win_sync::signal_named_event(TRAY_QUIT_EVENT);
                        win_sync::signal_named_event(LEGACY_V2_TRAY_QUIT_EVENT);
                    }
                }
                *control_flow = ControlFlow::Exit;
            }
            #[cfg(windows)]
            Event::LoopDestroyed => unsafe {
                if !window_hicons.0.is_invalid() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(window_hicons.0);
                    window_hicons.0 = Default::default();
                }
                if !window_hicons.1.is_invalid() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(window_hicons.1);
                    window_hicons.1 = Default::default();
                }
            },
            _ => {}
        }
    });
}

async fn handle_ui_command(req: UiBridgeRequest) -> UiBridgeResponse {
    let id = req.id;
    let reply_ok = |data: serde_json::Value| UiBridgeResponse {
        id,
        ok: true,
        error: None,
        data,
    };
    let reply_err = |msg: String| UiBridgeResponse {
        id,
        ok: false,
        error: Some(msg),
        data: serde_json::Value::Null,
    };

    // UI-local helpers (always reliable inside interactive user session)
    match req.cmd.as_str() {
        "copy_to_clipboard" => {
            let text = req
                .payload
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            return match copy_text_to_clipboard(text) {
                Ok(()) => reply_ok(serde_json::json!({ "copied": true })),
                Err(e) => reply_err(e),
            };
        }
        "render_qr" => {
            let text = req
                .payload
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            return reply_ok(serde_json::json!({ "svg": qr::render_qr_svg(text) }));
        }
        "normalize_domain" => {
            let raw = req
                .payload
                .get("domain")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let normalized = normalize_domain(raw);
            let root_suggestion = normalized.as_deref().and_then(suggest_root_domain);
            return reply_ok(serde_json::json!({
                "normalized": normalized,
                "root_suggestion": root_suggestion
            }));
        }
        "ui_ready" => {
            return reply_ok(serde_json::json!({ "ready": true }));
        }
        "open_ms_settings" => {
            // Strict hardcoded URI — never pass arbitrary URLs to ShellExecuteW!
            open_allowed_uri("ms-settings:network-mobilehotspot");
            return reply_ok(serde_json::json!({ "opened": true }));
        }
        "open_support_url" => {
            // Strict hardcoded URI — never pass arbitrary URLs to ShellExecuteW!
            open_allowed_uri("https://buymeacoffee.com/bykyo");
            return reply_ok(serde_json::json!({ "opened": true }));
        }
        "open_feedback_url" => {
            // Strict hardcoded URI — never pass arbitrary URLs to ShellExecuteW!
            open_allowed_uri("https://github.com/conquERROR76/sieve/issues/new/choose");
            return reply_ok(serde_json::json!({ "opened": true }));
        }
        "open_github_url" => {
            // Strict hardcoded URI — never pass arbitrary URLs to ShellExecuteW!
            open_allowed_uri("https://github.com/conquERROR76/sieve");
            return reply_ok(serde_json::json!({ "opened": true }));
        }
        "update_status" | "update_save" | "update_check" | "update_auto_check" | "update_install" => {
            return match updates::handle(&req.cmd, &req.payload).await {
                Ok(value) => reply_ok(value),
                Err(e) => reply_err(e),
            };
        }
        "get_history" => {
            return match tokio::task::spawn_blocking(history::list).await {
                Ok(Ok(value)) => reply_ok(value),
                Ok(Err(e)) => reply_err(e),
                Err(e) => reply_err(e.to_string()),
            };
        }
        "cancel_gsb_speed" => {
            speed_cancel().send_replace(());
            return reply_ok(serde_json::json!({"cancelled":true}));
        }
        "gsb_speed" => {
            let mut cancel = speed_cancel().subscribe();
            let Ok(IpcResponse { ok: true, data, .. }) = ipc::send_request(&IpcRequest::GetStatus).await else {
                return reply_err("Sieve servisine ulaşılamadı.".into());
            };
            let Ok(st) = serde_json::from_value::<sieve_core::engine::EngineStatus>(data) else {
                return reply_err("Servis durumunu kontrol edin.".into());
            };
            if !st.running || !st.skip_system_dns || st.isp_preset != sieve_core::config::IspPreset::GsbWifi {
                return reply_err("Önce GSBWiFi profilini etkinleştirin.".into());
            }
            let Some(port) = st.pac_url.strip_prefix("http://127.0.0.1:")
                .and_then(|s| s.strip_suffix("/sieve.pac"))
                .and_then(|s| s.parse::<u16>().ok()) else {
                return reply_err("Yerel proxy portu okunamadı.".into());
            };
            let result = tokio::select! {
                biased;
                _ = cancel.changed() => return reply_err("Ölçüm iptal edildi.".into()),
                result = sieve_core::gsb::compare_download(port) => result,
            };
            return match result {
                Ok(report) => {
                    let mut data = serde_json::json!(report);
                    let outcome = tokio::task::spawn_blocking(move || history::record_speed(report.direct_mbps, report.sieve_mbps)).await;
                    if !matches!(outcome, Ok(Ok(()))) { data["history_error"] = true.into(); }
                    reply_ok(data)
                },
                Err(e) => reply_err(e),
            };
        }
        "open_captive_portal" => {
            open_allowed_uri("https://wifi.gsb.gov.tr");
            return reply_ok(serde_json::json!({ "opened": true }));
        }
        "save_text_file" => {
            let content = req
                .payload
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let default_name = req
                .payload
                .get("default_name")
                .and_then(|v| v.as_str())
                .unwrap_or("sieve-loglar.txt")
                .to_string();
            let res = tokio::task::spawn_blocking(move || save_text_dialog(&default_name, &content))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            return match res {
                Ok(Some(path)) => reply_ok(serde_json::json!({ "saved": true, "path": path })),
                Ok(None) => reply_ok(serde_json::json!({ "saved": false })),
                Err(e) => reply_err(e),
            };
        }
        "ui_memory" => {
            return reply_ok(serde_json::json!({
                "ui_memory_mb": win_net::current_process_memory_mb()
            }));
        }
        "elevate_apply_config" => {
            let cfg: SieveConfig = match serde_json::from_value(req.payload.clone()) {
                Ok(c) => c,
                Err(e) => return reply_err(e.to_string()),
            };
            let res = tokio::task::spawn_blocking(move || elevate_apply_config(&cfg))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            return match res {
                Ok(()) => reply_ok(serde_json::json!({ "applied": true })),
                Err(e) => reply_err(e),
            };
        }
        "full_stop_all" => {
            // 1. Stop engine & restore DNS/PAC/Firewall over IPC if service is reachable.
            let mut remaining: Vec<String> = Vec::new();
            if let Ok(Ok(resp)) = tokio::time::timeout(
                Duration::from_secs(12),
                ipc::send_request(&IpcRequest::FullStop),
            )
            .await
            {
                if resp.ok {
                    if let Some(arr) = resp.data.get("remaining_steps").and_then(|v| v.as_array()) {
                        for item in arr {
                            if let Some(s) = item.as_str() {
                                remaining.push(s.to_string());
                            }
                        }
                    }
                } else if let Some(e) = resp.error {
                    remaining.push(e);
                }
            }
            // 2. Stop SieveService via SCM, set Manual, disable recovery, guarantee DNS/PAC/FW/ports.
            let svc_res = tokio::task::spawn_blocking(elevate_stop_full)
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            if let Err(e) = svc_res {
                remaining.push(format!("Arka plan servisi durdurulamadı: {e}"));
                return reply_err(format!(
                    "Tam durdurma tamamlanamadı — kalan adımlar: {}",
                    remaining.join(" · ")
                ));
            }
            win_net::notify_internet_settings_changed();
            #[cfg(windows)]
            {
                win_sync::signal_named_event(TRAY_QUIT_EVENT);
                win_sync::signal_named_event(LEGACY_V2_TRAY_QUIT_EVENT);
            }
            // Close dashboard right after delivering the success response.
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(200)).await;
                #[cfg(windows)]
                win_sync::signal_named_event(DASHBOARD_QUIT_EVENT);
            });
            return reply_ok(serde_json::json!({ "stopped": true }));
        }
        "ensure_service_running" => {
            if matches!(
                tokio::time::timeout(
                    Duration::from_millis(1500),
                    ipc::send_request(&IpcRequest::GetStatus),
                )
                .await,
                Ok(Ok(IpcResponse { ok: true, .. }))
            ) {
                return reply_ok(serde_json::json!({
                    "ready": true,
                    "already_running": true
                }));
            }
            let start_res = tokio::task::spawn_blocking(elevate_start_service)
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            if let Err(e) = start_res {
                return reply_err(e);
            }
            for _ in 0..42 {
                tokio::time::sleep(Duration::from_millis(350)).await;
                if matches!(
                    tokio::time::timeout(
                        Duration::from_millis(1200),
                        ipc::send_request(&IpcRequest::GetStatus),
                    )
                    .await,
                    Ok(Ok(IpcResponse { ok: true, .. }))
                ) {
                    ensure_tray_running();
                    return reply_ok(serde_json::json!({
                        "ready": true,
                        "already_running": false
                    }));
                }
            }
            return reply_err(
                "SieveService başlatılamadı (zaman aşımı). Yönetici olarak SieveSetup.exe çalıştırın.".into(),
            );
        }
        _ => {}
    }

    let ipc_req = match req.cmd.as_str() {
        "get_status" => IpcRequest::GetStatus,
        "start_engine" => IpcRequest::StartEngine,
        "stop_engine" => IpcRequest::StopEngine,
        "get_config" => IpcRequest::GetConfig,
        "update_config" => match serde_json::from_value::<SieveConfig>(req.payload.clone()) {
            Ok(cfg) => IpcRequest::UpdateConfig { config: cfg },
            Err(e) => return reply_err(e.to_string()),
        },
        "toggle_eduroam_gaming_mode" => IpcRequest::ToggleEduroamGamingMode {
            enabled: req.payload["enabled"].as_bool().unwrap_or(false),
        },
        "mark_diag_issue" => IpcRequest::MarkDiagIssue {
            note: req.payload["note"].as_str().unwrap_or_default().to_owned(),
        },
        "export_diag_archive" => IpcRequest::ExportDiagArchive,
        "export_config" => IpcRequest::ExportConfig,
        "import_config" => IpcRequest::ImportConfig {
            json: req
                .payload
                .get("json")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        },
        "test_domain" => IpcRequest::TestDomain {
            domain: req
                .payload
                .get("domain")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        },
        "reset_strategy" => IpcRequest::ResetStrategy {
            domain: req
                .payload
                .get("domain")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        },
        "reset_all_strategies" => IpcRequest::ResetAllStrategies,
        "run_health_scan" => IpcRequest::RunHealthScan,
        "ping_doh" => IpcRequest::PingDoh,
        "benchmark_dns" => IpcRequest::BenchmarkDns,
        "run_dns_leak_test" => IpcRequest::RunDnsLeakTest {
            extended: req
                .payload
                .get("extended")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        },
        "audit_wifi_security" => IpcRequest::AuditWifiSecurity,
        "get_daily_stats" => IpcRequest::GetDailyStats,
        "scan_missing_cdns" => IpcRequest::ScanMissingCdns {
            window_secs: req
                .payload
                .get("window_secs")
                .and_then(|v| v.as_u64())
                .unwrap_or(30),
        },
        "get_logs" => IpcRequest::GetLogs {
            since_seq: req
                .payload
                .get("since_seq")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        },
        "clear_logs" => IpcRequest::ClearLogs,
        "flush_dns" => IpcRequest::FlushDns,
        "emergency_restore" => IpcRequest::EmergencyRestore,
        "get_hotspot_status" => IpcRequest::GetHotspotStatus,
        "toggle_hotspot" => {
            let enabled = req
                .payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mode = req
                .payload
                .get("mode")
                .and_then(|v| serde_json::from_value::<HotspotMode>(v.clone()).ok())
                .unwrap_or(HotspotMode::DnsAndProxy);
            let allow_lan = req
                .payload
                .get("allow_lan")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            IpcRequest::ToggleHotspot {
                enabled,
                mode,
                allow_lan,
            }
        }
        "get_adapters" => IpcRequest::GetAdapters,
        "scan_conflicts" => IpcRequest::ScanConflicts,
        "get_exclusion_shield" => IpcRequest::GetExclusionShield,
        "get_strategies" => IpcRequest::GetStrategies,
        "get_diagnostic_bundle" => IpcRequest::GetDiagnosticBundle,
        "get_app_traffic" => IpcRequest::GetAppTraffic,
        "clear_app_traffic" => IpcRequest::ClearAppTraffic,
        "set_gsb_wifi" => IpcRequest::SetGsbWifi {
            enabled: match req.payload.get("enabled").and_then(|v| v.as_bool()) {
                Some(enabled) => enabled,
                None => return reply_err("GSBWiFi seçimi eksik.".into()),
            },
        },
        "run_gsbwifi_probe" => IpcRequest::RunGsbWifiProbe,
        "detect_local_relays" => IpcRequest::DetectLocalRelays,
        "batch_test_domains" => {
            let domains: Vec<String> = req
                .payload
                .get("domains")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            IpcRequest::BatchTestDomains { domains }
        }
        "toggle_social_crisis_mode" => {
            let enabled = req
                .payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            IpcRequest::ToggleSocialCrisisMode { enabled }
        }
        "run_discord_diag" => IpcRequest::RunDiscordDiag,
        "test_relay" => IpcRequest::TestRelay {
            url: req
                .payload
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        },
        "get_discord_bridge_status" => {
            let clients = tokio::task::spawn_blocking(|| {
                sieve_core::discord_bridge::user_appdata_root()
                    .map(|root| sieve_core::discord_bridge::inspect_discord_clients(&root))
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default();
            return reply_ok(serde_json::json!({ "clients": clients }));
        }
        "toggle_discord_bridge" => {
            let enabled = req
                .payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            IpcRequest::ToggleDiscordBridge { enabled }
        }
        "toggle_ad_block" => {
            let enabled = req
                .payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            IpcRequest::ToggleAdBlock { enabled }
        }
        "get_virtual_lan_status" => IpcRequest::GetVirtualLanStatus,
        "start_virtual_lan_host" => {
            let room_name = req
                .payload
                .get("room_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let game_port = req
                .payload
                .get("game_port")
                .and_then(|v| v.as_u64())
                .unwrap_or(25565) as u16;
            let proto = req
                .payload
                .get("proto")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or(sieve_core::virtual_lan::LanProto::Tcp);
            let tunnel_port = req
                .payload
                .get("tunnel_port")
                .and_then(|v| v.as_u64())
                .map(|p| p as u16);
            IpcRequest::StartVirtualLanHost {
                room_name,
                game_port,
                proto,
                tunnel_port,
            }
        }
        "join_virtual_lan" => {
            let invite_code = req
                .payload
                .get("invite_code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let local_port = req
                .payload
                .get("local_port")
                .and_then(|v| v.as_u64())
                .map(|p| p as u16);
            IpcRequest::JoinVirtualLan {
                invite_code,
                local_port,
            }
        }
        "stop_virtual_lan" => IpcRequest::StopVirtualLan,
        other => return reply_err(format!("Bilinmeyen komut: {}", other)),
    };

    match ipc::send_request(&ipc_req).await {
        Ok(IpcResponse { ok: true, mut data, .. }) => {
            // Refresh interactive-session WinINet proxy state immediately on engine/config changes!
            if matches!(
                req.cmd.as_str(),
                "start_engine"
                    | "stop_engine"
                    | "update_config"
                    | "import_config"
                    | "toggle_hotspot"
                    | "set_gsb_wifi" | "toggle_social_crisis_mode" | "toggle_eduroam_gaming_mode"
                    | "emergency_restore"
            ) {
                win_net::notify_internet_settings_changed();
            }
            if req.cmd == "set_gsb_wifi" {
                if let Some(ms) = data["dns_ms"].as_u64() {
                    if !matches!(tokio::task::spawn_blocking(move || history::record_dns(ms)).await, Ok(Ok(()))) {
                        data["history_error"] = true.into();
                    }
                }
            }
            if req.cmd == "get_status" {
                let running = data["running"].as_bool().unwrap_or(false);
                let latency = data["metrics"]["avg_latency_ms"].as_u64().unwrap_or(0);
                let count = data["metrics"]["total_bypassed"].as_u64().unwrap_or(0);
                let auto_dns = data["gsb_auto_dns_ms"].as_u64();
                let new_dns = {
                    #[cfg(windows)]
                    let tray_active = win_sync::mutex_exists(TRAY_MUTEX);
                    #[cfg(not(windows))]
                    let tray_active = false;
                    if tray_active {
                        None
                    } else {
                        static DASH_LAST_GSB_DNS: std::sync::OnceLock<
                            std::sync::Mutex<(bool, Option<u64>)>,
                        > = std::sync::OnceLock::new();
                        let lock = DASH_LAST_GSB_DNS
                            .get_or_init(|| std::sync::Mutex::new((false, None)));
                        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        let (had_status, prev_dns) = *guard;
                        *guard = (true, auto_dns);
                        auto_dns.filter(|_| had_status && auto_dns != prev_dns)
                    }
                };
                if running && (new_dns.is_some() || (latency > 0 && count > 0)) {
                    tokio::task::spawn_blocking(move || {
                        if let Some(ms) = new_dns {
                            let _ = history::record_dns(ms);
                        }
                        if latency > 0 && count > 0 {
                            let _ = history::record_quality(latency, count);
                        }
                    });
                }
            }
            // Merge interactive-user Chrome/Edge/Brave/Firefox DoH detection because SieveService runs as LocalSystem!
            if req.cmd == "run_health_scan" {
                let user_browsers = tokio::task::spawn_blocking(diagnostics::detect_browser_doh)
                    .await
                    .unwrap_or_default();
                if let Some(obj) = data.as_object_mut() {
                    obj.insert(
                        "browser_doh".to_string(),
                        serde_json::to_value(user_browsers).unwrap_or_default(),
                    );
                }
            }
            // Apply or clean up %APPDATA%\discord*\settings.json in the interactive user's session!
            if req.cmd == "toggle_discord_bridge" {
                let enabled = req
                    .payload
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let port = data["discord_bridge_port"]
                    .as_u64()
                    .map(|p| p as u16)
                    .unwrap_or(sieve_core::discord_bridge::DEFAULT_DISCORD_BRIDGE_PORT);
                let res = tokio::task::spawn_blocking(move || {
                    let Some(root) = sieve_core::discord_bridge::user_appdata_root() else {
                        return Err("APPDATA dizini bulunamadı.".to_string());
                    };
                    sieve_core::discord_bridge::configure_discord_settings_in(&root, enabled, port)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                match res {
                    Ok(clients) => {
                        if let Some(obj) = data.as_object_mut() {
                            obj.insert(
                                "discord_clients".to_string(),
                                serde_json::to_value(clients).unwrap_or_default(),
                            );
                        }
                    }
                    Err(e) => {
                        if let Some(obj) = data.as_object_mut() {
                            obj.insert(
                                "discord_settings_error".to_string(),
                                serde_json::Value::String(e),
                            );
                        }
                    }
                }
            }
            reply_ok(data)
        }
        Ok(IpcResponse {
            ok: false,
            error,
            ..
        }) => reply_err(error.unwrap_or_else(|| "Servis hatası".into())),
        Err(e) => {
            let service_unavailable = matches!(
                e.kind(),
                std::io::ErrorKind::NotFound
                    | std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::ConnectionReset
            ) || matches!(e.raw_os_error(), Some(2) | Some(231) | Some(232) | Some(233));
            if !service_unavailable {
                return reply_err(format!("SieveService iletişim hatası: {}", e));
            }
            standalone_fallback(id, &req.cmd, &req.payload).await
        }
    }
}

async fn standalone_fallback(
    id: u64,
    cmd: &str,
    payload: &serde_json::Value,
) -> UiBridgeResponse {
    let ok = |data: serde_json::Value| UiBridgeResponse {
        id,
        ok: true,
        error: None,
        data,
    };
    let err = |msg: &str| UiBridgeResponse {
        id,
        ok: false,
        error: Some(msg.to_string()),
        data: serde_json::Value::Null,
    };

    match cmd {
        "get_status" => {
            let cfg = SieveConfig::load();
            let hs = tokio::task::spawn_blocking(win_net::detect_hotspot_adapter)
                .await
                .unwrap_or_else(|_| win_net::HotspotInterfaceInfo {
                    active: false,
                    alias: None,
                    ip: None,
                    prefix_len: 24,
                    lan_ip: None,
                    lan_prefix_len: 24,
                    client_count: 0,
                    clients: Vec::new(),
                });
            let port = cfg.hotspot_sharing.proxy_port.max(1024);
            ok(serde_json::json!({
                "service_connected": false,
                "running": false,
                "gsb_auto_enabled": cfg.gsb_auto_enabled,
                "gsb_installed": cfg.gsb_restore.is_some(),
                "gsb_auto_status": if cfg.gsb_auto_enabled { "Servis bağlı değil" } else { "Kapalı" },
                "gsb_auto_dns_ms": serde_json::Value::Null,
                "operation_mode": cfg.operation_mode,
                "social_media_crisis_mode": cfg.social_media_crisis_mode,
                "isp_preset": cfg.isp_preset,
                "skip_system_dns": cfg.skip_system_dns,
                "doh_fail_open": false,
                "active_rules": cfg.all_enabled_domains().len(),
                "session_auto_domains": 0,
                "pac_url": format!("http://127.0.0.1:{}/sieve.pac", port),
                "hotspot_active": hs.active,
                "hotspot_sharing_enabled": cfg.hotspot_sharing.enabled,
                "hotspot_ip": hs.ip,
                "hotspot_setup_url": hs.ip.as_ref().map(|i| format!("http://{}:{}/setup", i, port)),
                "hotspot_pac_url": hs.ip.as_ref().map(|i| format!("http://{}:{}/sieve.pac", i, port)),
                "hotspot_clients": hs.client_count,
                "metrics": { "active_connections": 0, "total_bypassed": 0, "avg_latency_ms": 0, "http_active": false },
                "service_memory_mb": 0.0,
                "doh_provider": cfg.doh_provider.label(),
                "version": format!("{} (Derleme {})", env!("CARGO_PKG_VERSION"), sieve_core::BUILD.trim())
            }))
        }
        "get_config" => ok(serde_json::to_value(SieveConfig::load()).unwrap_or_default()),
        "export_config" => match serde_json::to_string_pretty(&SieveConfig::load()) {
            Ok(json) => ok(serde_json::json!({ "json": json })),
            Err(e) => err(&e.to_string()),
        },
        "update_config" => match serde_json::from_value::<SieveConfig>(payload.clone()) {
            Ok(cfg) => {
                if let Err(e) = cfg.validate() {
                    return err(&e);
                }
                match cfg.save() {
                    Ok(()) => ok(serde_json::json!({ "saved": true, "service_connected": false })),
                    Err(e) => err(&format!("Ayar kaydedilemedi (yetki/disk): {}", e)),
                }
            }
            Err(e) => err(&e.to_string()),
        },
        "test_domain" => {
            let domain = payload
                .get("domain")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let doh = Arc::new(DohClient::default());
            let store = Arc::new(StrategyStore::new(true));
            let proxy = SniProxy::new(
                Arc::new(DomainMatcher::new()),
                Arc::new(ExclusionShield::default()),
                doh,
                store,
                0,
                0,
                false,
            );
            let res = proxy.test_domain(domain).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "run_health_scan" => {
            let doh = Arc::new(DohClient::default());
            let res = diagnostics::run_health_scan(&doh).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "ping_doh" => {
            let doh = Arc::new(DohClient::default());
            ok(serde_json::to_value(doh.ping_all_providers().await).unwrap_or_default())
        }
        "benchmark_dns" => {
            let res = diagnostics::run_dns_benchmark().await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "run_dns_leak_test" => {
            let extended = payload
                .get("extended")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let res = diagnostics::run_dns_leak_test(extended).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "audit_wifi_security" => {
            let doh = Arc::new(DohClient::default());
            let res = diagnostics::run_wifi_security_audit(&doh, Vec::new(), None).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "get_daily_stats" => {
            let stats = tokio::task::spawn_blocking(|| {
                diagnostics::DailyStatsStore::load().last_7_days()
            })
            .await
            .unwrap_or_default();
            ok(serde_json::to_value(stats).unwrap_or_default())
        }
        "get_adapters" => {
            let adapters = tokio::task::spawn_blocking(win_net::scan_adapters)
                .await
                .unwrap_or_default();
            ok(serde_json::to_value(adapters).unwrap_or_default())
        }
        "get_hotspot_status" => {
            let hs = tokio::task::spawn_blocking(win_net::detect_hotspot_adapter)
                .await
                .unwrap_or_else(|_| win_net::HotspotInterfaceInfo {
                    active: false,
                    alias: None,
                    ip: None,
                    prefix_len: 24,
                    lan_ip: None,
                    lan_prefix_len: 24,
                    client_count: 0,
                    clients: Vec::new(),
                });
            ok(serde_json::to_value(hs).unwrap_or_default())
        }
        "scan_conflicts" => {
            let conflicts = tokio::task::spawn_blocking(win_net::detect_conflicts)
                .await
                .unwrap_or_default();
            ok(serde_json::to_value(conflicts).unwrap_or_default())
        }
        "get_exclusion_shield" => {
            let cfg = SieveConfig::load();
            let shield = ExclusionShield::default();
            shield.update_from_config(&cfg.exclusion_shield);
            ok(serde_json::to_value(shield.snapshot()).unwrap_or_default())
        }
        "get_strategies" => {
            let store = StrategyStore::new(true);
            ok(serde_json::to_value(store.snapshot()).unwrap_or_default())
        }
        "flush_dns" => {
            win_net::flush_dns_cache();
            ok(serde_json::json!({ "flushed": true }))
        }
        "get_logs" => ok(serde_json::json!([{
            "seq": 1,
            "line": "Bilgi: SieveService henüz çalışmıyor. Salt okunur önizleme ve canlı teşhis modundasınız."
        }])),
        "reset_all_strategies" => {
            let store = StrategyStore::new(true);
            store.clear();
            ok(serde_json::json!({ "cleared": true }))
        }
        "reset_strategy" => {
            let domain = payload.get("domain").and_then(|v| v.as_str()).unwrap_or("");
            let store = StrategyStore::new(true);
            ok(serde_json::json!({ "removed": store.remove(domain) }))
        }
        "get_diagnostic_bundle" => {
            let text = format!(
                "=== Sieve Teşhis Raporu (v1 (Derleme {})) ===\nDurum: Önizleme Modu (SieveService bağlı değil)\n",
                sieve_core::BUILD.trim()
            );
            ok(serde_json::json!({ "text": text }))
        }
        "scan_missing_cdns" => err("Eksik CDN taraması için SieveService'in çalışıyor olması gerekir."),
        "run_gsbwifi_probe" => {
            let doh = Arc::new(DohClient::default());
            let res = diagnostics::run_gsbwifi_probe(&doh).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "detect_local_relays" => {
            let res = diagnostics::detect_local_relays().await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "run_discord_diag" => {
            let doh = Arc::new(DohClient::default());
            let res = diagnostics::run_discord_diagnostics(&doh).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "test_relay" => {
            let url = payload
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let doh = DohClient::default();
            let res = sieve_core::upstream_tunnel::test_relay_connection(&url, &doh, 8080).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "toggle_discord_bridge" => {
            err("Discord Güncelleme Köprüsü için SieveService'in çalışıyor olması gerekir.")
        }
        "toggle_ad_block" => {
            let enabled = payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut cfg = SieveConfig::load();
            cfg.ad_block_enabled = enabled;
            match cfg.save() {
                Ok(()) => ok(serde_json::json!({ "saved": true, "ad_block_enabled": enabled })),
                Err(e) => err(&format!("Ayar kaydedilemedi: {}", e)),
            }
        }
        "get_virtual_lan_status" => ok(serde_json::json!({ "mode": "idle" })),
        "start_virtual_lan_host" | "join_virtual_lan" | "stop_virtual_lan" => {
            err("Sanal LAN (Oyun) için SieveService'in çalışıyor olması gerekir.")
        }
        "batch_test_domains" => {
            let domains: Vec<String> = payload
                .get("domains")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let doh = Arc::new(DohClient::default());
            let store = Arc::new(StrategyStore::new(true));
            let proxy = Arc::new(SniProxy::new(
                Arc::new(DomainMatcher::new()),
                Arc::new(ExclusionShield::default()),
                doh,
                store,
                0,
                0,
                false,
            ));
            let res = diagnostics::batch_test_domains(&proxy, &domains).await;
            ok(serde_json::to_value(res).unwrap_or_default())
        }
        "toggle_social_crisis_mode" => {
            let enabled = payload
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut cfg = SieveConfig::load();
            cfg.social_media_crisis_mode = enabled;
            if let Some(p) = cfg.profiles.iter_mut().find(|p| p.id == "tr_social_crisis") {
                p.enabled = enabled;
            }
            match cfg.save() {
                Ok(()) => ok(serde_json::json!({ "saved": true, "social_media_crisis_mode": enabled })),
                Err(e) => err(&format!("Ayar kaydedilemedi: {}", e)),
            }
        }
        "get_app_traffic" => ok(serde_json::json!([])),
        "clear_app_traffic" => ok(serde_json::json!({ "cleared": true })),
        "emergency_restore" => {
            elevate_restore_dns();
            ok(serde_json::json!({ "restored": true, "elevated": true }))
        }
        "set_gsb_wifi" | "start_engine" | "stop_engine" | "toggle_hotspot" | "import_config" => {
            err("SieveService çalışmıyor. Kurulum için SieveSetup.exe çalıştırın.")
        }
        _ => ok(serde_json::json!([])),
    }
}

#[cfg(windows)]
fn win_prefers_light_theme() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) =
        hkcu.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize")
    {
        if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
            return val != 0;
        }
    }
    false
}

#[cfg(not(windows))]
fn win_prefers_light_theme() -> bool {
    false
}

#[cfg(windows)]
fn open_allowed_uri(uri: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = uri.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
fn open_allowed_uri(_uri: &str) {}

#[cfg(windows)]
fn save_text_dialog(default_name: &str, content: &str) -> Result<Option<String>, String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let mut file_buf = vec![0u16; 4096];
    let def_w: Vec<u16> = default_name.encode_utf16().collect();
    let n = def_w.len().min(file_buf.len() - 1);
    file_buf[..n].copy_from_slice(&def_w[..n]);

    let filter: Vec<u16> = "Metin Dosyası (*.txt)\0*.txt\0Tüm Dosyalar (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let def_ext: Vec<u16> = "txt\0".encode_utf16().collect();
    let title: Vec<u16> = "Sieve Loglarını Kaydet\0".encode_utf16().collect();

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() },
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrDefExt: PCWSTR(def_ext.as_ptr()),
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_NOCHANGEDIR | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    let ok = unsafe { GetSaveFileNameW(&mut ofn).as_bool() };
    if !ok {
        return Ok(None);
    }
    let end = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..end]);
    std::fs::write(&path, content).map_err(|e| format!("Dosya yazılamadı: {}", e))?;
    Ok(Some(path))
}

#[cfg(not(windows))]
fn save_text_dialog(_default_name: &str, _content: &str) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(windows)]
fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        if OpenClipboard(None).is_err() {
            return Err("Pano açılamadı.".into());
        }
        let res = (|| -> Result<(), String> {
            EmptyClipboard().map_err(|_| "Pano temizlenemedi.".to_string())?;
            let hmem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, byte_len)
                .map_err(|_| "Pano belleği ayrılamadı.".to_string())?;
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(hmem);
                return Err("Pano belleği kilitlenemedi.".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hmem);
            const CF_UNICODETEXT: u32 = 13;
            if SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)).is_err() {
                let _ = GlobalFree(hmem);
                return Err("Panoya yazılamadı.".to_string());
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        res
    }
}

#[cfg(not(windows))]
fn copy_text_to_clipboard(_text: &str) -> Result<(), String> {
    Ok(())
}

fn sd_round_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn alpha_over(dst: &mut [f32; 4], src: [f32; 3], sa: f32) {
    if sa <= 0.0 {
        return;
    }
    let da = dst[3];
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return;
    }
    for i in 0..3 {
        dst[i] = (src[i] * sa + dst[i] * da * (1.0 - sa)) / oa;
    }
    dst[3] = oa;
}

fn sd_shield(px: f32, py: f32) -> f32 {
    let ax = (px - 0.5).abs();
    let y_top = 0.075 + 0.090 * (ax / 0.39).powf(1.15);
    let x_max = if py <= 0.44 {
        let t = ((py - 0.16) / (0.44 - 0.16)).clamp(0.0, 1.0);
        0.39 - 0.015 * t
    } else {
        let t = ((py - 0.44) / (0.935 - 0.44)).clamp(0.0, 1.0);
        0.375 * (1.0 - t.powf(1.75))
    };
    let d_top = y_top - py;
    let d_bot = py - 0.935;
    let d_side = (ax - x_max) * 0.88;
    d_top.max(d_bot).max(d_side)
}

/// Renders the ByKyo '3 · Kalkan Elek' brand icon analytically with 4x4 supersampling.
/// `stage`: 0 = off (dim shield outline, bars & dot completely off),
/// 1 = yellow shield + dot, 2 = + bottom bar, 3 = + middle bar, 4 = + top bar (full active).
fn render_elek_rgba_stage(size: usize, stage: u8) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    let ss = if size >= 128 { 3usize } else { 4usize };
    let inv = 1.0 / (size as f32 * ss as f32);
    let edge = 0.85 / size as f32;
    let rim_w = 0.048f32.max(1.35 / size as f32);
    let bg_col = [9.0 / 255.0, 9.0 / 255.0, 11.0 / 255.0];
    let yellow = [250.0 / 255.0, 204.0 / 255.0, 21.0 / 255.0];
    let dim_rim = [76.0 / 255.0, 76.0 / 255.0, 88.0 / 255.0];
    let white = [1.0f32, 1.0, 1.0];
    let rim_col = if stage > 0 { yellow } else { dim_rim };

    // Index 0 = top bar (stage >= 4), 1 = mid bar (stage >= 3), 2 = bottom bar (stage >= 2)
    let bar_hx = [0.245f32, 0.175, 0.105];
    let bar_hy = if size <= 20 { 0.048f32 } else { 0.044f32 };
    let bar_ys = [0.315f32, 0.460, 0.605];
    let bar_min_stage = [4u8, 3u8, 2u8];
    let dot_y = 0.755f32;
    let dot_r = if size <= 20 { 0.064f32 } else { 0.056f32 };

    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..ss {
                let py = (y as f32 * ss as f32 + sy as f32 + 0.5) * inv;
                for sx in 0..ss {
                    let px = (x as f32 * ss as f32 + sx as f32 + 0.5) * inv;
                    let mut p = [0.0f32; 4];
                    let ds = sd_shield(px, py);
                    if ds < edge {
                        let ba = ((edge - ds) / (2.0 * edge)).clamp(0.0, 1.0);
                        alpha_over(&mut p, bg_col, ba);
                        if ds > -rim_w {
                            let ra = ((rim_w + ds) / (2.0 * edge)).clamp(0.0, 1.0) * ba;
                            alpha_over(&mut p, rim_col, ra);
                        } else if stage > 0 {
                            for i in 0..3 {
                                if stage >= bar_min_stage[i] {
                                    let dbar = sd_round_box(px, py, 0.5, bar_ys[i], bar_hx[i], bar_hy, bar_hy);
                                    if dbar < edge {
                                        let a = ((edge - dbar) / (2.0 * edge)).clamp(0.0, 1.0);
                                        alpha_over(&mut p, white, a);
                                    }
                                }
                            }
                            if stage >= 1 {
                                let dx = px - 0.5;
                                let dy = py - dot_y;
                                let dist = (dx * dx + dy * dy).sqrt();
                                if size >= 32 && dist < dot_r * 1.9 {
                                    let g = ((dot_r * 1.9 - dist) / (dot_r * 0.9)).clamp(0.0, 1.0);
                                    alpha_over(&mut p, yellow, g * 0.25);
                                }
                                if dist < dot_r + edge {
                                    let a = ((dot_r + edge - dist) / (2.0 * edge)).clamp(0.0, 1.0);
                                    alpha_over(&mut p, yellow, a);
                                }
                            }
                        }
                    }
                    acc[0] += p[0] * p[3];
                    acc[1] += p[1] * p[3];
                    acc[2] += p[2] * p[3];
                    acc[3] += p[3];
                }
            }
            let n = (ss * ss) as f32;
            let a = (acc[3] / n).clamp(0.0, 1.0);
            let idx = (y * size + x) * 4;
            if a > 0.0 {
                out[idx] = ((acc[0] / acc[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 1] = ((acc[1] / acc[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 2] = ((acc[2] / acc[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    out
}

fn render_elek_rgba(size: usize, active: bool) -> Vec<u8> {
    render_elek_rgba_stage(size, if active { 4 } else { 0 })
}

fn load_window_icon_stage(stage: u8) -> Option<Icon> {
    let size = 64usize;
    let rgba = render_elek_rgba_stage(size, stage);
    Icon::from_rgba(rgba, size as u32, size as u32).ok()
}

fn load_window_icon(active: bool) -> Option<Icon> {
    load_window_icon_stage(if active { 4 } else { 0 })
}

#[cfg(windows)]
fn make_elek_hicon_stage(
    size: i32,
    stage: u8,
) -> windows::Win32::UI::WindowsAndMessaging::HICON {
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

    let size = size.clamp(16, 256);
    unsafe {
        let usize_sz = size as usize;
        let rgba = render_elek_rgba_stage(usize_sz, stage);
        let mut bgra = vec![0u8; usize_sz * usize_sz * 4];
        for i in 0..(usize_sz * usize_sz) {
            let s = i * 4;
            bgra[s] = rgba[s + 2];
            bgra[s + 1] = rgba[s + 1];
            bgra[s + 2] = rgba[s];
            bgra[s + 3] = rgba[s + 3];
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            bmiColors: [Default::default()],
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(hbm_color) = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return HICON::default();
        };
        if bits.is_null() {
            let _ = DeleteObject(hbm_color);
            return HICON::default();
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len());

        // 1bpp AND mask: Win32 CreateBitmap scanlines must be WORD-aligned (16-bit).
        let row_bytes = usize_sz.div_ceil(16) * 2;
        let mut mask = vec![0u8; row_bytes * usize_sz];
        for y in 0..usize_sz {
            for x in 0..usize_sz {
                let a = bgra[(y * usize_sz + x) * 4 + 3];
                if a == 0 {
                    mask[y * row_bytes + (x / 8)] |= 0x80 >> (x % 8);
                }
            }
        }
        let hbm_mask = CreateBitmap(size, size, 1, 1, Some(mask.as_ptr() as *const _));
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        hicon
    }
}

#[cfg(windows)]
fn apply_window_hicons_stage(
    raw_hwnd: isize,
    stage: u8,
    slot: &mut (
        windows::Win32::UI::WindowsAndMessaging::HICON,
        windows::Win32::UI::WindowsAndMessaging::HICON,
    ),
) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetSystemMetrics, SendMessageW, ICON_BIG, ICON_SMALL, SM_CXICON, SM_CXSMICON,
        WM_SETICON,
    };

    unsafe {
        let hwnd = HWND(raw_hwnd as *mut _);
        let cx_sm = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
        let cx_big = GetSystemMetrics(SM_CXICON).clamp(32, 128);
        let h_sm = make_elek_hicon_stage(cx_sm, stage);
        let h_big = make_elek_hicon_stage(cx_big, stage);
        if !h_sm.is_invalid() {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(h_sm.0 as isize));
            if !slot.0.is_invalid() {
                let _ = DestroyIcon(slot.0);
            }
            slot.0 = h_sm;
        }
        if !h_big.is_invalid() {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(h_big.0 as isize));
            if !slot.1.is_invalid() {
                let _ = DestroyIcon(slot.1);
            }
            slot.1 = h_big;
        }
    }
}

/// Lightweight native Win32 system tray mode (~2-3 MB RAM, NEVER initializes WebView2!).
/// Features: TaskbarCreated recovery, dynamic status icon/tooltip/menu, balloon feedback,
/// single shared 1-thread Tokio runtime, click debounce, clean quit.
#[cfg(windows)]
fn run_tray_mode() {
    use std::sync::{Mutex, OnceLock};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIIF_INFO, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD,
        NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
        PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
        SetForegroundWindow, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON,
        MF_DISABLED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_STATUS_UPDATE: u32 = WM_APP + 2;
    const WM_BALLOON: u32 = WM_APP + 3;
    const CMD_OPEN: usize = 1001;
    const CMD_STATUS: usize = 1002;
    const CMD_TOGGLE: usize = 1003;
    const CMD_FLUSH: usize = 1004;
    const CMD_EXIT: usize = 1005;
    const CMD_TOGGLE_MODE: usize = 1006;
    const CMD_TOGGLE_CRISIS: usize = 1007;
    const CMD_TOGGLE_HOTSPOT: usize = 1008;
    const CMD_EMERGENCY_RESTORE: usize = 1009;
    const CMD_TOGGLE_GSB: usize = 1010;
    const CMD_TOGGLE_ADBLOCK: usize = 1011;
    const CMD_HIDE_WINDOW: usize = 1012;

    static TRAY_RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    static LAST_CLICK: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    static TRAY_SERVICE_CONNECTED: AtomicBool = AtomicBool::new(false);
    static TRAY_RUNNING_STATE: AtomicBool = AtomicBool::new(false);
    static TRAY_SMART_MODE: AtomicBool = AtomicBool::new(true);
    static TRAY_SOCIAL_CRISIS: AtomicBool = AtomicBool::new(false);
    static TRAY_HOTSPOT_ON: AtomicBool = AtomicBool::new(false);
    static TRAY_GSB_ACTIVE: AtomicBool = AtomicBool::new(false);
    static TRAY_ADBLOCK_ON: AtomicBool = AtomicBool::new(false);
    static TRAY_LANG: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn labels() -> &'static tray_labels::Labels {
        &tray_labels::LANGUAGES[TRAY_LANG.load(Ordering::Relaxed)]
    }
    static TRAY_TOGGLE_BUSY: AtomicBool = AtomicBool::new(false);
    static TRAY_EXIT_BUSY: AtomicBool = AtomicBool::new(false);
    static TRAY_CONNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static TRAY_LATENCY_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static TASKBAR_CREATED_MSG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static TRAY_ICON_STAGE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    static ICON_STAGES: [std::sync::atomic::AtomicUsize; 5] = [
        std::sync::atomic::AtomicUsize::new(0),
        std::sync::atomic::AtomicUsize::new(0),
        std::sync::atomic::AtomicUsize::new(0),
        std::sync::atomic::AtomicUsize::new(0),
        std::sync::atomic::AtomicUsize::new(0),
    ];

    fn current_flyout_snapshot() -> flyout::FlyoutSnapshot {
        flyout::FlyoutSnapshot {
            service_connected: TRAY_SERVICE_CONNECTED.load(Ordering::Relaxed),
            running: TRAY_RUNNING_STATE.load(Ordering::Relaxed),
            busy: TRAY_TOGGLE_BUSY.load(Ordering::Relaxed),
            gsb_active: TRAY_GSB_ACTIVE.load(Ordering::Relaxed),
            adblock_on: TRAY_ADBLOCK_ON.load(Ordering::Relaxed),
            hotspot_on: TRAY_HOTSPOT_ON.load(Ordering::Relaxed),
            language: TRAY_LANG.load(Ordering::Relaxed),
        }
    }

    fn trigger_tray_icon_anim(hwnd_raw: usize, running: bool) {
        if running {
            if let Some(rt) = TRAY_RT.get() {
                rt.spawn(async move {
                    for stage in 1u8..=4u8 {
                        if !TRAY_RUNNING_STATE.load(Ordering::Relaxed) {
                            TRAY_ICON_STAGE.store(0, Ordering::Relaxed);
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(hwnd_raw as *mut _),
                                    WM_STATUS_UPDATE,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                            return;
                        }
                        TRAY_ICON_STAGE.store(stage, Ordering::Relaxed);
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_STATUS_UPDATE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                        if stage < 4 {
                            tokio::time::sleep(Duration::from_millis(130)).await;
                        }
                    }
                });
            }
        } else {
            TRAY_ICON_STAGE.store(0, Ordering::Relaxed);
            unsafe {
                let _ = PostMessageW(
                    HWND(hwnd_raw as *mut _),
                    WM_STATUS_UPDATE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    // If the user explicitly clicked Stop (`user_stopped == true`), never linger in the tray on logon/reboot!
    // Read world-readable HKLM\SOFTWARE\Sieve\UserStopped first (works for non-admin interactive sessions).
    if win_net::read_user_stopped_state().unwrap_or_else(|| SieveConfig::load().user_stopped) {
        return;
    }

    let Some(_guard) = win_sync::try_acquire_mutex(TRAY_MUTEX) else {
        return;
    };

    let rt = TRAY_RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("tray rt")
    });

    fn make_tray_hicon_stage(stage: u8) -> HICON {
        unsafe {
            let size = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON,
            )
            .clamp(16, 64);
            make_elek_hicon_stage(size, stage)
        }
    }

    fn set_tip(nid: &mut NOTIFYICONDATAW, text: &str) {
        nid.szTip.fill(0);
        let tip: Vec<u16> = text.encode_utf16().collect();
        let len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&tip[..len]);
    }

    fn show_balloon(hwnd: HWND, title: &str, body: &str) {
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_INFO,
                dwInfoFlags: NIIF_INFO,
                ..Default::default()
            };
            let t: Vec<u16> = title.encode_utf16().collect();
            let b: Vec<u16> = body.encode_utf16().collect();
            let tl = t.len().min(nid.szInfoTitle.len() - 1);
            let bl = b.len().min(nid.szInfo.len() - 1);
            nid.szInfoTitle[..tl].copy_from_slice(&t[..tl]);
            nid.szInfo[..bl].copy_from_slice(&b[..bl]);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn apply_tray_visual(hwnd: HWND, add: bool) {
        unsafe {
            let running = TRAY_RUNNING_STATE.load(Ordering::Relaxed);
            let conns = TRAY_CONNS.load(Ordering::Relaxed);
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                ..Default::default()
            };
            let stage = if running {
                TRAY_ICON_STAGE.load(Ordering::Relaxed).clamp(1, 4) as usize
            } else {
                0
            };
            let raw_icon = ICON_STAGES[stage].load(Ordering::Relaxed);
            nid.hIcon = HICON(raw_icon as *mut _);
            let l = labels();
            let tip = if running {
                format!("Sieve — {} ({conns})", l.active)
            } else {
                format!("Sieve — {}", l.stopped)
            };
            set_tip(&mut nid, &tip);
            let _ = Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &nid);
        }
    }

    fn spawn_dashboard() {
        let lock = LAST_CLICK.get_or_init(|| Mutex::new(None));
        if let Ok(mut g) = lock.lock() {
            if let Some(prev) = *g {
                if prev.elapsed() < Duration::from_millis(450) {
                    return;
                }
            }
            *g = Some(Instant::now());
        }
        // Bring already-running dashboard window forward directly without spawning a throwaway process
        if win_sync::mutex_exists(DASHBOARD_MUTEX) {
            win_sync::signal_named_event(DASHBOARD_SHOW_EVENT);
            return;
        }
        if let Ok(exe) = env::current_exe() {
            let _ = Command::new(exe).arg("--dashboard").spawn();
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
        if tb_msg != 0 && msg == tb_msg {
            // Explorer restarted — re-add tray icon automatically!
            apply_tray_visual(hwnd, true);
            return LRESULT(0);
        }

        match msg {
            WM_STATUS_UPDATE => {
                apply_tray_visual(hwnd, false);
                flyout::update_snapshot(current_flyout_snapshot());
                LRESULT(0)
            }
            flyout::WM_FLYOUT_REFRESH => {
                let hwnd_raw = hwnd.0 as usize;
                if let Some(rt) = TRAY_RT.get() {
                    rt.spawn(async move {
                        let (connected, r, c, lat) = match ipc::send_request(&IpcRequest::GetStatus).await {
                            Ok(IpcResponse { ok: true, data, .. }) => {
                                let r = data.get("running").and_then(|v| v.as_bool()).unwrap_or(false);
                                let c = data
                                    .get("metrics")
                                    .and_then(|m| m.get("active_connections"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0) as usize;
                                let lat = data
                                    .get("metrics")
                                    .and_then(|m| m.get("avg_latency_ms"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);
                                let smart = data
                                    .get("operation_mode")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s == "smart_auto")
                                    .unwrap_or(true);
                                let crisis = data
                                    .get("social_media_crisis_mode")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false);
                                let hs_on = data
                                    .get("hotspot_sharing_enabled")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false);
                                let gsb_on = data
                                    .get("gsb_installed")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false)
                                    && r
                                    && data.get("skip_system_dns").and_then(|v| v.as_bool()).unwrap_or(false);
                                let ab_on = data
                                    .get("ad_block_enabled")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false);
                                let language_index = data
                                    .get("ui_language")
                                    .and_then(|v| v.as_str())
                                    .and_then(|s| tray_labels::LANGUAGES.iter().position(|l| l.code.eq_ignore_ascii_case(s)))
                                    .unwrap_or(0);
                                TRAY_SMART_MODE.store(smart, Ordering::Relaxed);
                                TRAY_SOCIAL_CRISIS.store(crisis, Ordering::Relaxed);
                                TRAY_HOTSPOT_ON.store(hs_on, Ordering::Relaxed);
                                TRAY_GSB_ACTIVE.store(gsb_on, Ordering::Relaxed);
                                TRAY_ADBLOCK_ON.store(ab_on, Ordering::Relaxed);
                                TRAY_LANG.store(language_index, Ordering::Relaxed);
                                (true, r, c, lat)
                            }
                            _ => (false, false, 0, 0),
                        };
                        TRAY_SERVICE_CONNECTED.store(connected, Ordering::Relaxed);
                        let prev_r = TRAY_RUNNING_STATE.swap(r, Ordering::Relaxed);
                        TRAY_CONNS.store(c, Ordering::Relaxed);
                        TRAY_LATENCY_MS.store(lat, Ordering::Relaxed);
                        if prev_r != r {
                            trigger_tray_icon_anim(hwnd_raw, r);
                        } else {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_STATUS_UPDATE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    });
                }
                LRESULT(0)
            }
            flyout::WM_FLYOUT_ACTION => {
                let cmd_id = match wparam.0 {
                    1 => CMD_TOGGLE,
                    2 => CMD_TOGGLE_GSB,
                    3 => CMD_TOGGLE_ADBLOCK,
                    4 | 5 | 6 => CMD_OPEN,
                    _ => return LRESULT(0),
                };
                let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(cmd_id), LPARAM(0));
                LRESULT(0)
            }
            WM_BALLOON => {
                let l = labels();
                match wparam.0 {
                    1 => show_balloon(hwnd, "Sieve", if lparam.0 != 0 { l.started } else { l.restored }),
                    2 => {
                        flyout::show_flushed_feedback();
                        show_balloon(hwnd, "Sieve", l.flushed);
                    }
                    3 => show_balloon(hwnd, &format!("Sieve · #{}", lparam.0), l.update),
                    4 => show_balloon(
                        hwnd,
                        "Sieve",
                        if l.code == "tr" {
                            "Sieve arka planda çalışmaya devam ediyor. Tamamen kapatmak için simgeye sağ tıklayıp 'Durdur ve tamamen çık' seçin."
                        } else {
                            "Sieve continues running in the background. Right-click the tray icon and choose 'Stop and quit completely' to shut down."
                        },
                    ),
                    5 => show_balloon(
                        hwnd,
                        "Sieve",
                        if l.code == "tr" {
                            "Tam durdurma tamamlanamadı (Yönetici onayı veya servis durdurma eksik). Panelden tekrar deneyin."
                        } else {
                            "Full stop could not complete (admin approval or service stop failed). Please retry from the panel."
                        },
                    ),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_TRAY => {
                let evt = (lparam.0 & 0xFFFF) as u32;
                if evt == WM_LBUTTONUP {
                    flyout::toggle_flyout(hwnd, current_flyout_snapshot());
                } else if evt == WM_LBUTTONDBLCLK {
                    flyout::hide_flyout();
                    spawn_dashboard();
                } else if evt == WM_RBUTTONUP {
                    flyout::hide_flyout();
                    let running = TRAY_RUNNING_STATE.load(Ordering::Relaxed);
                    let conns = TRAY_CONNS.load(Ordering::Relaxed);
                    let l = labels();
                    let menu = CreatePopupMenu().unwrap_or_default();
                    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
                    let checked = |name: &str, on: bool| wide(&format!("{} {name}", if on { "✓" } else { "○" }));
                    let open_w = wide(l.open);
                    let hide_w = wide(if l.code == "tr" { "Pencereyi gizle" } else { "Hide window" });
                    let status_w = wide(&format!("{} ({conns})", if running { l.active } else { l.stopped }));
                    let toggle_w = wide(if running { l.stop } else { l.start });
                    let mode_w = wide(if TRAY_SMART_MODE.load(Ordering::Relaxed) { l.smart } else { l.selected });
                    let crisis_w = checked(l.crisis, TRAY_SOCIAL_CRISIS.load(Ordering::Relaxed));
                    let hs_w = checked(l.hotspot, TRAY_HOTSPOT_ON.load(Ordering::Relaxed));
                    let flush_w = wide(l.flush);
                    let emerg_w = wide(l.reset);
                    let exit_w = wide(if l.code == "tr" {
                        "Durdur ve tamamen çık"
                    } else if l.code == "en" {
                        "Stop and quit completely"
                    } else {
                        l.exit
                    });

                    let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, PCWSTR(open_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_STRING, CMD_HIDE_WINDOW, PCWSTR(hide_w.as_ptr()));
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING | MF_DISABLED | MF_GRAYED,
                        CMD_STATUS,
                        PCWSTR(status_w.as_ptr()),
                    );
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE, PCWSTR(toggle_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_MODE, PCWSTR(mode_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_CRISIS, PCWSTR(crisis_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_HOTSPOT, PCWSTR(hs_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    let _ = AppendMenuW(menu, MF_STRING, CMD_FLUSH, PCWSTR(flush_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_STRING, CMD_EMERGENCY_RESTORE, PCWSTR(emerg_w.as_ptr()));
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(exit_w.as_ptr()));

                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetForegroundWindow(hwnd);
                    let _ = TrackPopupMenu(
                        menu,
                        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        None,
                    );
                    // Required Win32 idiom so clicking outside closes popup menu cleanly
                    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
                    let _ = DestroyMenu(menu);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let cmd = wparam.0 & 0xFFFF;
                let hwnd_raw = hwnd.0 as usize;
                match cmd {
                    CMD_OPEN => spawn_dashboard(),
                    CMD_HIDE_WINDOW => {
                        win_sync::signal_named_event(DASHBOARD_QUIT_EVENT);
                    }
                    CMD_TOGGLE => {
                        if TRAY_TOGGLE_BUSY.swap(true, Ordering::SeqCst) {
                            return LRESULT(0);
                        }
                        flyout::update_snapshot(current_flyout_snapshot());
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                let running = TRAY_RUNNING_STATE.load(Ordering::Relaxed);
                                if running {
                                    // Full stop: stop engine, restore DNS/PAC/FW, stop SieveService, close dashboard & tray.
                                    let _ = tokio::time::timeout(
                                        Duration::from_secs(10),
                                        ipc::send_request(&IpcRequest::FullStop),
                                    )
                                    .await;
                                    let svc_ok = tokio::task::spawn_blocking(elevate_stop_full)
                                        .await
                                        .unwrap_or_else(|e| Err(e.to_string()))
                                        .is_ok();
                                    TRAY_TOGGLE_BUSY.store(false, Ordering::SeqCst);
                                    win_net::notify_internet_settings_changed();
                                    if svc_ok {
                                        win_sync::signal_named_event(DASHBOARD_QUIT_EVENT);
                                        let _ = PostMessageW(
                                            HWND(hwnd_raw as *mut _),
                                            WM_CLOSE,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    } else {
                                        let _ = PostMessageW(
                                            HWND(hwnd_raw as *mut _),
                                            WM_BALLOON,
                                            WPARAM(5),
                                            LPARAM(0),
                                        );
                                        let _ = PostMessageW(
                                            HWND(hwnd_raw as *mut _),
                                            WM_STATUS_UPDATE,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    }
                                    return;
                                }
                                // If service is stopped/disabled, start it with UAC first, then start engine.
                                let mut res = ipc::send_request(&IpcRequest::StartEngine).await;
                                if res.is_err() {
                                    let svc_ok = tokio::task::spawn_blocking(elevate_start_service)
                                        .await
                                        .unwrap_or_else(|e| Err(e.to_string()))
                                        .is_ok();
                                    if svc_ok {
                                        for _ in 0..30 {
                                            tokio::time::sleep(Duration::from_millis(300)).await;
                                            if matches!(
                                                tokio::time::timeout(
                                                    Duration::from_millis(1000),
                                                    ipc::send_request(&IpcRequest::GetStatus),
                                                )
                                                .await,
                                                Ok(Ok(IpcResponse { ok: true, .. }))
                                            ) {
                                                res = ipc::send_request(&IpcRequest::StartEngine).await;
                                                break;
                                            }
                                        }
                                    }
                                }
                                TRAY_TOGGLE_BUSY.store(false, Ordering::SeqCst);
                                if let Ok(IpcResponse { ok: true, data, .. }) = res {
                                    win_net::notify_internet_settings_changed();
                                    let r = data
                                        .get("running")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(true);
                                    TRAY_SERVICE_CONNECTED.store(true, Ordering::Relaxed);
                                    TRAY_RUNNING_STATE.store(r, Ordering::Relaxed);
                                    trigger_tray_icon_anim(hwnd_raw, r);
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_BALLOON,
                                        WPARAM(1),
                                        LPARAM(if r { 1 } else { 0 }),
                                    );
                                } else {
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_STATUS_UPDATE,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                    spawn_dashboard();
                                }
                            });
                        } else {
                            TRAY_TOGGLE_BUSY.store(false, Ordering::SeqCst);
                            flyout::update_snapshot(current_flyout_snapshot());
                        }
                    }
                    CMD_FLUSH => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                if !matches!(
                                    ipc::send_request(&IpcRequest::FlushDns).await,
                                    Ok(IpcResponse { ok: true, .. })
                                ) {
                                    win_net::flush_dns_cache();
                                }
                                let _ = PostMessageW(
                                    HWND(hwnd_raw as *mut _),
                                    WM_BALLOON,
                                    WPARAM(2),
                                    LPARAM(0),
                                );
                            });
                        }
                    }
                    CMD_TOGGLE_MODE => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                if let Ok(IpcResponse { ok: true, data, .. }) =
                                    ipc::send_request(&IpcRequest::GetConfig).await
                                {
                                    if let Ok(mut cfg) = serde_json::from_value::<SieveConfig>(data) {
                                        let next_smart = cfg.operation_mode
                                            != sieve_core::config::OperationMode::SmartAuto;
                                        cfg.operation_mode = if next_smart {
                                            sieve_core::config::OperationMode::SmartAuto
                                        } else {
                                            sieve_core::config::OperationMode::WhitelistOnly
                                        };
                                        if matches!(
                                            ipc::send_request(&IpcRequest::UpdateConfig { config: cfg }).await,
                                            Ok(IpcResponse { ok: true, .. })
                                        ) {
                                            TRAY_SMART_MODE.store(next_smart, Ordering::Relaxed);
                                            win_net::notify_internet_settings_changed();
                                            let _ = PostMessageW(
                                                HWND(hwnd_raw as *mut _),
                                                WM_STATUS_UPDATE,
                                                WPARAM(0),
                                                LPARAM(0),
                                            );
                                        }
                                    }
                                }
                            });
                        }
                    }
                    CMD_TOGGLE_GSB => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                let next = !TRAY_GSB_ACTIVE.load(Ordering::Relaxed);
                                if let Ok(IpcResponse { ok: true, .. }) =
                                    ipc::send_request(&IpcRequest::SetGsbWifi { enabled: next }).await
                                {
                                    TRAY_GSB_ACTIVE.store(next, Ordering::Relaxed);
                                    win_net::notify_internet_settings_changed();
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_STATUS_UPDATE,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                } else {
                                    spawn_dashboard();
                                }
                            });
                        }
                    }
                    CMD_TOGGLE_ADBLOCK => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                let next = !TRAY_ADBLOCK_ON.load(Ordering::Relaxed);
                                if matches!(
                                    ipc::send_request(&IpcRequest::ToggleAdBlock { enabled: next }).await,
                                    Ok(IpcResponse { ok: true, .. })
                                ) {
                                    TRAY_ADBLOCK_ON.store(next, Ordering::Relaxed);
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_STATUS_UPDATE,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            });
                        }
                    }
                    CMD_TOGGLE_CRISIS => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                let next = !TRAY_SOCIAL_CRISIS.load(Ordering::Relaxed);
                                if matches!(
                                    ipc::send_request(&IpcRequest::ToggleSocialCrisisMode {
                                        enabled: next,
                                    })
                                    .await,
                                    Ok(IpcResponse { ok: true, .. })
                                ) {
                                    TRAY_SOCIAL_CRISIS.store(next, Ordering::Relaxed);
                                    win_net::notify_internet_settings_changed();
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_STATUS_UPDATE,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            });
                        }
                    }
                    CMD_TOGGLE_HOTSPOT => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                let next = !TRAY_HOTSPOT_ON.load(Ordering::Relaxed);
                                if let Ok(IpcResponse { ok: true, data, .. }) =
                                    ipc::send_request(&IpcRequest::GetConfig).await
                                {
                                    if let Ok(cfg) = serde_json::from_value::<SieveConfig>(data) {
                                        if matches!(
                                            ipc::send_request(&IpcRequest::ToggleHotspot {
                                                enabled: next,
                                                mode: cfg.hotspot_sharing.mode,
                                                allow_lan: cfg.hotspot_sharing.allow_lan_sharing,
                                            })
                                            .await,
                                            Ok(IpcResponse { ok: true, .. })
                                        ) {
                                            TRAY_HOTSPOT_ON.store(next, Ordering::Relaxed);
                                            win_net::notify_internet_settings_changed();
                                            let _ = PostMessageW(
                                                HWND(hwnd_raw as *mut _),
                                                WM_STATUS_UPDATE,
                                                WPARAM(0),
                                                LPARAM(0),
                                            );
                                        }
                                    }
                                }
                            });
                        }
                    }
                    CMD_EMERGENCY_RESTORE => {
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                if ipc::send_request(&IpcRequest::EmergencyRestore).await.is_err() {
                                    elevate_restore_dns();
                                }
                                TRAY_RUNNING_STATE.store(false, Ordering::Relaxed);
                                TRAY_CONNS.store(0, Ordering::Relaxed);
                                win_net::notify_internet_settings_changed();
                                let _ = PostMessageW(
                                    HWND(hwnd_raw as *mut _),
                                    WM_STATUS_UPDATE,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            });
                        }
                    }
                    CMD_EXIT => {
                        if TRAY_EXIT_BUSY.swap(true, Ordering::SeqCst) {
                            return LRESULT(0);
                        }
                        // Full stop: stop engine, restore DNS/PAC/FW, stop SieveService, then quit dashboard & tray.
                        if let Some(rt) = TRAY_RT.get() {
                            rt.spawn(async move {
                                let _ = tokio::time::timeout(
                                    Duration::from_secs(10),
                                    ipc::send_request(&IpcRequest::FullStop),
                                )
                                .await;
                                let svc_ok = tokio::task::spawn_blocking(elevate_stop_full)
                                    .await
                                    .unwrap_or_else(|e| Err(e.to_string()))
                                    .is_ok();
                                win_net::notify_internet_settings_changed();
                                if svc_ok {
                                    win_sync::signal_named_event(DASHBOARD_QUIT_EVENT);
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_CLOSE,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                } else {
                                    TRAY_EXIT_BUSY.store(false, Ordering::SeqCst);
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_BALLOON,
                                        WPARAM(5),
                                        LPARAM(0),
                                    );
                                }
                            });
                        } else {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe {
        let tb_name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        TASKBAR_CREATED_MSG.store(RegisterWindowMessageW(PCWSTR(tb_name.as_ptr())), Ordering::Relaxed);

        let icons: [HICON; 5] = [
            make_tray_hicon_stage(0),
            make_tray_hicon_stage(1),
            make_tray_hicon_stage(2),
            make_tray_hicon_stage(3),
            make_tray_hicon_stage(4),
        ];
        for (i, ic) in icons.iter().enumerate() {
            ICON_STAGES[i].store(ic.0 as usize, Ordering::Relaxed);
        }

        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class_name: Vec<u16> = "SieveTrayHiddenWnd\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();

        apply_tray_visual(hwnd, true);

        // Background status poll updates tray icon/tooltip every 5s and syncs WinINet proxy in interactive session!
        let hwnd_poll = hwnd.0 as usize;
        rt.spawn(updates::monitor(move |build| {
            let _ = PostMessageW(HWND(hwnd_poll as *mut _), WM_BALLOON, WPARAM(3), LPARAM(build as isize));
        }));
        rt.spawn(async move {
            let mut notified_once = false;
            let mut previous_gsb = None;
            let mut previous_auto_dns = None;
            loop {
                let (connected, r, c, lat) = match ipc::send_request(&IpcRequest::GetStatus).await {
                    Ok(IpcResponse { ok: true, data, .. }) => {
                        let r = data.get("running").and_then(|v| v.as_bool()).unwrap_or(false);
                        let gsb = data["gsb_installed"].as_bool().unwrap_or(false);
                        let had_status = previous_gsb.is_some();
                        if previous_gsb.replace(gsb).is_some_and(|old| old != gsb) {
                            notified_once = false;
                        }
                        let auto_dns = data["gsb_auto_dns_ms"].as_u64();
                        let new_dns = auto_dns.filter(|_| had_status && auto_dns != previous_auto_dns);
                        previous_auto_dns = auto_dns;
                        let latency = data["metrics"]["avg_latency_ms"].as_u64().unwrap_or(0);
                        let count = data["metrics"]["total_bypassed"].as_u64().unwrap_or(0);
                        if r && (new_dns.is_some() || (latency > 0 && count > 0)) {
                            tokio::task::spawn_blocking(move || {
                                if let Some(ms) = new_dns { let _ = history::record_dns(ms); }
                                let _ = history::record_quality(latency, count);
                            });
                        }
                        let c = data
                            .get("metrics")
                            .and_then(|m| m.get("active_connections"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize;
                        let smart = data
                            .get("operation_mode")
                            .and_then(|v| v.as_str())
                            .map(|s| s == "smart_auto")
                            .unwrap_or(true);
                        let crisis = data
                            .get("social_media_crisis_mode")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let hs_on = data
                            .get("hotspot_sharing_enabled")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let gsb_on = gsb && r && data.get("skip_system_dns").and_then(|v| v.as_bool()).unwrap_or(false);
                        let ab_on = data
                            .get("ad_block_enabled")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let language_index = data
                            .get("ui_language")
                            .and_then(|v| v.as_str())
                            .and_then(|s| tray_labels::LANGUAGES.iter().position(|l| l.code.eq_ignore_ascii_case(s)))
                            .unwrap_or(0);
                        TRAY_SMART_MODE.store(smart, Ordering::Relaxed);
                        TRAY_SOCIAL_CRISIS.store(crisis, Ordering::Relaxed);
                        TRAY_HOTSPOT_ON.store(hs_on, Ordering::Relaxed);
                        TRAY_GSB_ACTIVE.store(gsb_on, Ordering::Relaxed);
                        TRAY_ADBLOCK_ON.store(ab_on, Ordering::Relaxed);
                        let prev_lang = TRAY_LANG.swap(language_index, Ordering::Relaxed);
                        if prev_lang != language_index {
                            let _ = PostMessageW(
                                HWND(hwnd_poll as *mut _),
                                WM_STATUS_UPDATE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                        (true, r, c, latency)
                    }
                    _ => (false, false, 0, 0),
                };
                let prev_conn = TRAY_SERVICE_CONNECTED.swap(connected, Ordering::Relaxed);
                let prev_r = TRAY_RUNNING_STATE.swap(r, Ordering::Relaxed);
                let prev_c = TRAY_CONNS.swap(c, Ordering::Relaxed);
                let prev_lat = TRAY_LATENCY_MS.swap(lat, Ordering::Relaxed);
                if prev_r != r || (r && !notified_once) {
                    win_net::notify_internet_settings_changed();
                    notified_once = true;
                }
                if prev_r != r {
                    trigger_tray_icon_anim(hwnd_poll, r);
                } else if prev_conn != connected || prev_c != c || prev_lat != lat {
                    let _ = PostMessageW(
                        HWND(hwnd_poll as *mut _),
                        WM_STATUS_UPDATE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });

        let hwnd_quit = hwnd.0 as usize;
        std::thread::spawn(move || {
            if let Some(ev) = win_sync::open_or_create_event(TRAY_QUIT_EVENT) {
                if win_sync::wait_event(ev.0, u32::MAX) {
                    let _ = PostMessageW(HWND(hwnd_quit as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        });

        let hwnd_notice = hwnd.0 as usize;
        std::thread::spawn(move || {
            if let Some(ev) = win_sync::open_or_create_event(TRAY_MINIMIZED_NOTICE_EVENT) {
                loop {
                    if win_sync::wait_event(ev.0, u32::MAX) {
                        let _ = PostMessageW(
                            HWND(hwnd_notice as *mut _),
                            WM_BALLOON,
                            WPARAM(4),
                            LPARAM(0),
                        );
                    } else {
                        break;
                    }
                }
            }
        });

        let mut msg = MSG::default();
        while {
            let r = GetMessageW(&mut msg, None, 0, 0).0;
            r > 0
        } {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        flyout::destroy();

        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        for ic in icons {
            let _ = DestroyIcon(ic);
        }
    }
}

#[cfg(not(windows))]
fn run_tray_mode() {}

#[cfg(windows)]
mod win_sync {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, OpenMutexW, SetEvent, WaitForSingleObject,
        EVENT_MODIFY_STATE, SYNCHRONIZATION_SYNCHRONIZE,
    };

    pub struct HandleGuard(pub HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub fn try_acquire_mutex(name: &str) -> Option<HandleGuard> {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
        use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};

        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let sddl: Vec<u16> = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;IU)\0"
            .encode_utf16()
            .collect();
        unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            let h = if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                1,
                &mut sd,
                None,
            )
            .is_ok()
            {
                let sa = SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd.0,
                    bInheritHandle: false.into(),
                };
                let res = CreateMutexW(Some(&sa), false, PCWSTR(wide.as_ptr())).ok();
                if !sd.0.is_null() {
                    let _ = LocalFree(HLOCAL(sd.0));
                }
                res
            } else {
                CreateMutexW(None, false, PCWSTR(wide.as_ptr())).ok()
            }?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(h);
                None
            } else {
                Some(HandleGuard(h))
            }
        }
    }

    pub fn mutex_exists(name: &str) -> bool {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide.as_ptr())) {
                Ok(h) => {
                    let _ = CloseHandle(h);
                    true
                }
                Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
            }
        }
    }

    pub fn open_or_create_event(name: &str) -> Option<HandleGuard> {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
        use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};

        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let sddl: Vec<u16> = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;IU)\0"
            .encode_utf16()
            .collect();
        unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                1,
                &mut sd,
                None,
            )
            .is_ok()
            {
                let sa = SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: sd.0,
                    bInheritHandle: false.into(),
                };
                let res = CreateEventW(Some(&sa), false, false, PCWSTR(wide.as_ptr()))
                    .ok()
                    .map(HandleGuard);
                if !sd.0.is_null() {
                    let _ = LocalFree(HLOCAL(sd.0));
                }
                if res.is_some() {
                    return res;
                }
            }
            CreateEventW(None, false, false, PCWSTR(wide.as_ptr()))
                .ok()
                .map(HandleGuard)
        }
    }

    pub fn signal_named_event(name: &str) {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wide.as_ptr())) {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            }
        }
    }

    pub fn wait_event(handle: HANDLE, timeout_ms: u32) -> bool {
        unsafe { WaitForSingleObject(handle, timeout_ms) == WAIT_OBJECT_0 }
    }
}

#[cfg(test)]
mod tests {
    use super::allow_webview_navigation;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn webview_navigation_allows_initial_html_only_once() {
        let allow_initial = AtomicBool::new(true);

        assert!(allow_webview_navigation("", &allow_initial));
        assert!(allow_webview_navigation("about:blank", &allow_initial));
        assert!(allow_initial.load(Ordering::SeqCst));

        assert!(allow_webview_navigation(
            "data:text/html;charset=utf-8;base64,PGh0bWw+",
            &allow_initial
        ));
        assert!(!allow_initial.load(Ordering::SeqCst));

        assert!(!allow_webview_navigation(
            "data:text/html;charset=utf-8;base64,PGh0bWw+",
            &allow_initial
        ));
        assert!(!allow_webview_navigation(
            "data:text/javascript,alert(1)",
            &allow_initial
        ));
        assert!(!allow_webview_navigation("https://example.com", &allow_initial));
        assert!(!allow_webview_navigation("javascript:alert(1)", &allow_initial));
        assert!(!allow_webview_navigation(
            "file:///C:/Windows/win.ini",
            &allow_initial
        ));
    }
}
