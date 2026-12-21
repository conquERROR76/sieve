use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, RwLock};
use std::time::Duration;

const MAX_LEARNED_STRATEGIES: usize = 2048;

use crate::config::{normalize_host_for_match, BypassMode, IspPreset};
use crate::paths::{atomic_write_string, AppPaths};

/// Verified default strategy ordering (Superonline-proven TLS strategies first, OOB excluded by default).
pub const SAFE_TLS_STRATEGIES: &[&str] = &[
    "tlsrec",
    "tlsrec_mid",
    "tlsrec_hdr",
    "mss_split",
    "tlsrec_delay",
    "tlsrec_multi_delay",
    "tlsrec_pos0",
    "tlsrec_ver",
    "recfrag",
    "multi",
    "tlsrec_2byte",
    "frag",
];

pub const LEGACY_OOB_STRATEGIES: &[&str] = &["oob", "oob2"];

pub const HTTP_STRATEGIES: &[&str] = &["host_split", "host_case", "host_space", "method_split"];

pub fn is_valid_tls_strategy(s: &str, allow_oob: bool) -> bool {
    if SAFE_TLS_STRATEGIES.contains(&s) {
        return true;
    }
    allow_oob && LEGACY_OOB_STRATEGIES.contains(&s)
}

pub fn base_strategy_order(isp: IspPreset, mode: BypassMode, allow_oob: bool) -> Vec<&'static str> {
    let mut order: Vec<&'static str> = match isp {
        IspPreset::Superonline => vec![
            "tlsrec",
            "tlsrec_mid",
            "tlsrec_hdr",
            "mss_split",
            "tlsrec_pos0",
            "tlsrec_ver",
            "recfrag",
            "multi",
            "tlsrec_2byte",
            "frag",
        ],
        IspPreset::TurkTelecom | IspPreset::Millenicom => vec![
            "tlsrec",
            "tlsrec_hdr",
            "mss_split",
            "tlsrec_ver",
            "tlsrec_mid",
            "multi",
            "tlsrec_2byte",
            "recfrag",
            "tlsrec_pos0",
            "frag",
        ],
        IspPreset::TurkNet | IspPreset::Kablonet => vec![
            "tlsrec",
            "tlsrec_mid",
            "tlsrec_pos0",
            "mss_split",
            "tlsrec_hdr",
            "tlsrec_ver",
            "recfrag",
            "multi",
            "tlsrec_2byte",
            "frag",
        ],
        IspPreset::Vodafone => vec![
            "tlsrec_hdr",
            "mss_split",
            "tlsrec",
            "tlsrec_ver",
            "recfrag",
            "multi",
            "tlsrec_mid",
            "tlsrec_pos0",
            "tlsrec_2byte",
            "frag",
        ],
        IspPreset::GsbWifi => vec![
            "tlsrec",
            "tlsrec_delay",
            "mss_split",
            "tlsrec_hdr",
            "tlsrec_multi_delay",
            "tlsrec_pos0",
            "recfrag",
            "tlsrec_2byte",
            "multi",
            "tlsrec_ver",
            "tlsrec_mid",
            "frag",
        ],
        IspPreset::Auto => SAFE_TLS_STRATEGIES.to_vec(),
    };

    if mode == BypassMode::Turbo {
        order.truncate(4);
    }

    if allow_oob && mode.allows_oob() {
        for s in LEGACY_OOB_STRATEGIES {
            order.push(*s);
        }
    }

    order
}

pub struct StrategyStore {
    map: RwLock<HashMap<String, String>>,
    order: Mutex<std::collections::VecDeque<String>>,
    failures: RwLock<HashMap<String, u32>>,
    persist: bool,
    path: PathBuf,
    writer_tx: Option<mpsc::Sender<String>>,
    writer_handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Drop for StrategyStore {
    fn drop(&mut self) {
        self.writer_tx.take();
        if let Some(handle) = self
            .writer_handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }
}

impl StrategyStore {
    pub fn new(persist: bool) -> Self {
        Self::with_path(persist, AppPaths::get().strategies_path())
    }

