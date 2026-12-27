//! Privacy-first structured diagnostic event stream for Android.
//! Independent of the small UI history. Only fixed event codes, strategy names,
//! and numeric counters ever cross JNI — zero domains, URLs, IPs, or SSIDs.
use chrono::Local;
use sieve_core::log_bus::LogBus;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tokio::sync::broadcast::error::RecvError;

#[derive(Default)]
struct Batch {
    text: String,
    skipped: u64,
    action_counts: BTreeMap<&'static str, u64>,
    strategy_counts: BTreeMap<&'static str, u64>,
}

static BATCH: OnceLock<Mutex<Batch>> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);
static SUBSCRIBED: AtomicBool = AtomicBool::new(false);

fn batch_lock() -> &'static Mutex<Batch> {
    BATCH.get_or_init(Mutex::default)
}

fn push(message: &str) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let mut batch = batch_lock().lock().unwrap_or_else(|e| e.into_inner());
    if batch.text.len() >= 1024 * 1024 {
        batch.skipped += 1;
        return;
    }
    batch.text.push_str(&format!(
        "[{}] {message}\n",
        Local::now().format("%F %T%.3f")
    ));
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::SeqCst);
    if !on {
        if let Some(queue) = BATCH.get() {
            let mut batch = queue.lock().unwrap_or_else(|e| e.into_inner());
            *batch = Batch::default();
        }
        return;
    }
    let _ = batch_lock();
    if SUBSCRIBED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let mut rx = LogBus::global().subscribe();
        super::runtime().spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(entry) => {
                        if !ENABLED.load(Ordering::Relaxed) {
                            continue;
                        }
                        let lower = entry.line.to_ascii_lowercase();
                        let kinds: Vec<_> = [
                            "timeout", "error", "fail", "reset", "eof", "refused", "poison",
                            "hijack", "mitm", "block", "fallback", "learned", "cache", "start",
                            "stop", "rebuild", "change", "dns", "doh", "dot", "tls", "http", "sni",
                            "proxy", "tunnel", "vless", "android", "vpn", "tun", "quic", "tcp",
                            "udp", "wifi", "hotspot", "ipv4", "ipv6", "adblock", "shield", "kyk",
                            "eduroam", "bank", "strategy", "direct",
                        ]
                        .into_iter()
                        .filter(|k| lower.contains(k))
                        .collect();
                        if !kinds.is_empty() {
                            push(&format!("[RUST] #{} {}", entry.seq, kinds.join(",")));
                        }
                    }
                    Err(RecvError::Lagged(count)) => {
                        if ENABLED.load(Ordering::Relaxed) {
                            push(&format!("[LOG] missed={count}"));
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
        });
    }
}

pub fn enable() {
    set_enabled(true);
}

fn canonical_action(action: &str) -> &'static str {
    match action {
        "direct" => "direct",
        "bank_safe" => "bank_safe",
        "bypass" => "bypass",
        "adblock" => "adblock",
        "fail" => "fail",
        "shield_http" => "shield_http",
        "tunnel" => "tunnel",
        "dns" => "dns",
        "block" => "block",
        "quic_block" => "quic_block",
        _ => "other",
    }
}

fn canonical_strategy(strategy: &str) -> &'static str {
    match strategy {
        "tlsrec" => "tlsrec",
        "tlsrec_mid" => "tlsrec_mid",
        "tlsrec_hdr" => "tlsrec_hdr",
        "tlsrec_pos0" => "tlsrec_pos0",
        "tlsrec_ver" => "tlsrec_ver",
        "recfrag" => "recfrag",
        "multi" => "multi",
        "tlsrec_2byte" => "tlsrec_2byte",
        "frag" => "frag",
        "fallback" => "fallback",
        "tcp_unreach" => "tcp_unreach",
        "tcp_timeout" => "tcp_timeout",
        "dns_local_fb" => "dns_local_fb",
        "udp_tunnel" => "udp_tunnel",
        "eduroam_game" => "eduroam_game",
        "gov_direct" => "gov_direct",
        "direct_v4_fb" => "direct_v4_fb",
        "direkt" => "direkt",
        "doh_direct" => "doh_direct",
        "doh_timeout_fallback" => "doh_timeout_fallback",
        "oob" => "oob",
        "oob2" => "oob2",
        "byo_tunnel" => "byo_tunnel",
        "tunnel_err" => "tunnel_err",
        "byo_fallback" => "byo_fallback",
        "byo_ip_tcp" => "byo_ip_tcp",
        "byo_http" => "byo_http",
        "byo_http_ip" => "byo_http_ip",
        "byo_tcp" => "byo_tcp",
        "reklam-engel" => "reklam-engel",
        "quic_block" => "quic_block",
        "shield_http" => "shield_http",
        "http_split" => "http_split",
        "http_case" => "http_case",
        "http_space" => "http_space",
        "http_crlf" => "http_crlf",
        _ => "other",
    }
}

pub fn traffic(seq: u64, action: &str, strategy: &str, latency_ms: u64) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let action = canonical_action(action);
    let strategy = canonical_strategy(strategy);
    let mut batch = batch_lock().lock().unwrap_or_else(|e| e.into_inner());
    *batch.action_counts.entry(action).or_insert(0) += 1;
    *batch.strategy_counts.entry(strategy).or_insert(0) += 1;
    if batch.text.len() >= 1024 * 1024 {
        batch.skipped += 1;
        return;
    }
    batch.text.push_str(&format!(
        "[{}] [TRAFFIC] #{seq} action={action} domain=[{action}] strategy={strategy} latency={latency_ms}ms\n",
        Local::now().format("%F %T%.3f")
    ));
}

pub fn drain() -> String {
    let Some(queue) = BATCH.get() else {
        return String::new();
    };
    let mut batch = std::mem::take(&mut *queue.lock().unwrap_or_else(|e| e.into_inner()));
    if !batch.action_counts.is_empty() {
        let actions = batch
            .action_counts
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        let strats = batch
            .strategy_counts
            .iter()
            .map(|(k, v)| format!("{k}:{v}"))
            .collect::<Vec<_>>()
            .join(",");
        batch.text.push_str(&format!(
            "[{}] [TRAFFIC_SUMMARY] {actions} strategies={strats}\n",
            Local::now().format("%F %T%.3f")
        ));
    }
    if batch.skipped > 0 {
        batch.text.push_str(&format!(
            "[{}] [LOG] missed={}\n",
            Local::now().format("%F %T%.3f"),
            batch.skipped
        ));
    }
    batch.text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_fields_are_never_serialized() {
        ENABLED.store(true, Ordering::SeqCst);
        let _ = batch_lock();
        let _ = drain();
        for i in 0..150 {
            traffic(i, "bypass", "sensitive.example", 42);
        }
        traffic(150, "secret", "tlsrec", 20);
        let batch = drain();
        // 151 traffic lines + 1 TRAFFIC_SUMMARY line
        assert_eq!(batch.lines().count(), 152);
        assert!(!batch.contains("sensitive") && !batch.contains("secret"));
        assert!(batch.contains("strategy=tlsrec"));
        assert!(batch.contains("[TRAFFIC_SUMMARY]"));
        assert!(drain().is_empty());

        set_enabled(false);
        traffic(151, "bypass", "tlsrec", 10);
        assert!(drain().is_empty());
    }
}
