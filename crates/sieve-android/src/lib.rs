mod field_events;
mod state;
mod tun_engine;

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jint, jstring, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};
use sieve_core::log_bus::{log_line, LogBus};
use state::{AndroidConfig, AndroidEngine};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static ENGINE: OnceLock<Arc<AndroidEngine>> = OnceLock::new();
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static VPN_SERVICE_REF: OnceLock<Mutex<Option<Arc<(JavaVM, GlobalRef)>>>> = OnceLock::new();

fn vpn_service_slot() -> &'static Mutex<Option<Arc<(JavaVM, GlobalRef)>>> {
    VPN_SERVICE_REF.get_or_init(|| Mutex::new(None))
}

fn android_protect_fd(fd: i32) -> bool {
    if fd < 0 {
        return false;
    }
    // Clone the handle so the lock is not held during the Binder call below.
    let service = vpn_service_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(service) = service else {
        return true;
    };
    let (vm, service_ref) = &*service;
    let Ok(mut env) = vm.attach_current_thread_as_daemon() else {
        return false;
    };
    let res = env.call_method(
        service_ref.as_obj(),
        "protect",
        "(I)Z",
        &[JValue::Int(fd)],
    );
    match res {
        Ok(val) => val.z().unwrap_or(false),
        Err(_) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            false
        }
    }
}

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

fn engine() -> &'static Arc<AndroidEngine> {
    ENGINE.get_or_init(|| AndroidEngine::new(DATA_DIR.get().cloned()))
}

fn jstr_to_string(env: &mut JNIEnv, s: JString) -> String {
    if s.is_null() {
        return String::new();
    }
    match env.get_string(&s) {
        Ok(js) => js.to_string_lossy().into_owned(),
        Err(_) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            String::new()
        }
    }
}

