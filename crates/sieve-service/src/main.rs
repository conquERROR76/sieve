use std::env;
use std::ffi::OsString;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::watch;

use sieve_core::diagnostics;
use sieve_core::doh::DohClient;
use sieve_core::engine::SieveEngine;
use sieve_core::ipc::{self, IpcRequest, IpcResponse, MAX_IPC_LINE_BYTES};
use sieve_core::log_bus::{log_line, LogBus};
use sieve_core::matcher::{DomainMatcher, ExclusionShield};
use sieve_core::sni_proxy::SniProxy;
use sieve_core::strategies::StrategyStore;
use sieve_core::win_net;

const SERVICE_NAME: &str = "SieveService";
const SERVICE_DISPLAY_NAME: &str = "Sieve Yerel DPI & DNS Geçidi";
const SERVICE_DESCRIPTION: &str =
    "Sürücüsüz, anti-cheat dostu yerel DNS, SNI/HTTP ve Hotspot proxy servisi.";

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() >= 2 {
        match args[1].to_ascii_lowercase().as_str() {
            "--version" => {
                println!(
                    "Sieve Service v{} · Derleme {}",
                    env!("CARGO_PKG_VERSION"),
                    sieve_core::BUILD.trim()
                );
                return;
            }
            "--list-adapters" => {
                run_list_adapters();
                return;
            }
            "--test" => {
                let domains: Vec<String> = args[2..].to_vec();
                let code = run_async(run_cli_test(domains));
                std::process::exit(code);
            }
            "--self-test" => {
                let code = run_async(run_cli_self_test());
                std::process::exit(code);
            }
            "--health-check" => {
                run_async(run_cli_health_check());
                return;
            }
            "--ping-doh" => {
                run_async(run_cli_ping_doh());
                return;
            }
            "--gsb-detect" => {
                println!("{}", sieve_core::gsb::detect_network());
                return;
            }
            "--gsb-check" => {
                LogBus::global().set_file_enabled(false);
                if let Err(e) = run_async(sieve_core::gsb::check_network(!args.iter().any(|s| s == "--no-speed"))) {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
                return;
            }
            "--gsbwifi-probe" => {
                run_async(run_cli_gsbwifi_probe());
                return;
            }
            "--discord-diag" => {
                run_async(run_cli_discord_diag());
                return;
            }
            "--restore-dns" => {
                win_net::force_restore_pac();
                let _ = win_net::configure_firewall_rules(None, None, 8080, false, false);
                let ok = win_net::force_restore_dns();
                println!(
                    "{}",
                    if ok {
                        "DNS, PAC ve Firewall ayarları geri yüklendi."
                    } else {
                        "Geri yüklenecek aktif yedek bulunamadı; güvenlik kontrolleri tamamlandı."
                    }
                );
                return;
            }
            "--stop-service" => match stop_windows_service() {
                Ok(()) => {
                    println!("SieveService durduruldu.");
                    return;
                }
                Err(e) => {
                    eprintln!("UYARI: {}", e);
                    std::process::exit(1);
                }
            },
            "--stop-full" => match stop_full_windows_service() {
                Ok(()) => {
                    println!("Sieve tamamen durduruldu, ağ ayarları geri yüklendi ve servis kapatıldı.");
                    return;
                }
                Err(e) => {
                    eprintln!("HATA: {}", e);
                    std::process::exit(1);
                }
            },
            "--start-service" => match start_or_enable_windows_service() {
                Ok(()) => {
                    println!("SieveService başlatıldı.");
                    return;
                }
                Err(e) => {
                    eprintln!("HATA: {}", e);
                    std::process::exit(1);
                }
            },
            "--watchdog" => {
                let pid = args.get(2).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                let ev_name = args.get(3).map(|s| s.as_str()).unwrap_or("");
                let ready_name = args.get(4).map(|s| s.as_str()).unwrap_or("");
                run_crash_watchdog(pid, ev_name, ready_name);
                return;
            }
            "--install-service" => match install_windows_service() {
                Ok(()) => {
                    println!("SieveService kurulumu/güncellemesi tamamlandı.");
                    return;
                }
                Err(e) => {
                    eprintln!("HATA: {}", e);
                    std::process::exit(1);
                }
            },
            "--uninstall-service" => match uninstall_windows_service() {
                Ok(()) => {
                    println!("SieveService durduruldu, ayarlar geri yüklendi ve servis kaldırıldı.");
                    return;
                }
                Err(e) => {
                    eprintln!("HATA: {}", e);
                    std::process::exit(1);
                }
            },
            "--run-console" => {
                run_async(run_console_mode());
                return;
            }
            "--service" => {
                if let Err(e) = run_as_windows_service() {
                    log_line(format!("Windows servis başlatma hatası: {}", e));
                    std::process::exit(1);
                }
                return;
            }
            _ => {}
        }
    }

    if run_as_windows_service().is_err() {
        println!(
            "Sieve Service v{} · Derleme {}",
            env!("CARGO_PKG_VERSION"),
            sieve_core::BUILD.trim()
        );
        println!("Kullanım:");
        println!("  --list-adapters          Fiziksel, sanal ve Hotspot adaptörlerini listele");
        println!("  --test <domain...>       Salt okunur canlı DPI teşhisi (0x16 doğrulamalı)");
        println!("  --self-test              Ephemeral loopback uçtan uca test (canlı DNS'e dokunmaz)");
        println!("  --health-check           3 saniyelik hat & sistem sağlık taraması");
        println!("  --ping-doh               Tüm DoH sağlayıcı gecikmelerini ölç");
        println!("  --gsb-detect             GSBWiFi varsayılan rota ve SSID kontrolü (salt okunur)");
        println!("  --gsb-check [--no-speed] Geçici proxy ile HTTPS ve indirme karşılaştırması (~4 MB + başlıklar)");
        println!("  --gsbwifi-probe          GSBWIFI / KYK yurt ağı teşhis raporu (salt okunur)");
        println!("  --discord-diag           Discord aşama aşama bağlantı & güncelleyici tanısı");
        println!("  --restore-dns            Acil DNS, PAC ve Firewall geri yükleme");
        println!("  --stop-service           Yükseltme için servisi silmeden durdur (Yönetici)");
        println!("  --install-service        Windows servisi olarak kur (Yönetici)");
        println!("  --uninstall-service      Ayarları geri yükleyip servisi kaldır (Yönetici)");
        println!("  --run-console            Etkileşimli konsol modunda çalıştır");
        println!("  --service                Windows SCM servis modu");
    }
}

