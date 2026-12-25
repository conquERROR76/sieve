//! Independent of the small UI history. Only fixed event codes and counters cross JNI.
use chrono::Local;
use sieve_core::log_bus::LogBus;
use std::sync::{Mutex, OnceLock};
use tokio::sync::broadcast::error::RecvError;

#[derive(Default)]
struct Batch {
    text: String,
    skipped: u64,
}
static BATCH: OnceLock<Mutex<Batch>> = OnceLock::new();

fn push(message: &str) {
    let Some(queue) = BATCH.get() else { return };
    let mut batch = queue.lock().unwrap_or_else(|e| e.into_inner());
    if batch.text.len() >= 1024 * 1024 {
        batch.skipped += 1;
        return;
    }
    batch.text.push_str(&format!(
        "[{}] {message}\n",
        Local::now().format("%F %T%.3f")
    ));
}

pub fn enable() {
    if BATCH.set(Mutex::default()).is_err() {
        return;
    }
    let mut rx = LogBus::global().subscribe();
    super::runtime().spawn(async move {
        loop {
            match rx.recv().await {
                Ok(entry) => {
                    let lower = entry.line.to_ascii_lowercase();
                    let kinds: Vec<_> = [
                        "timeout", "error", "fail", "block", "start", "stop", "dns", "tls", "http",
                        "proxy", "tunnel", "android", "vpn", "quic", "tcp", "udp", "wifi",
                    ]
                    .into_iter()
                    .filter(|k| lower.contains(k))
                    .collect();
                    push(&format!("[RUST] #{} {}", entry.seq, kinds.join(",")));
                }
                Err(RecvError::Lagged(count)) => push(&format!("[LOG] missed={count}")),
                Err(RecvError::Closed) => break,
            }
        }
    });
}

pub fn traffic(seq: u64, action: &str, strategy: &str, latency_ms: u64) {
    if BATCH.get().is_none() {
        return;
    }
    let action = match action {
        "direct" | "bank_safe" | "bypass" | "adblock" | "fail" | "shield_http" | "tunnel"
        | "dns" | "block" => action,
        _ => "other",
    };
    let strategy = match strategy {
        "tlsrec" | "tlsrec_mid" | "tlsrec_hdr" | "tlsrec_pos0" | "tlsrec_ver" | "recfrag"
        | "multi" | "tlsrec_2byte" | "frag" | "fallback" | "direkt" | "doh_direct" | "oob"
        | "oob2" | "byo_tunnel" | "tunnel_err" | "byo_fallback" | "byo_ip_tcp" | "byo_http"
        | "byo_http_ip" | "byo_tcp" | "reklam-engel" => strategy,
        _ => "other",
    };
    push(&format!("[TRAFFIC] #{seq} action={action} domain=[{action}] strategy={strategy} latency={latency_ms}ms"));
}

pub fn drain() -> String {
    let Some(queue) = BATCH.get() else {
        return String::new();
    };
    let mut batch = std::mem::take(&mut *queue.lock().unwrap_or_else(|e| e.into_inner()));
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
        BATCH.get_or_init(Mutex::default);
        for i in 0..150 {
            traffic(i, "bypass", "sensitive.example", 42);
        }
        traffic(150, "secret", "tlsrec", 20);
        let batch = drain();
        assert_eq!(batch.lines().count(), 151);
        assert!(!batch.contains("sensitive") && !batch.contains("secret"));
        assert!(batch.contains("strategy=tlsrec"));
        assert!(drain().is_empty());
    }
}