fn to_jstring(env: &JNIEnv, val: &str) -> jstring {
    // On failure a Java exception is pending; no further JNI call is allowed then.
    env.new_string(val)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

/// Keeps a Rust panic from crossing the JNI boundary, which would abort the whole app.
fn guarded<T>(name: &str, fallback: impl FnOnce() -> T, body: impl FnOnce() -> T) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
        Ok(v) => v,
        Err(_) => {
            log::error!("panic caught in {name}");
            fallback()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeEnableFieldEvents(
    _env: JNIEnv,
    _class: JClass,
) {
    guarded("nativeEnableFieldEvents", || (), move || {
        field_events::enable();
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeSetFieldEventsEnabled(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    guarded("nativeSetFieldEventsEnabled", || (), move || {
        field_events::set_enabled(enabled != 0);
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeDrainFieldEvents(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeDrainFieldEvents", || to_jstring(&fallback_env, "{}"), move || {
        to_jstring(&env, &field_events::drain())
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeSetVpnService(
    env: JNIEnv,
    _class: JClass,
    service: JObject,
) {
    guarded("nativeSetVpnService", || (), move || {
        let mut slot = vpn_service_slot().lock().unwrap_or_else(|e| e.into_inner());
        if service.is_null() {
            *slot = None;
            sieve_core::net_protect::set_socket_protector(None);
            return;
        }
        if let (Ok(vm), Ok(global_ref)) = (env.get_java_vm(), env.new_global_ref(service)) {
            *slot = Some(Arc::new((vm, global_ref)));
            sieve_core::net_protect::set_socket_protector(Some(android_protect_fd));
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
) {
    guarded("nativeInit", || (), move || {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("SieveRust"),
        );

        // Never persist plaintext browsing logs on Android storage
        LogBus::global().set_file_enabled(false);

        let dir = jstr_to_string(&mut env, data_dir);
        if !dir.is_empty() {
            let _ = DATA_DIR.set(PathBuf::from(dir));
        }
        let _ = runtime();
        let _ = engine();
        log_line("[ANDROID] Sieve Rust çekirdeği hazır.");
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeStartVpn(
    mut env: JNIEnv,
    _class: JClass,
    tun_fd: jint,
    config_json: JString,
) -> jboolean {
    guarded("nativeStartVpn", || JNI_FALSE, move || {
        let cfg_str = jstr_to_string(&mut env, config_json);
        let eng = Arc::clone(engine());
        if !cfg_str.trim().is_empty() {
            match serde_json::from_str::<AndroidConfig>(&cfg_str) {
                Ok(cfg) => eng.apply_config(cfg),
                Err(e) => {
                    log_line(format!("[ANDROID] VPN başlatma JSON hatası: {e}"));
                    return JNI_FALSE;
                }
            }
        }

        #[cfg(unix)]
        {
            match tun_engine::start_tun_engine(eng, tun_fd, runtime().handle().clone()) {
                Ok(()) => JNI_TRUE,
                Err(e) => {
                    log_line(format!("[ANDROID] VPN başlatma hatası: {e}"));
                    JNI_FALSE
                }
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tun_fd;
            JNI_FALSE
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeStopVpn(
    _env: JNIEnv,
    _class: JClass,
) {
    guarded("nativeStopVpn", || (), move || {
        engine().stop();
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeUpdateConfig(
    mut env: JNIEnv,
    _class: JClass,
    config_json: JString,
) -> jboolean {
    guarded("nativeUpdateConfig", || JNI_FALSE, move || {
        let cfg_str = jstr_to_string(&mut env, config_json);
        match serde_json::from_str::<AndroidConfig>(&cfg_str) {
            Ok(cfg) => {
                let eng = engine();
                eng.apply_config(cfg);
                eng.sync_hotspot_proxy(runtime().handle());
                JNI_TRUE
            }
            Err(e) => {
                log_line(format!("[ANDROID] Geçersiz yapılandırma JSON: {e}"));
                JNI_FALSE
            }
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeOnNetworkChanged(
    _env: JNIEnv,
    _class: JClass,
) {
    guarded("nativeOnNetworkChanged", || (), move || {
        engine().on_network_changed();
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeGetStatusJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeGetStatusJson", || to_jstring(&fallback_env, "{}"), move || {
        let status = engine().status();
        let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeGetCompactStatsJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeGetCompactStatsJson", || to_jstring(&fallback_env, "{}"), move || {
        let stats = engine().compact_stats();
        let json = serde_json::to_string(&stats).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeRunHealthScanJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeRunHealthScanJson", || to_jstring(&fallback_env, "{}"), move || {
        let eng = Arc::clone(engine());
        let result = runtime().block_on(async move { eng.run_health_scan().await });
        let json = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeAuditWifiSecurityJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeAuditWifiSecurityJson", || to_jstring(&fallback_env, "{}"), move || {
        let eng = Arc::clone(engine());
        let result = runtime().block_on(async move { eng.audit_wifi_security().await });
        let json = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeTestUpstreamTunnelJson(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeTestUpstreamTunnelJson", || to_jstring(&fallback_env, "{}"), move || {
        let u = jstr_to_string(&mut env, url);
        let eng = Arc::clone(engine());
        let result = runtime().block_on(async move { eng.test_upstream_tunnel(&u).await });
        let json = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeTestDomainJson(
    mut env: JNIEnv,
    _class: JClass,
    domain: JString,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeTestDomainJson", || to_jstring(&fallback_env, "{}"), move || {
        let d = jstr_to_string(&mut env, domain);
        let eng = Arc::clone(engine());
        let result = runtime().block_on(async move { eng.test_domain(&d).await });
        let json = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeGetDefaultPacksJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeGetDefaultPacksJson", || to_jstring(&fallback_env, "[]"), move || {
        let packs = AndroidEngine::default_packs();
        let json = serde_json::to_string(&packs).unwrap_or_else(|_| "[]".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeClearLogs(
    _env: JNIEnv,
    _class: JClass,
) {
    guarded("nativeClearLogs", || (), move || {
        engine().clear_logs();
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeScanMissingCdnsJson(
    env: JNIEnv,
    _class: JClass,
    window_secs: jint,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeScanMissingCdnsJson", || to_jstring(&fallback_env, "[]"), move || {
        let eng = Arc::clone(engine());
        let secs = window_secs.clamp(10, 120) as u64;
        let result = runtime().block_on(async move { eng.scan_missing_cdns(secs).await });
        let json = serde_json::to_string(&result).unwrap_or_else(|_| "[]".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeGetStrategiesJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeGetStrategiesJson", || to_jstring(&fallback_env, "{}"), move || {
        let map = engine().get_learned_strategies();
        let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".into());
        to_jstring(&env, &json)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeResetStrategy(
    mut env: JNIEnv,
    _class: JClass,
    domain: JString,
) -> jboolean {
    guarded("nativeResetStrategy", || JNI_FALSE, move || {
        let d = jstr_to_string(&mut env, domain);
        if engine().reset_strategy(&d) {
            JNI_TRUE
        } else {
            JNI_FALSE
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeResetAllStrategies(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    guarded("nativeResetAllStrategies", || JNI_FALSE, move || {
        engine().reset_all_strategies();
        JNI_TRUE
    })
}

use sieve_core::virtual_lan::{LanProto, VirtualLanStatus};

fn room_result(env: &JNIEnv, result: Result<VirtualLanStatus, String>) -> jstring {
    let json = match result {
        Ok(status) => serde_json::json!(status),
        Err(message) => serde_json::json!({"error":message}),
    };
    to_jstring(env, &json.to_string())
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeVlanStatus(
    env: JNIEnv, _: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeVlanStatus", || to_jstring(&fallback_env, "{}"), move || {
        room_result(&env, Ok(engine().vlan.status()))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeVlanStartHost(
    mut env: JNIEnv, _: JClass, name: JString, port: jint, udp: jboolean,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeVlanStartHost", || to_jstring(&fallback_env, "{}"), move || {
        let name = jstr_to_string(&mut env, name);
        let proto = if udp == JNI_TRUE { LanProto::Udp } else { LanProto::Tcp };
        room_result(&env, runtime().block_on(engine().vlan.start_host(
            name, u16::try_from(port).unwrap_or_default(), proto, None,
        )))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeVlanJoin(
    mut env: JNIEnv, _: JClass, code: JString,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeVlanJoin", || to_jstring(&fallback_env, "{}"), move || {
        let code = jstr_to_string(&mut env, code);
        room_result(&env, runtime().block_on(engine().vlan.join_room(code.trim(), None)))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeVlanStop(
    env: JNIEnv, _: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeVlanStop", || to_jstring(&fallback_env, "{}"), move || {
        runtime().block_on(engine().vlan.stop());
        room_result(&env, Ok(engine().vlan.status()))
    })
}

// STUN tests general voice transport reachability without a Discord login.
async fn voice_udp_probe() -> Option<()> {
    let ip = *engine().doh.resolve_a("stun.l.google.com", false).await.first()?;
    let sock = sieve_core::net_protect::bind_protected_udp("0.0.0.0:0").await.ok()?;
    sock.connect((ip, 19302)).await.ok()?;
    let mut request = [0u8; 20];
    request[1] = 1;
    request[4..8].copy_from_slice(&0x2112a442u32.to_be_bytes());
    getrandom::getrandom(&mut request[8..]).ok()?;
    sock.send(&request).await.ok()?;
    let mut reply = [0u8; 512];
    let n = sock.recv(&mut reply).await.ok()?;
    (n >= 20 && reply[..2] == [1, 1] && reply[4..20] == request[4..]).then_some(())
}

#[no_mangle]
pub extern "system" fn Java_com_sieve_android_core_SieveNative_nativeRunDiscordDiag(
    env: JNIEnv, _: JClass,
) -> jstring {
    // SAFETY: used only on this thread and only if the body below has unwound.
    let fallback_env = unsafe { env.unsafe_clone() };
    guarded("nativeRunDiscordDiag", || to_jstring(&fallback_env, "{}"), move || {
        let result = runtime().block_on(async {
            let limit = std::time::Duration::from_secs(3);
            let (access, udp) = tokio::join!(
                tokio::time::timeout(limit, sieve_core::diagnostics::run_discord_diagnostics(&engine().doh)),
                tokio::time::timeout(limit, voice_udp_probe()),
            );
            serde_json::json!({"access":access.ok(),"udp":matches!(udp, Ok(Some(())))})
        });
        to_jstring(&env, &result.to_string())
    })
}