    pub fn with_path(persist: bool, path: PathBuf) -> Self {
        let (writer_tx, writer_handle) = if persist {
            let (tx, rx) = mpsc::channel::<String>();
            let write_path = path.clone();
            match std::thread::Builder::new()
                .name("sieve-strat-writer".into())
                .spawn(move || {
                    while let Ok(mut latest) = rx.recv() {
                        // Debounce rapid bursts so disk writes are serialized and never race out-of-order
                        let deadline = std::time::Instant::now() + Duration::from_millis(300);
                        loop {
                            let rem = deadline.saturating_duration_since(std::time::Instant::now());
                            if rem.is_zero() {
                                break;
                            }
                            match rx.recv_timeout(rem) {
                                Ok(newer) => latest = newer,
                                Err(mpsc::RecvTimeoutError::Timeout) => break,
                                Err(mpsc::RecvTimeoutError::Disconnected) => {
                                    let _ = atomic_write_string(&write_path, &latest);
                                    return;
                                }
                            }
                        }
                        let _ = atomic_write_string(&write_path, &latest);
                    }
                }) {
                Ok(h) => (Some(tx), Some(h)),
                Err(_) => (None, None),
            }
        } else {
            (None, None)
        };

        let store = Self {
            map: RwLock::new(HashMap::new()),
            order: Mutex::new(std::collections::VecDeque::new()),
            failures: RwLock::new(HashMap::new()),
            persist,
            path,
            writer_tx,
            writer_handle: Mutex::new(writer_handle),
        };
        if persist {
            store.load_from(&store.path);
        }
        store
    }

    pub fn load_from(&self, path: &Path) {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<HashMap<String, String>>(&text) {
                let mut clean = HashMap::new();
                for (k, v) in parsed {
                    let kk = k.trim().to_ascii_lowercase();
                    let vv = v.trim().to_ascii_lowercase();
                    if !kk.is_empty() && !vv.is_empty() {
                        clean.insert(kk, vv);
                    }
                }
                let mut keys: Vec<String> = clean.keys().cloned().collect();
                keys.sort();
                *self.map.write().unwrap_or_else(|e| e.into_inner()) = clean;
                *self.order.lock().unwrap_or_else(|e| e.into_inner()) = keys.into();
            }
        }
    }

    pub fn get_exact(&self, host: &str) -> Option<String> {
        let key = normalize_host_for_match(host)?;
        let guard = self.map.read().unwrap_or_else(|e| e.into_inner());
        guard.get(&key).cloned()
    }

    /// Looks up exact host, then `www.<host>` / bare `<host>`, then parent domains (and `www.<parent>`).
    /// Returns `(strategy, inherited)`.
    pub fn get_with_inheritance(&self, host: &str) -> Option<(String, bool)> {
        self.get_with_inheritance_key(host)
            .map(|(strat, _key, inherited)| (strat, inherited))
    }

    /// Returns `(strategy, matched_key, inherited)` so circuit breakers can evict inherited parent entries.
    pub fn get_with_inheritance_key(&self, host: &str) -> Option<(String, String, bool)> {
        let key = normalize_host_for_match(host)?;
        let guard = self.map.read().unwrap_or_else(|e| e.into_inner());

        if let Some(val) = guard.get(&key) {
            return Some((val.clone(), key, false));
        }
        if let Some(bare) = key.strip_prefix("www.") {
            if let Some(val) = guard.get(bare) {
                return Some((val.clone(), bare.to_string(), true));
            }
        } else {
            let www = format!("www.{}", key);
            if let Some(val) = guard.get(&www) {
                return Some((val.clone(), www, true));
            }
        }

        let mut cur = key.as_str();
        while let Some(dot) = cur.find('.') {
            cur = &cur[dot + 1..];
            if !cur.contains('.') {
                break;
            }
            if let Some(val) = guard.get(cur) {
                return Some((val.clone(), cur.to_string(), true));
            }
            if !cur.starts_with("www.") {
                let www = format!("www.{}", cur);
                if let Some(val) = guard.get(&www) {
                    return Some((val.clone(), www, true));
                }
            }
        }
        None
    }