fn run_async<F: std::future::Future>(fut: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    rt.block_on(fut)
}

fn run_list_adapters() {
    let scan = win_net::scan_adapters();
    println!("=== Fiziksel Adaptörler (Seçili) ===");
    for a in &scan.physical_adapters {
        let dns_v4 = if a.was_dhcp_v4 {
            format!("DHCP ({})", a.runtime_servers.join(", "))
        } else {
            format!("Statik ({})", a.original_v4_servers.join(", "))
        };
        let dns_v6 = if a.runtime_ipv6_servers.is_empty() {
            "yok".to_string()
        } else {
            a.runtime_ipv6_servers.join(", ")
        };
        println!(
            "  [OK]   {} | {} | IP={}/{} | IPv4 DNS: {} | IPv6 DNS: {}",
            a.alias,
            a.description,
            a.ipv4_address.as_deref().unwrap_or("-"),
            a.prefix_len,
            dns_v4,
            dns_v6
        );
    }
    println!("=== Atlanan Adaptörler (Dokunulmayacak) ===");
    for s in &scan.skipped_adapters {
        println!("  [SKIP] {}", s);
    }
    let hs = win_net::detect_hotspot_adapter();
    println!("=== Mobil Erişim Noktası (Hotspot) ===");
    if hs.active {
        println!(
            "  [AKTİF] {} | IP={}/{} | Bağlı cihaz: {}",
            hs.alias.as_deref().unwrap_or("-"),
            hs.ip.as_deref().unwrap_or("-"),
            hs.prefix_len,
            hs.client_count
        );
    } else {
        println!(
            "  [KAPALI] Hotspot şu an aktif değil (LAN IP: {})",
            hs.lan_ip.as_deref().unwrap_or("-")
        );
    }
}

async fn run_cli_test(domains: Vec<String>) -> i32 {
    LogBus::global().set_file_enabled(false);
    if domains.is_empty() {
        println!("Kullanım: sieve-service.exe --test domain1 [domain2 ...]");
        return 1;
    }

    let doh = Arc::new(DohClient::default());
    let store = Arc::new(StrategyStore::new(false));
    let matcher = Arc::new(DomainMatcher::new());
    let shield = Arc::new(ExclusionShield::default());
    let proxy = SniProxy::new(matcher, shield, doh, store, 0, 0, false);

    let mut failures = 0;
    println!("=== Sieve v1 Canlı DPI Teşhis (Salt Okunur · Yalnızca 0x16 ServerHello) ===");
    for d in domains {
        let r = proxy.test_domain(&d).await;
        let tag = if r.success { "PASS" } else { failures += 1; "FAIL" };
        println!(
            "[{}] {:<22} | {:<18} | strat={:<12} | {:>4} ms | ip={}",
            tag,
            r.domain.as_deref().unwrap_or(&r.input),
            r.status,
            r.strategy.as_deref().unwrap_or("-"),
            r.latency_ms,
            r.resolved_ip.as_deref().unwrap_or("-")
        );
    }
    if failures == 0 { 0 } else { 2 }
}

async fn run_cli_self_test() -> i32 {
    println!("=== Sieve v1 Uçtan Uca Loopback Self-Test ===");
    println!("(Canlı DNS, PAC, Firewall ve Windows servislerine dokunulmaz.)");
    let report = diagnostics::run_self_test().await;
    for item in &report.items {
        println!(
            "[{}] {:<46} {}",
            if item.passed { "PASS" } else { "FAIL" },
            item.name,
            item.detail
        );
    }
    println!("Sonuç: {} PASS / {} FAIL", report.passed, report.failed);
    if report.failed > 0 {
        println!("--- Detay Logları ---");
        for l in LogBus::global().snapshot().iter().rev().take(20).rev() {
            println!("  {}", l);
        }
    }
    if report.failed == 0 { 0 } else { 1 }
}

async fn run_cli_health_check() {
    LogBus::global().set_file_enabled(false);
    let doh = Arc::new(DohClient::default());
    let h = diagnostics::run_health_scan(&doh).await;
    println!(
        "=== Sieve 3 Saniyelik Hat & Sistem Sağlık Taraması ({} ms) ===",
        h.elapsed_ms
    );
    println!(
        "  ISS DNS Kontrolü : [{}] {}",
        if h.isp_dns_poisoned { "MÜDAHALE" } else { "OK" },
        h.isp_dns_detail
    );
    println!(
        "  IPv6 DNS Kaçağı  : [{}] {}",
        if h.ipv6_dns_detected { "UYARI" } else { "OK" },
        h.ipv6_dns_detail
    );
    println!(
        "  En Hızlı DoH     : {}",
        h.fastest_doh.as_deref().unwrap_or("Ölçülemedi")
    );
    println!(
        "  Önerilen Strateji: {} ({:?}) — {}",
        h.recommended_strategy.as_deref().unwrap_or("-"),
        h.recommended_isp,
        h.strategy_detail
    );
    println!("  Tarayıcı DoH     :");
    if h.browser_doh.is_empty() {
        println!("    - Tespit edilen tarayıcı profili yok");
    } else {
        for b in &h.browser_doh {
            println!(
                "    - {:<8}: {} ({})",
                b.browser,
                if b.enabled { "Açık" } else { "Kapalı" },
                b.mode
            );
        }
    }
}

