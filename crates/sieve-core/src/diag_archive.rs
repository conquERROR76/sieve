use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::SieveConfig;
use crate::log_bus::LogBus;
use crate::paths::{atomic_write_string, AppPaths};

const MAX_MARKED_EVENTS: usize = 250;
/// Longest note kept per marker, in characters.
const MAX_NOTE_CHARS: usize = 2_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagMarker {
    pub ts_unix: u64,
    pub tag: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagArchiveReport {
    pub path: String,
    pub filename: String,
    pub marker_count: usize,
    pub log_lines: usize,
    pub bytes: usize,
}

struct DiagArchiveState {
    markers: VecDeque<DiagMarker>,
}

fn state() -> &'static Mutex<DiagArchiveState> {
    static STATE: OnceLock<Mutex<DiagArchiveState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(DiagArchiveState {
            markers: VecDeque::with_capacity(MAX_MARKED_EVENTS),
        })
    })
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Sanitizes arbitrary log/diagnostic text so hostnames, URLs, credentials, and private IPs
/// are masked before writing to shareable diagnostic archives.
pub fn sanitize_diagnostic_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut mask_next = false;
    for token in line.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        // "password: x", "token = x", "Authorization: Bearer x"
        if mask_next {
            if matches!(token, ":" | "=" | "->") {
                out.push_str(token);
                continue;
            }
            if token.eq_ignore_ascii_case("bearer") || token.eq_ignore_ascii_case("basic") {
                out.push_str(token);
                continue;
            }
            mask_next = false;
            out.push_str("[redacted-cred]");
            continue;
        }
        if let Some((key, value)) = credential_key(token) {
            out.push_str(key);
            if value.is_empty() {
                mask_next = true;
            } else {
                out.push_str("[redacted-cred]");
            }
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower.contains("://") {
            if let Some((scheme, _)) = token.split_once("://") {
                out.push_str(scheme);
                out.push_str("://[redacted]");
            } else {
                out.push_str("[redacted-url]");
            }
            continue;
        }
        if lower.contains('@') && !lower.starts_with('[') {
            out.push_str("[redacted-cred]");
            continue;
        }
        // Mask IPv4 addresses while keeping loopback/status words readable
        if is_ipv4_like(token) {
            if token.starts_with("127.") || token.starts_with("10.10.0.") {
                out.push_str(token);
            } else {
                out.push_str("[ip]");
            }
            continue;
        }
        if is_ipv6_like(token) {
            out.push_str("[ip]");
            continue;
        }
        // Mask domain-like tokens (e.g., foo.bar.com) while preserving strategy names & numbers
        if is_domain_like(token) {
            out.push_str("[domain]");
            continue;
        }
        out.push_str(token);
    }
    out
}

/// Splits `password=x` / `token:` style tokens into the visible key and its secret value.
fn credential_key(tok: &str) -> Option<(&str, &str)> {
    let cut = tok.find([':', '='])?;
    let name = tok[..cut]
        .trim_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_ascii_lowercase();
    let secret = matches!(
        name.as_str(),
        "password" | "passwd" | "pass" | "pwd" | "token" | "secret" | "uuid" | "authorization"
            | "api_key" | "apikey" | "key" | "parola" | "şifre" | "sifre"
    ) || name.ends_with("_token")
        || name.ends_with("_secret")
        || name.ends_with("_password");
    secret.then(|| tok.split_at(cut + 1))
}

fn is_ipv6_like(tok: &str) -> bool {
    let trimmed = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != ':');
    let host = trimmed
        .split_once(']')
        .map(|(h, _)| h)
        .unwrap_or(trimmed)
        .split(['%', '/'])
        .next()
        .unwrap_or("");
    let host = host.trim_end_matches(':');
    match host.parse::<std::net::Ipv6Addr>() {
        Ok(ip) => !ip.is_loopback() && !ip.is_unspecified(),
        // "2001:db8::" loses its zeros to the trim above
        Err(_) => format!("{host}::")
            .parse::<std::net::Ipv6Addr>()
            .is_ok_and(|_| trimmed.ends_with("::")),
    }
}

fn is_ipv4_like(tok: &str) -> bool {
    let trimmed = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != ':');
    let host = trimmed.split(':').next().unwrap_or("");
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
}

fn is_domain_like(tok: &str) -> bool {
    let trimmed = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-');
    // Drop ":443", "/path" and a trailing dot
    let trimmed = trimmed
        .split([':', '/'])
        .next()
        .unwrap_or("")
        .trim_end_matches('.');
    if !trimmed.contains('.') || trimmed.len() < 4 {
        return false;
    }
    // Keep version strings like 1.1.0 or decimal numbers like 12.4ms
    if trimmed.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let tld = parts.last().copied().unwrap_or("");
    tld.len() >= 2
        && tld.len() <= 12
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && !matches!(
            tld.to_ascii_lowercase().as_str(),
            "exe" | "txt" | "json" | "log" | "pac" | "rs" | "kt" | "ms" | "mb" | "kb"
        )
}

pub fn record_event(tag: &str, detail: &str) {
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    if g.markers.len() >= MAX_MARKED_EVENTS {
        g.markers.pop_front();
    }
    g.markers.push_back(DiagMarker {
        ts_unix: now_unix(),
        tag: tag.to_string(),
        note: sanitize_diagnostic_line(
            &detail.chars().take(MAX_NOTE_CHARS).collect::<String>(),
        ),
    });
}