    pub fn set(&self, host: &str, strategy: &str) {
        let Some(key) = normalize_host_for_match(host) else {
            return;
        };
        let val = strategy.trim().to_ascii_lowercase();
        if val.is_empty() {
            return;
        }

        let guard_res = {
            let mut guard = self.map.write().unwrap_or_else(|e| e.into_inner());
            if guard.get(&key).map(|v| v == &val).unwrap_or(false) {
                return;
            }
            let mut order = self.order.lock().unwrap_or_else(|e| e.into_inner());
            if !guard.contains_key(&key) {
                while guard.len() >= MAX_LEARNED_STRATEGIES {
                    if let Some(oldest) = order.pop_front() {
                        guard.remove(&oldest);
                    } else {
                        break;
                    }
                }
                order.push_back(key.clone());
            }
            guard.insert(key, val);
            if self.persist {
                serde_json::to_string_pretty(&*guard).ok()
            } else {
                None
            }
        };

        if let Some(json) = guard_res {
            self.enqueue_save(json);
        }
    }

    pub fn remove(&self, host: &str) -> bool {
        let Some(key) = normalize_host_for_match(host) else {
            return false;
        };
        let (removed, serialized) = {
            let mut guard = self.map.write().unwrap_or_else(|e| e.into_inner());
            let mut order = self.order.lock().unwrap_or_else(|e| e.into_inner());
            let mut r = guard.remove(&key).is_some();
            let alt = if let Some(bare) = key.strip_prefix("www.") {
                r |= guard.remove(bare).is_some();
                bare.to_string()
            } else {
                let w = format!("www.{}", key);
                r |= guard.remove(&w).is_some();
                w
            };
            if r {
                order.retain(|k| k != &key && k != &alt);
            }
            let s = if r && self.persist {
                serde_json::to_string_pretty(&*guard).ok()
            } else {
                None
            };
            (r, s)
        };
        if let Some(json) = serialized {
            self.enqueue_save(json);
        }
        removed
    }

    pub fn clear(&self) {
        {
            let mut guard = self.map.write().unwrap_or_else(|e| e.into_inner());
            guard.clear();
        }
        self.order.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.failures.write().unwrap_or_else(|e| e.into_inner()).clear();
        if self.persist {
            self.enqueue_save("{}".to_string());
        }
    }

    /// Auto-decay circuit breaker: resets consecutive failures after a successful bypass.
    pub fn record_success(&self, host: &str) {
        if let Some(key) = normalize_host_for_match(host) {
            self.failures.write().unwrap_or_else(|e| e.into_inner()).remove(&key);
        }
    }

    /// Increments failure count for `host`. After 2 consecutive failures on a learned strategy,
    /// evicts the stale entry and returns `true` so Sieve immediately re-learns a working strategy!
    pub fn record_strategy_failure(&self, host: &str) -> bool {
        let Some(key) = normalize_host_for_match(host) else {
            return false;
        };
        let should_evict = {
            let mut guard = self.failures.write().unwrap_or_else(|e| e.into_inner());
            if guard.len() > MAX_LEARNED_STRATEGIES {
                guard.clear();
            }
            let count = guard.entry(key.clone()).or_insert(0);
            *count += 1;
            if *count >= 2 {
                *count = 0;
                true
            } else {
                false
            }
        };
        if should_evict {
            self.remove(&key)
        } else {
            false
        }
    }

    fn enqueue_save(&self, json: String) {
        if let Some(tx) = &self.writer_tx {
            let _ = tx.send(json);
        } else {
            let _ = atomic_write_string(&self.path, &json);
        }
    }