async fn run_cli_ping_doh() {
    LogBus::global().set_file_enabled(false);
    let doh = Arc::new(DohClient::default());
    let pings = doh.ping_all_providers().await;
    println!("=== DoH Sağlayıcı Gecikme Testi ===");
    for p in pings {
        println!(
            "  [{}] {:<26} | {:>4} ms | {}",
            if p.ok { "OK" } else { "ERR" },
            p.name,
            p.latency_ms,
            p.endpoint
        );
    }
}

async fn run_cli_gsbwifi_probe() {
    LogBus::global().set_file_enabled(false);
    let doh = Arc::new(DohClient::default());
    let report = diagnostics::run_gsbwifi_probe(&doh).await;
    print!("{}", report.summary_text);
}

async fn run_cli_discord_diag() {
    LogBus::global().set_file_enabled(false);
    let doh = Arc::new(DohClient::default());
    let report = diagnostics::run_discord_diagnostics(&doh).await;
    println!(
        "=== Sieve Discord Tanısı ({} ms) ===",
        report.elapsed_ms
    );
    for s in &report.steps {
        println!(
            "  [{}] {:<24} | {:<14} | strat={:<12} | {:>4} ms | {}",
            if s.ok { "OK" } else { "ERR" },
            s.label,
            s.status,
            s.strategy.as_deref().unwrap_or("-"),
            s.latency_ms,
            s.detail
        );
    }
    println!("Özet: {}", report.summary);
}

async fn run_console_mode() {
    recover_stale_state();
    let engine = SieveEngine::new();
    let watcher = engine.spawn_network_watcher();
    let (stop_tx, stop_rx) = watch::channel(false);

    let ipc_engine = Arc::clone(&engine);
    let ipc_rx = stop_rx.clone();
    tokio::spawn(async move {
        serve_named_pipe(ipc_engine, ipc_rx).await;
    });

    if let Err(e) = engine.start().await {
        log_line(format!("Konsol motor başlatma uyarısı: {}", e));
    }

    println!("Sieve konsol modunda çalışıyor. Durdurmak için Ctrl+C...");
    let _ = tokio::signal::ctrl_c().await;
    drop(watcher);
    let _ = stop_tx.send(true);
    engine.shutdown().await;
    let _ = tokio::task::spawn_blocking(win_net::force_restore_pac).await;
}

fn recover_stale_state() {
    let had_pac = win_net::has_active_proxy_backup();
    let had_dns = win_net::has_active_dns_backup();
    if had_pac {
        log_line("Önceki oturumdan kalan aktif PAC yedeği bulundu, geri yükleniyor.");
        win_net::restore_system_pac();
    }
    if had_dns {
        log_line("Önceki oturumdan kalan aktif DNS yedeği bulundu, geri yükleniyor.");
        win_net::restore_original_dns();
    }
    if had_pac || had_dns {
        let _ = win_net::configure_firewall_rules(None, None, 8080, false, false);
    }
}

/// Pure-Win32 crash / force-kill watchdog (zero shell, zero driver).
/// Watches the parent `sieve-service.exe` PID via `WaitForMultipleObjects`:
/// - Signals `ready_event_name` as soon as handles are acquired so the service starts race-free.
/// - If the clean-stop named event fires first, exits silently.
/// - If the service process terminates unexpectedly (TerminateProcess / crash),
///   acquires `Global\Sieve_NetRecovery_Mutex` and verifies no newer service PID took over,
///   then immediately restores DNS, PAC, and Firewall so internet NEVER stays broken.
#[cfg(windows)]
fn run_crash_watchdog(parent_pid: u32, clean_event_name: &str, ready_event_name: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        CreateMutexW, OpenEventW, OpenProcess, ReleaseMutex, SetEvent, WaitForMultipleObjects,
        WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE, PROCESS_SYNCHRONIZE,
        SYNCHRONIZATION_SYNCHRONIZE,
    };

    if parent_pid == 0 || clean_event_name.is_empty() {
        return;
    }
    unsafe {
        let Ok(proc_h) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) else {
            return;
        };
        let wide: Vec<u16> = clean_event_name.encode_utf16().chain(Some(0)).collect();
        let Ok(ev_h) = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide.as_ptr())) else {
            let _ = CloseHandle(proc_h);
            return;
        };
        if !ready_event_name.is_empty() {
            let rwide: Vec<u16> = ready_event_name.encode_utf16().chain(Some(0)).collect();
            if let Ok(rh) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(rwide.as_ptr())) {
                let _ = SetEvent(rh);
                let _ = CloseHandle(rh);
            }
        }
        let handles: [HANDLE; 2] = [ev_h, proc_h];
        let waited = WaitForMultipleObjects(&handles, false, INFINITE);
        let _ = CloseHandle(ev_h);
        let _ = CloseHandle(proc_h);

        // Index 0 = clean stop event -> exit quietly. Index 1 = service process died unexpectedly!
        if waited == WAIT_OBJECT_0 {
            return;
        }
        let mtx_name: Vec<u16> = "Global\\Sieve_NetRecovery_Mutex\0".encode_utf16().collect();
        let mtx = CreateMutexW(None, false, PCWSTR(mtx_name.as_ptr())).ok();
        if let Some(m) = mtx {
            let _ = WaitForSingleObject(m, 5000);
        }
        // Only restore if a newer SieveService instance has NOT already taken over.
        let still_owner = win_net::read_active_service_pid()
            .map(|active| active == parent_pid)
            .unwrap_or(true);
        if still_owner {
            win_net::force_restore_pac();
            let _ = win_net::configure_firewall_rules(None, None, 8080, false, false);
            let _ = win_net::force_restore_dns();
            win_net::log_windows_event(
                true,
                "SieveService beklenmedik şekilde sonlandı; gözetmen DNS, PAC ve Firewall ayarlarını otomatik geri yükledi.",
            );
        }
        if let Some(m) = mtx {
            let _ = ReleaseMutex(m);
            let _ = CloseHandle(m);
        }
    }
}

