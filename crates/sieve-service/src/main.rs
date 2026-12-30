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
            "--install-service" => match install_windows_service() {
                Ok(()) => {
                    println!("SieveService başarıyla kuruldu ve başlatıldı.");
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
    if win_net::has_active_proxy_backup() {
        log_line("Önceki oturumdan kalan aktif PAC yedeği bulundu, geri yükleniyor.");
        win_net::restore_system_pac();
    }
    if win_net::has_active_dns_backup() {
        log_line("Önceki oturumdan kalan aktif DNS yedeği bulundu, geri yükleniyor.");
        win_net::restore_original_dns();
    }
}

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

        let engine = SieveEngine::new();
        let watcher = rt.block_on(async {
            recover_stale_state();
            engine.spawn_network_watcher()
        });

        let ipc_engine = Arc::clone(&engine);
        let ipc_rx = stop_rx.clone();
        rt.spawn(async move {
            serve_named_pipe(ipc_engine, ipc_rx).await;
        });

        // Auto-start protection after reboot or SCM crash recovery if configured!
        let auto_start = engine
            .config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .auto_start_protection;
        if auto_start {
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

fn install_windows_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::path::PathBuf;
        use windows_service::service::{
            ServiceAccess, ServiceAction, ServiceActionType, ServiceDependency,
            ServiceErrorControl, ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo,
            ServiceStartType, ServiceType,
        };
        use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

        let exe_path: PathBuf = env::current_exe().map_err(|e| e.to_string())?;
        sieve_core::paths::harden_data_dir(&sieve_core::paths::AppPaths::get().data_dir)
            .map_err(|e| format!("Veri klasörü ACL sertleştirilemedi: {}", e))?;
        let manager = ServiceManager::local_computer(
            None::<&str>,
            ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
        )
        .map_err(|e| format!("SCM açılamadı (Yönetici yetkisi gerekir): {}", e))?;

        let service_info = ServiceInfo {
            name: OsString::from(SERVICE_NAME),
            display_name: OsString::from(SERVICE_DISPLAY_NAME),
            service_type: ServiceType::OWN_PROCESS,
            start_type: ServiceStartType::AutoStart,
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
                    .map_err(|e| format!("Mevcut servis güncellenemedi: {}", e))?;
                existing
            }
            Err(_) => manager
                .create_service(
                    &service_info,
                    ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS,
                )
                .map_err(|e| format!("Servis oluşturulamadı: {}", e))?,
        };

        let _ = service.set_description(SERVICE_DESCRIPTION);
        let _ = service.update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![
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
            ]),
        });

        if let Err(e) = service.start(&[] as &[&str]) {
            let msg = e.to_string();
            // Ignore ERROR_SERVICE_ALREADY_RUNNING (1056)
            if !msg.contains("1056") {
                return Err(format!("Servis başlatılamadı: {}", msg));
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