    pub fn snapshot(&self) -> HashMap<String, String> {
        self.map.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn build_candidates(
        &self,
        host: &str,
        isp: IspPreset,
        mode: BypassMode,
        allow_oob: bool,
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some((learned, _inherited)) = self.get_with_inheritance(host) {
            if is_valid_tls_strategy(&learned, allow_oob && mode.allows_oob()) {
                out.push(learned);
            }
        }
        for s in base_strategy_order(isp, mode, allow_oob) {
            if !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherits_parent_and_www_domain_strategy() {
        let store = StrategyStore::new(false);
        store.set("gofile.io", "tlsrec_mid");
        assert_eq!(
            store.get_with_inheritance("store43.gofile.io"),
            Some(("tlsrec_mid".into(), true))
        );
        store.set("www.mediafire.com", "mss_split");
        assert_eq!(
            store.get_with_inheritance("mediafire.com"),
            Some(("mss_split".into(), true))
        );
    }

    #[test]
    fn oob_is_excluded_by_default_and_for_hotspot() {
        let store = StrategyStore::new(false);
        let c_default = store.build_candidates("discord.com", IspPreset::Superonline, BypassMode::Balanced, false);
        assert!(!c_default.contains(&"oob".into()));
        assert!(!c_default.contains(&"oob2".into()));
        assert_eq!(c_default[0], "tlsrec");
        assert!(c_default.contains(&"mss_split".into()));

        let c_strong_hotspot = store.build_candidates("discord.com", IspPreset::Superonline, BypassMode::Strong, false);
        assert!(!c_strong_hotspot.contains(&"oob".into()));

        let c_strong_local = store.build_candidates("discord.com", IspPreset::Superonline, BypassMode::Strong, true);
        assert!(c_strong_local.contains(&"oob".into()));

        let c_gsb_local = store.build_candidates("discord.com", IspPreset::GsbWifi, BypassMode::Balanced, true);
        assert_eq!(c_gsb_local[0], "tlsrec");
        assert_eq!(c_gsb_local[1], "tlsrec_delay");
        assert!(c_gsb_local.contains(&"tlsrec_multi_delay".into()));
        assert!(!c_gsb_local.contains(&"oob".into()));
        assert!(!c_gsb_local.contains(&"oob2".into()));

        let c_gsb_hotspot = store.build_candidates("discord.com", IspPreset::GsbWifi, BypassMode::Balanced, false);
        assert!(!c_gsb_hotspot.contains(&"oob".into()));
    }

    #[test]
    fn circuit_breaker_evicts_after_two_consecutive_failures() {
        let store = StrategyStore::new(false);
        store.set("example.com", "tlsrec_mid");
        assert!(!store.record_strategy_failure("example.com"));
        assert_eq!(store.get_exact("example.com"), Some("tlsrec_mid".into()));
        // Success resets counter
        store.record_success("example.com");
        assert!(!store.record_strategy_failure("example.com"));
        assert_eq!(store.get_exact("example.com"), Some("tlsrec_mid".into()));
        // Second consecutive failure evicts stale strategy
        assert!(store.record_strategy_failure("example.com"));
        assert_eq!(store.get_exact("example.com"), None);
    }

    #[test]
    fn fifo_eviction_and_inheritance_key_work() {
        let store = StrategyStore::new(false);
        for i in 0..(MAX_LEARNED_STRATEGIES + 5) {
            store.set(&format!("h{i}.example.net"), "tlsrec");
        }
        assert_eq!(store.get_exact("h0.example.net"), None);
        assert_eq!(
            store.get_exact(&format!("h{}.example.net", MAX_LEARNED_STRATEGIES + 4)),
            Some("tlsrec".into())
        );
        store.set("parent.example.org", "tlsrec_mid");
        assert_eq!(
            store.get_with_inheritance_key("cdn.parent.example.org"),
            Some(("tlsrec_mid".into(), "parent.example.org".into(), true))
        );
    }
}