#[cfg(not(windows))]
fn run_crash_watchdog(_parent_pid: u32, _clean_event_name: &str, _ready_event_name: &str) {}

async fn serve_named_pipe(engine: Arc<SieveEngine>, mut stop_rx: watch::Receiver<bool>) {
    // Keep one listening pipe instance ready so concurrent UI RPCs never hit ERROR_FILE_NOT_FOUND,
    // and never call connect() again on an already-connected instance if max_instances is reached.
    let mut server = match ipc::create_secure_pipe_server(true) {
        Ok(s) => Some(s),
        Err(e) => {
            log_line(format!("İlk IPC pipe oluşturulamadı: {}", e));
            return;
        }
    };

    loop {
        if *stop_rx.borrow() {
            break;
        }
        if server.is_none() {
            match ipc::create_secure_pipe_server(false) {
                Ok(s) => server = Some(s),
                Err(e) => {
                    log_line(format!("Sonraki IPC pipe oluşturulamadı: {}", e));
                    tokio::select! {
                        _ = stop_rx.changed() => {
                            if *stop_rx.borrow() { break; }
                        }
                        _ = tokio::time::sleep(Duration::from_millis(100)) => {}
                    }
                    continue;
                }
            }
        }

        let cur = server.as_mut().unwrap();
        tokio::select! {
            _ = stop_rx.changed() => {
                if *stop_rx.borrow() {
                    break;
                }
            }
            conn = cur.connect() => {
                let mut accepted = server.take().unwrap();
                if conn.is_ok() {
                    let eng = Arc::clone(&engine);
                    tokio::spawn(async move {
                        let mut line = String::new();
                        let read_res = {
                            // Bound IPC request line to MAX_IPC_LINE_BYTES (prevents OOM DoS!)
                            let mut reader = BufReader::new((&mut accepted).take(MAX_IPC_LINE_BYTES as u64));
                            tokio::time::timeout(
                                Duration::from_secs(5),
                                reader.read_line(&mut line),
                            )
                            .await
                        };
                        if matches!(read_res, Ok(Ok(n)) if n > 0) && !line.trim().is_empty() {
                            let is_admin = ipc::is_pipe_client_admin(&accepted);
                            let client_sid = ipc::pipe_client_sid(&accepted);
                            let resp = match serde_json::from_str::<IpcRequest>(&line) {
                                Ok(req) => eng.handle_ipc(req, is_admin, client_sid).await,
                                Err(e) => IpcResponse::err(format!("Geçersiz IPC isteği: {}", e)),
                            };
                            if let Ok(mut out) = serde_json::to_string(&resp) {
                                out.push('\n');
                                let _ = tokio::time::timeout(
                                    Duration::from_secs(5),
                                    async {
                                        accepted.write_all(out.as_bytes()).await?;
                                        accepted.flush().await
                                    },
                                )
                                .await;
                            }
                        }
                    });
                }
            }
        }
    }
}

#[cfg(windows)]
mod win_svc {
    use super::*;
    use windows_service::service::{
        PowerEventParam, ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState,
        ServiceStatus, ServiceType, SessionChangeReason,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::{define_windows_service, service_dispatcher};

    enum SvcEvent {
        PowerResume,
        SessionChanged,
    }

    define_windows_service!(ffi_service_main, service_main);

    pub fn dispatch() -> windows_service::Result<()> {
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)
    }

    fn service_main(_args: Vec<OsString>) {
        if let Err(e) = run_service() {
            win_net::log_windows_event(true, &format!("SieveService çalışma hatası: {}", e));
        }
    }