pub fn mark_issue(note: &str) -> DiagMarker {
    let clean = if note.trim().is_empty() {
        "User marked issue".to_string()
    } else {
        // The cut happens on characters, so a multi-byte letter is never split.
        let short: String = note.trim().chars().take(MAX_NOTE_CHARS).collect();
        sanitize_diagnostic_line(&short)
    };
    let marker = DiagMarker {
        ts_unix: now_unix(),
        tag: "USER_ISSUE_MARKER".to_string(),
        note: clean,
    };
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    if g.markers.len() >= MAX_MARKED_EVENTS {
        g.markers.pop_front();
    }
    g.markers.push_back(marker.clone());
    marker
}

pub fn list_markers() -> Vec<DiagMarker> {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    g.markers.iter().cloned().collect()
}

pub fn build_masked_report_text(cfg: &SieveConfig, extra_header: &str) -> String {
    let ts = now_unix();
    let markers = list_markers();
    let raw_logs = LogBus::global().snapshot_since(0);

    let mut out = String::with_capacity(8192);
    out.push_str("========== SIEVE PRIVACY-SAFE DIAGNOSTIC ARCHIVE ==========\n");
    out.push_str(&format!(
        "version={} build={} os={} arch={} unix_ts={}\n",
        env!("CARGO_PKG_VERSION"),
        crate::BUILD.trim(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        ts
    ));
    if !extra_header.trim().is_empty() {
        out.push_str(extra_header.trim());
        out.push('\n');
    }
    out.push_str(&format!(
        "cfg: isp={:?} bypass={:?} op={:?} doh={:?} dot={} adblock={} crisis={} eduroam_game={} quic_strip={} ipv6={} relay={} hotspot={}\n",
        cfg.isp_preset,
        cfg.bypass_mode,
        cfg.operation_mode,
        cfg.doh_provider,
        cfg.enable_dot_fallback,
        cfg.ad_block_enabled,
        cfg.social_media_crisis_mode,
        cfg.eduroam_gaming_mode,
        cfg.strip_quic_https_records,
        cfg.enable_ipv6_dns,
        cfg.fallback_relay.as_ref().map(|r| r.enabled).unwrap_or(false),
        cfg.hotspot_sharing.enabled,
    ));
    out.push_str("\n--- ISSUE MARKERS & EVENTS ---\n");
    if markers.is_empty() {
        out.push_str("(no markers recorded)\n");
    } else {
        for m in &markers {
            out.push_str(&format!("[{}] [{}] {}\n", m.ts_unix, m.tag, m.note));
        }
    }
    out.push_str("\n--- SANITIZED ENGINE LOGS ---\n");
    for entry in raw_logs.iter().rev().take(300).rev() {
        out.push_str(&format!(
            "[#{}] {}\n",
            entry.seq,
            sanitize_diagnostic_line(&entry.line)
        ));
    }
    out.push_str("========== END DIAGNOSTIC ARCHIVE ==========\n");
    out
}

pub fn export_archive_file(cfg: &SieveConfig, extra_header: &str) -> Result<DiagArchiveReport, String> {
    let dir: PathBuf = AppPaths::get()
        .log_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&dir).map_err(|e| format!("Log klasörü oluşturulamadı: {}", e))?;
    let ts = now_unix();
    let filename = format!("sieve-diag-{}.txt", ts);
    let path = dir.join(&filename);
    let content = build_masked_report_text(cfg, extra_header);
    let bytes = content.len();
    atomic_write_string(&path, &content).map_err(|e| format!("Tanı arşivi yazılamadı: {}", e))?;

    let markers = list_markers().len();
    let raw_logs = LogBus::global().snapshot_since(0);
    Ok(DiagArchiveReport {
        path: path.to_string_lossy().to_string(),
        filename,
        marker_count: markers,
        log_lines: raw_logs.len().min(300),
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_domains_ips_and_urls() {
        let s = sanitize_diagnostic_line(
            "TLS discord.com -> [tlsrec] ip 162.159.135.232 relay vless://secret@host.example.com:443",
        );
        assert!(!s.contains("discord.com"));
        assert!(!s.contains("162.159.135.232"));
        assert!(!s.contains("secret"));
        assert!(s.contains("[domain]"));
        assert!(s.contains("[ip]"));
        assert!(s.contains("vless://[redacted]"));
    }

    #[test]
    fn masks_ports_ipv6_and_spaced_credentials() {
        let s = sanitize_diagnostic_line(
            "example.com:443 mail.example.org. 2001:db8::7 [2606:4700::1]:443 password: hunter2 \
             token=abc Authorization: Bearer zzz ver 1.1.0 at 12:30:45 [::1]:53 took 12.4ms",
        );
        for leak in ["example", "db8", "2606", "hunter2", "abc", "zzz"] {
            assert!(!s.contains(leak), "{leak} in {s}");
        }
        for kept in ["1.1.0", "12:30:45", "[::1]:53", "12.4ms"] {
            assert!(s.contains(kept), "{kept} missing in {s}");
        }
    }

    #[test]
    fn long_notes_are_cut_on_character_boundaries() {
        let m = mark_issue(&"ğ".repeat(100_000));
        assert_eq!(m.note.chars().count(), MAX_NOTE_CHARS);
    }
}