    fn run_service() -> windows_service::Result<()> {
        let (evt_tx, mut evt_rx) = tokio::sync::mpsc::unbounded_channel::<SvcEvent>();
        let stop_notify = Arc::new(tokio::sync::Notify::new());
        let stop_reason = Arc::new(std::sync::Mutex::new(String::new()));
        let (stop_tx, stop_rx) = watch::channel(false);

        let notify_cb = Arc::clone(&stop_notify);
        let reason_cb = Arc::clone(&stop_reason);
        // Non-blocking SCM control handler: NEVER perform heavy I/O inside HandlerEx!
        let status_handle = service_control_handler::register(
            SERVICE_NAME,
            move |control_event| match control_event {
                ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
                ServiceControl::Stop | ServiceControl::Shutdown | ServiceControl::Preshutdown => {
                    if let Ok(mut r) = reason_cb.try_lock() {
                        *r = format!("{:?}", control_event);
                    }
                    notify_cb.notify_one();
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::PowerEvent(PowerEventParam::ResumeAutomatic)
                | ServiceControl::PowerEvent(PowerEventParam::ResumeSuspend) => {
                    let _ = evt_tx.send(SvcEvent::PowerResume);
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::SessionChange(param) => {
                    if matches!(
                        param.reason,
                        SessionChangeReason::SessionLogon | SessionChangeReason::SessionUnlock
                    ) {
                        let _ = evt_tx.send(SvcEvent::SessionChanged);
                    }
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::PowerEvent(_) => ServiceControlHandlerResult::NoError,
                _ => ServiceControlHandlerResult::NotImplemented,
            },
        )?;

        status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::StartPending,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::from_secs(10),
            process_id: None,
        })?;

        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("service tokio runtime");

        if let Err(e) = sieve_core::paths::harden_data_dir(&sieve_core::paths::AppPaths::get().data_dir) {
            win_net::log_windows_event(true, &format!("Sieve data ACL sertleştirme uyarısı: {}", e));
        }

        // Serialize against any exiting crash watchdog and record our active PID.
        win_net::write_active_service_pid(std::process::id());
        let engine = SieveEngine::new();
        let watcher = rt.block_on(async {
            recover_stale_state();
            engine.spawn_network_watcher()
        });

        // Spawn and synchronize crash/force-kill watchdog BEFORE starting engine/DNS!
        let watchdog_guard = spawn_crash_watchdog_child();
        if watchdog_guard.is_none() {
            log_line("UYARI: Çökme kurtarma gözetmeni başlatılamadı.");
        }

        let ipc_engine = Arc::clone(&engine);
        let ipc_rx = stop_rx.clone();
        rt.spawn(async move {
            serve_named_pipe(ipc_engine, ipc_rx).await;
        });

        // Auto-start protection after reboot or SCM crash recovery ONLY if user did not stop Sieve!
        let (auto_start, user_stopped) = {
            let cfg = engine.config.read().unwrap_or_else(|e| e.into_inner());
            (cfg.auto_start_protection, cfg.user_stopped)
        };
        if auto_start && !user_stopped {
            engine.set_want_auto_start(true);
            let boot_eng = Arc::clone(&engine);
            let boot_stop = stop_rx.clone();
            rt.spawn(async move {
                for attempt in 0..8 {
                    if *boot_stop.borrow() || boot_eng.is_running() {
                        return;
                    }
                    match boot_eng.start_if_wanted().await {
                        Ok(()) => {
                            log_line("Servis açılışında koruma otomatik başlatıldı.");
                            return;
                        }
                        Err(e) => {
                            if attempt == 7 {
                                log_line(format!("Otomatik koruma ertelendi (ağ hazır olduğunda başlayacak): {}", e));
                                return;
                            }
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                    }
                }
            });
        }

        status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Running,
            controls_accepted: ServiceControlAccept::STOP
                | ServiceControlAccept::SHUTDOWN
                | ServiceControlAccept::PRESHUTDOWN
                | ServiceControlAccept::POWER_EVENT
                | ServiceControlAccept::SESSION_CHANGE,
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        })?;

        log_line("SieveService çalışıyor (PRESHUTDOWN + SESSION_CHANGE kalkanı aktif).");

        rt.block_on(async {
            loop {
                tokio::select! {
                    biased;
                    _ = stop_notify.notified() => {
                        let reason = stop_reason
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .clone();
                        log_line(format!("Servis durdurma sinyali alındı: {}", reason));
                        break;
                    }
                    ev = evt_rx.recv() => {
                        match ev {
                            Some(SvcEvent::PowerResume) => {
                                engine.handle_power_resume().await;
                            }
                            Some(SvcEvent::SessionChanged) => {
                                engine.handle_session_change().await;
                            }
                            None => break,
                        }
                    }
                }
            }
        });

        status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::StopPending,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::from_secs(10),
            process_id: None,
        })?;

        drop(watcher);
        let _ = stop_tx.send(true);
        rt.block_on(async {
            engine.shutdown().await;
            let _ = tokio::task::spawn_blocking(|| {
                win_net::force_restore_pac();
                let _ = win_net::configure_firewall_rules(None, None, 8080, false, false);
                let _ = win_net::force_restore_dns();
            })
            .await;
        });
        LogBus::global().flush();
        drop(rt);
        drop(watchdog_guard);

        status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Stopped,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        })?;
        Ok(())
    }
    struct WatchdogGuard {
        clean_event: windows::Win32::Foundation::HANDLE,
    }

    impl Drop for WatchdogGuard {
        fn drop(&mut self) {
            use windows::Win32::Foundation::CloseHandle;
            use windows::Win32::System::Threading::SetEvent;
            if !self.clean_event.is_invalid() {
                unsafe {
                    let _ = SetEvent(self.clean_event);
                    let _ = CloseHandle(self.clean_event);
                }
            }
        }
    }

    fn spawn_crash_watchdog_child() -> Option<WatchdogGuard> {
        use std::os::windows::process::CommandExt;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let pid = std::process::id();
        let ev_name = format!("Global\\Sieve_Service_CleanStop_{pid}");
        let ready_name = format!("Global\\Sieve_Watchdog_Ready_{pid}");
        let wide: Vec<u16> = ev_name.encode_utf16().chain(Some(0)).collect();
        let rwide: Vec<u16> = ready_name.encode_utf16().chain(Some(0)).collect();
        let ev_h = unsafe { CreateEventW(None, true, false, PCWSTR(wide.as_ptr())).ok()? };
        let ready_h = unsafe { CreateEventW(None, true, false, PCWSTR(rwide.as_ptr())).ok() };
        let exe = match env::current_exe() {
            Ok(p) => p,
            Err(_) => {
                unsafe {
                    if let Some(rh) = ready_h {
                        let _ = CloseHandle(rh);
                    }
                    let _ = CloseHandle(ev_h);
                }
                return None;
            }
        };
        let spawned = std::process::Command::new(exe)
            .args(["--watchdog", &pid.to_string(), &ev_name, &ready_name])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        if spawned.is_err() {
            unsafe {
                if let Some(rh) = ready_h {
                    let _ = CloseHandle(rh);
                }
                let _ = CloseHandle(ev_h);
            }
            return None;
        }
        if let Some(rh) = ready_h {
            unsafe {
                let _ = WaitForSingleObject(rh, 1500);
                let _ = CloseHandle(rh);
            }
        }
        Some(WatchdogGuard { clean_event: ev_h })
    }
}

fn run_as_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        win_svc::dispatch().map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("Only supported on Windows".into())
    }
}

#[cfg(windows)]
fn wait_for_process_exit(pid: u32, timeout_ms: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(handle, timeout_ms);
            let _ = CloseHandle(handle);
        } else {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// Stops SieveService cleanly WITHOUT deleting it (eliminates upgrade ERROR_SERVICE_MARKED_FOR_DELETE 1072!).
fn stop_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_service::service::{ServiceAccess, ServiceState};
        use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .map_err(|e| format!("SCM açılamadı: {}", e))?;
        let Ok(service) =
            manager.open_service(SERVICE_NAME, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS)
        else {
            return Ok(());
        };
        let mut pid = service.query_status().ok().and_then(|s| s.process_id);
        let _ = service.stop();
        for _ in 0..75 {
            if let Ok(status) = service.query_status() {
                if pid.is_none() {
                    pid = status.process_id;
                }
                if status.current_state == ServiceState::Stopped {
                    // Wait briefly for the OS process image lock to release before installer overwrites the exe
                    if let Some(p) = pid {
                        wait_for_process_exit(p, 1500);
                    } else {
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Err("SieveService zaman aşımı içinde durdurulamadı.".into())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[cfg(windows)]
fn is_win32_svc_error(err: &windows_service::Error, code: i32) -> bool {
    matches!(err, windows_service::Error::Winapi(ref io) if io.raw_os_error() == Some(code))
}

#[cfg(windows)]
fn apply_scm_recovery(service: &windows_service::service::Service, enabled: bool) -> Result<(), String> {
    use windows_service::service::{
        ServiceAction, ServiceActionType, ServiceFailureActions, ServiceFailureResetPeriod,
    };
    let actions = if enabled {
        vec![
            ServiceAction {
                action_type: ServiceActionType::Restart,
                delay: Duration::from_secs(5),
            },
            ServiceAction {
                action_type: ServiceActionType::Restart,
                delay: Duration::from_secs(15),
            },
            ServiceAction {
                action_type: ServiceActionType::None,
                delay: Duration::default(),
            },
        ]
    } else {
        vec![ServiceAction {
            action_type: ServiceActionType::None,
            delay: Duration::default(),
        }]
    };
    service
        .update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
            reboot_msg: None,
            command: None,
            actions: Some(actions),
        })
        .map_err(|e| format!("SCM kurtarma politikası güncellenemedi: {e}"))
}

/// Full stop: persists `user_stopped = true`, stops engine & restores DNS/PAC/Firewall,
/// stops `SieveService`, switches start type to `DemandStart` (Manual), disables SCM crash
/// recovery, and verifies ports 53/443/8080 are free.
fn stop_full_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_service::service::{
            ServiceAccess, ServiceErrorControl, ServiceInfo, ServiceStartType, ServiceState,
            ServiceType,
        };
        use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

        let mut remaining: Vec<String> = Vec::new();

        // 1. Persist user_stopped = true on disk AND HKLM registry so non-admin tray sees it too.
        let mut cfg = sieve_core::config::SieveConfig::load();
        let proxy_port = cfg.hotspot_sharing.proxy_port;
        let skip_dns = cfg.skip_system_dns;
        let http80 = cfg.enable_http_port_80;
        cfg.user_stopped = true;
        if let Err(e) = cfg.save() {
            remaining.push(format!("Durdurma tercihi diske kaydedilemedi: {e}"));
        }
        if let Err(e) = win_net::write_user_stopped_state(true) {
            remaining.push(format!("Durdurma tercihi kayıt defterine yazılamadı: {e}"));
        }

        // 2. Ask running service over IPC to stop cleanly if reachable.
        let _ = run_async(async {
            let _ = tokio::time::timeout(
                Duration::from_secs(8),
                ipc::send_request(&IpcRequest::FullStop),
            )
            .await;
        });

        // 3. Stop SieveService via SCM, set StartType = DemandStart (Manual), disable crash recovery.
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .map_err(|e| format!("SCM açılamadı (Yönetici yetkisi gerekir): {e}"))?;

        match manager.open_service(
            SERVICE_NAME,
            ServiceAccess::STOP
                | ServiceAccess::QUERY_STATUS
                | ServiceAccess::QUERY_CONFIG
                | ServiceAccess::CHANGE_CONFIG,
        ) {
            Ok(service) => {
                if let Err(e) = apply_scm_recovery(&service, false) {
                    remaining.push(e);
                }
                match service.query_config() {
                    Ok(existing_cfg) => {
                        let mut clean_info = ServiceInfo {
                            name: OsString::from(SERVICE_NAME),
                            display_name: existing_cfg.display_name,
                            service_type: ServiceType::OWN_PROCESS,
                            start_type: ServiceStartType::OnDemand,
                            error_control: ServiceErrorControl::Normal,
                            executable_path: existing_cfg.executable_path,
                            launch_arguments: Vec::new(),
                            dependencies: existing_cfg.dependencies,
                            account_name: existing_cfg.account_name,
                            account_password: None,
                        };
                        if let Ok(exe_path) = env::current_exe() {
                            clean_info.executable_path = exe_path;
                            clean_info.launch_arguments = vec![OsString::from("--service")];
                        }
                        if let Err(e) = service.change_config(&clean_info) {
                            remaining.push(format!("Servis başlangıç türü Manual yapılamadı: {e}"));
                        }
                    }
                    Err(e) => {
                        remaining.push(format!("Servis yapılandırması okunamadı: {e}"));
                    }
                }

                let mut pid = service.query_status().ok().and_then(|s| s.process_id);
                if let Ok(st) = service.query_status() {
                    if st.current_state != ServiceState::Stopped {
                        let _ = service.stop();
                    }
                }
                let mut stopped_ok = false;
                for _ in 0..75 {
                    if let Ok(status) = service.query_status() {
                        if pid.is_none() {
                            pid = status.process_id;
                        }
                        if status.current_state == ServiceState::Stopped {
                            if let Some(p) = pid {
                                wait_for_process_exit(p, 2000);
                            } else {
                                std::thread::sleep(Duration::from_millis(300));
                            }
                            stopped_ok = true;
                            break;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                if !stopped_ok {
                    remaining.push("SieveService zaman aşımı içinde durdurulamadı.".into());
                }
            }
            Err(e) if is_win32_svc_error(&e, 1060) => {
                // Service is not installed; nothing to stop in SCM.
            }
            Err(e) => {
                remaining.push(format!("SieveService açılamadı: {e}"));
            }
        }

        // 4. Guarantee DNS, PAC, and Firewall are restored even if service wasn't running.
        if let Err(e) = win_net::configure_firewall_rules(None, None, proxy_port, false, false) {
            remaining.push(format!("Güvenlik duvarı kuralları temizlenemedi: {e}"));
        }
        let had_pac = win_net::has_active_proxy_backup();
        if had_pac && !win_net::restore_system_pac() {
            win_net::force_restore_pac();
            if win_net::has_active_proxy_backup() {
                remaining.push("Sistem PAC/Proxy ayarları geri yüklenemedi.".into());
            }
        }
        let had_dns = win_net::has_active_dns_backup();
        if had_dns && !win_net::restore_original_dns() {
            let _ = win_net::force_restore_dns();
            if win_net::has_active_dns_backup() {
                remaining.push("Sistem DNS ayarları geri yüklenemedi.".into());
            }
        }

        // 5. Verify ports are free (UDP 53, TCP 53, TCP 443, TCP 80 if enabled, TCP proxy_port).
        let mut ports_free = false;
        for _ in 0..10 {
            let proxy_ok = win_net::check_port_available(proxy_port, false);
            let ok = if skip_dns {
                proxy_ok
            } else {
                win_net::check_port_available(53, true)
                    && win_net::check_port_available(53, false)
                    && win_net::check_port_available(443, false)
                    && (!http80 || win_net::check_port_available(80, false))
                    && proxy_ok
            };
            if ok {
                ports_free = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !ports_free {
            remaining.push(format!("Portlar (53/443/{proxy_port}) hâlâ meşgul."));
        }

        if remaining.is_empty() {
            Ok(())
        } else {
            Err(remaining.join(" | "))
        }
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

/// Explicitly starts SieveService (called only when user clicks Start).
/// Re-enables the service even if it was Disabled or Manual, clears `user_stopped`,
/// applies startup type according to `auto_start_protection`, and waits for Running.
fn start_or_enable_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::path::PathBuf;
        use windows_service::service::{
            ServiceAccess, ServiceDependency, ServiceErrorControl, ServiceInfo, ServiceStartType,
            ServiceState, ServiceType,
        };
        use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

        let mut cfg = sieve_core::config::SieveConfig::load();
        cfg.user_stopped = false;
        cfg.enforce_anticheat_policy();
        let _ = cfg.save();

        let desired_start = if cfg.auto_start_protection {
            ServiceStartType::AutoStart
        } else {
            ServiceStartType::OnDemand
        };

        let exe_path: PathBuf = env::current_exe().map_err(|e| e.to_string())?;
        sieve_core::paths::harden_data_dir(&sieve_core::paths::AppPaths::get().data_dir)
            .map_err(|e| format!("Veri klasörü ACL sertleştirilemedi: {e}"))?;
        let manager = ServiceManager::local_computer(
            None::<&str>,
            ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
        )
        .map_err(|e| format!("SCM açılamadı (Yönetici yetkisi gerekir): {e}"))?;

        let service_info = ServiceInfo {
            name: OsString::from(SERVICE_NAME),
            display_name: OsString::from(SERVICE_DISPLAY_NAME),
            service_type: ServiceType::OWN_PROCESS,
            start_type: desired_start,
            error_control: ServiceErrorControl::Normal,
            executable_path: exe_path,
            launch_arguments: vec![OsString::from("--service")],
            dependencies: vec![
                ServiceDependency::Service(OsString::from("Tcpip")),
                ServiceDependency::Service(OsString::from("Dnscache")),
                ServiceDependency::Service(OsString::from("nsi")),
            ],
            account_name: None,
            account_password: None,
        };

        let service = match manager.open_service(
            SERVICE_NAME,
            ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS,
        ) {
            Ok(existing) => {
                existing
                    .change_config(&service_info)
                    .map_err(|e| format!("Servis yapılandırılıp etkinleştirilemedi: {e}"))?;
                existing
            }
            Err(_) => manager
                .create_service(
                    &service_info,
                    ServiceAccess::CHANGE_CONFIG
                        | ServiceAccess::START
                        | ServiceAccess::QUERY_STATUS,
                )
                .map_err(|e| format!("Servis oluşturulamadı: {e}"))?,
        };

        let _ = service.set_description(SERVICE_DESCRIPTION);
        let _ = apply_scm_recovery(&service, true);

        if let Err(e) = service.start(&[] as &[&str]) {
            if !is_win32_svc_error(&e, 1056) {
                return Err(format!("Servis başlatılamadı: {e}"));
            }
        }
        for _ in 0..50 {
            if let Ok(st) = service.query_status() {
                if st.current_state == ServiceState::Running {
                    let _ = win_net::write_user_stopped_state(false);
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        // Roll back persisted user_stopped if service never reached Running.
        cfg.user_stopped = true;
        let _ = cfg.save();
        let _ = win_net::write_user_stopped_state(true);
        Err("SieveService başlatıldı ancak Running durumuna geçemedi.".into())
    }
    #[cfg(not(windows))]
    {
        Err("Only supported on Windows".into())
    }
}

fn install_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::path::PathBuf;
        use windows_service::service::{
            ServiceAccess, ServiceDependency, ServiceErrorControl, ServiceInfo, ServiceStartType,
            ServiceType,
        };
        use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

        let cfg = sieve_core::config::SieveConfig::load();
        let exe_path: PathBuf = env::current_exe().map_err(|e| e.to_string())?;
        sieve_core::paths::harden_data_dir(&sieve_core::paths::AppPaths::get().data_dir)
            .map_err(|e| format!("Veri klasörü ACL sertleştirilemedi: {}", e))?;
        let manager = ServiceManager::local_computer(
            None::<&str>,
            ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
        )
        .map_err(|e| format!("SCM açılamadı (Yönetici yetkisi gerekir): {}", e))?;

        let existing_opt = manager
            .open_service(
                SERVICE_NAME,
                ServiceAccess::CHANGE_CONFIG
                    | ServiceAccess::START
                    | ServiceAccess::QUERY_STATUS
                    | ServiceAccess::QUERY_CONFIG,
            )
            .ok();

        // Preserve user's Disabled / Manual / user_stopped preference across upgrades!
        let existing_start = existing_opt
            .as_ref()
            .and_then(|s| s.query_config().ok())
            .map(|c| c.start_type);

        let keep_stopped = cfg.user_stopped
            || matches!(
                existing_start,
                Some(ServiceStartType::Disabled | ServiceStartType::OnDemand)
            );

        let start_type = if let Some(prev @ (ServiceStartType::Disabled | ServiceStartType::OnDemand)) =
            existing_start
        {
            prev
        } else if cfg.user_stopped || !cfg.auto_start_protection {
            ServiceStartType::OnDemand
        } else {
            ServiceStartType::AutoStart
        };

        let service_info = ServiceInfo {
            name: OsString::from(SERVICE_NAME),
            display_name: OsString::from(SERVICE_DISPLAY_NAME),
            service_type: ServiceType::OWN_PROCESS,
            start_type,
            error_control: ServiceErrorControl::Normal,
            executable_path: exe_path,
            launch_arguments: vec![OsString::from("--service")],
            dependencies: vec![
                ServiceDependency::Service(OsString::from("Tcpip")),
                ServiceDependency::Service(OsString::from("Dnscache")),
                ServiceDependency::Service(OsString::from("nsi")),
            ],
            account_name: None,
            account_password: None,
        };

        let service = match existing_opt {
            Some(existing) => {
                existing
                    .change_config(&service_info)
                    .map_err(|e| format!("Mevcut servis güncellenemedi: {}", e))?;
                existing
            }
            None => manager
                .create_service(
                    &service_info,
                    ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS,
                )
                .map_err(|e| format!("Servis oluşturulamadı: {}", e))?,
        };

        let _ = service.set_description(SERVICE_DESCRIPTION);
        let _ = apply_scm_recovery(&service, !keep_stopped);

        if keep_stopped {
            let _ = win_net::write_user_stopped_state(true);
            log_line(
                "SieveService güncellendi ancak kullanıcı durdurduğu için kapalı (stopped) bırakıldı.",
            );
            return Ok(());
        }

        let _ = win_net::write_user_stopped_state(false);
        if let Err(e) = service.start(&[] as &[&str]) {
            if !is_win32_svc_error(&e, 1056) {
                return Err(format!("Servis başlatılamadı: {}", e));
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Only supported on Windows".into())
    }
}

fn uninstall_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_service::service::{ServiceAccess, ServiceState};
        use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .map_err(|e| format!("SCM açılamadı (Yönetici yetkisi gerekir): {}", e))?;

        match manager.open_service(
            SERVICE_NAME,
            ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS,
        ) {
            Ok(service) => {
                let mut pid = service.query_status().ok().and_then(|s| s.process_id);
                let _ = service.stop();
                for _ in 0..75 {
                    if let Ok(status) = service.query_status() {
                        if pid.is_none() {
                            pid = status.process_id;
                        }
                        if status.current_state == ServiceState::Stopped {
                            if let Some(p) = pid {
                                wait_for_process_exit(p, 2000);
                            } else {
                                std::thread::sleep(Duration::from_millis(350));
                            }
                            break;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                service
                    .delete()
                    .map_err(|e| format!("Servis silinemedi: {}", e))?;
            }
            Err(e) => {
                let msg = e.to_string();
                // Allow continuing if service simply does not exist (1060)
                if !msg.contains("1060") {
                    return Err(format!("Servis açılamadı: {}", msg));
                }
            }
        }

        win_net::force_restore_pac();
        let _ = win_net::configure_firewall_rules(None, None, 8080, false, false);
        let _ = win_net::force_restore_dns();
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Only supported on Windows".into())
    }
}
