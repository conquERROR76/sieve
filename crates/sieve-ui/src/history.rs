use serde::{Deserialize, Serialize};
use sieve_core::paths::{atomic_write_string, is_reparse_point};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 120;
const MAX_QUALITY_ENTRIES: usize = 80;
const MAX_FILE_BYTES: u64 = 64 * 1024;
const FORMAT_VERSION: u32 = 1;
const QUALITY_INTERVAL: Duration = Duration::from_secs(60);
static NEXT_QUALITY_CHECK: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Entry {
    Speed {
        timestamp_ms: u64,
        direct_mbps: Option<f64>,
        sieve_mbps: Option<f64>,
    },
    Dns {
        timestamp_ms: u64,
        latency_ms: u64,
    },
    Quality {
        timestamp_ms: u64,
        cumulative_avg_latency_ms: u64,
        total_bypassed: u64,
    },
}

impl Entry {
    fn timestamp_ms(&self) -> u64 {
        match self {
            Self::Speed { timestamp_ms, .. }
            | Self::Dns { timestamp_ms, .. }
            | Self::Quality { timestamp_ms, .. } => *timestamp_ms,
        }
    }

    fn quality(&self) -> Option<(u64, u64)> {
        match self {
            Self::Quality {
                cumulative_avg_latency_ms,
                total_bypassed,
                ..
            } => Some((*cumulative_avg_latency_ms, *total_bypassed)),
            _ => None,
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::Speed {
                direct_mbps,
                sieve_mbps,
                ..
            } => {
                (direct_mbps.is_some() || sieve_mbps.is_some())
                    && direct_mbps.is_none_or(valid_speed)
                    && sieve_mbps.is_none_or(valid_speed)
            }
            Self::Quality {
                cumulative_avg_latency_ms,
                total_bypassed,
                ..
            } => *cumulative_avg_latency_ms > 0 && *total_bypassed > 0,
            Self::Dns { .. } => true,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct History {
    version: u32,
    entries: Vec<Entry>,
}

impl History {
    fn read(path: &Path) -> Result<Self, String> {
        checked_parent(path)?;
        let file = match File::open(path) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return Ok(Self {
                    version: FORMAT_VERSION,
                    entries: Vec::new(),
                });
            }
            Err(err) => return Err(format!("Geçmiş okunamadı. {err}")),
        };
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|err| format!("Geçmiş okunamadı. {err}"))?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err("Geçmiş dosyası boyut sınırını aşıyor.".into());
        }
        let history: Self =
            serde_json::from_slice(&bytes).map_err(|_| "Geçmiş dosyası geçerli biçimde değil.")?;
        if history.version != FORMAT_VERSION {
            return Err("Geçmiş dosyası sürümü desteklenmiyor.".into());
        }
        if history.entries.len() > MAX_ENTRIES || !history.entries.iter().all(Entry::is_valid) {
            return Err("Geçmiş dosyasında geçersiz kayıt var.".into());
        }
        Ok(history)
    }

    fn push(&mut self, entry: Entry) -> bool {
        if let Some(quality) = entry.quality() {
            let last_quality = self.entries.iter().rev().find_map(Entry::quality);
            if last_quality == Some(quality) {
                return false;
            }

            // Keep routine polling from displacing every manually measured speed or DNS result.
            let mut quality_entries = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.quality().is_some());
            if let Some((oldest, _)) = quality_entries.next() {
                if quality_entries.count() >= MAX_QUALITY_ENTRIES - 1 {
                    self.entries.remove(oldest);
                }
            }
        }
        self.entries.push(entry);
        if self.entries.len() > MAX_ENTRIES {
            self.entries.remove(0);
        }
        true
    }
}

fn history_path() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("Sieve").join("connection-history.json"))
        .ok_or_else(|| "Kullanıcının yerel veri klasörü bulunamadı.".into())
}

fn timestamp_ms() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .map_err(|_| "Sistem tarihi geçerli değil.".into())
}

fn error_writing(err: std::io::Error) -> String {
    format!("Geçmiş yazılamadı. {err}")
}

fn checked_parent(path: &Path) -> Result<&Path, String> {
    let parent = path.parent().ok_or("Geçmiş klasörü bulunamadı.")?;
    if is_reparse_point(parent) || is_reparse_point(path) {
        return Err("Geçmiş yolu yönlendirilmiş bir dosya veya klasör içeriyor.".into());
    }
    Ok(parent)
}

fn lock_file(path: &Path) -> Result<File, String> {
    let parent = checked_parent(path)?;
    let lock_path = path.with_extension("lock");
    if is_reparse_point(&lock_path) {
        return Err("Geçmiş yolu yönlendirilmiş bir dosya veya klasör içeriyor.".into());
    }
    fs::create_dir_all(parent).map_err(error_writing)?;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(error_writing)
}

fn append(path: &Path, entry: Entry) -> Result<(), String> {
    let lock = lock_file(path)?;
    lock.lock().map_err(error_writing)?;

    let mut history = History::read(path)?;
    if history.push(entry) {
        let json = serde_json::to_string(&history).map_err(|_| "Geçmiş kayıtları işlenemedi.")?;
        atomic_write_string(path, &json).map_err(error_writing)?;
    }
    Ok(())
}

fn valid_speed(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

pub fn record_speed(direct: Option<f64>, sieve: Option<f64>) -> Result<(), String> {
    let direct_mbps = direct.filter(|value| valid_speed(*value));
    let sieve_mbps = sieve.filter(|value| valid_speed(*value));
    if direct_mbps.is_none() && sieve_mbps.is_none() {
        return Ok(());
    }
    append(
        &history_path()?,
        Entry::Speed {
            timestamp_ms: timestamp_ms()?,
            direct_mbps,
            sieve_mbps,
        },
    )
}

pub fn record_dns(latency_ms: u64) -> Result<(), String> {
    append(
        &history_path()?,
        Entry::Dns {
            timestamp_ms: timestamp_ms()?,
            latency_ms,
        },
    )
}

pub fn record_quality(latency_ms: u64, total_bypassed: u64) -> Result<(), String> {
    if latency_ms == 0 || total_bypassed == 0 {
        return Ok(());
    }
    {
        let now = Instant::now();
        let mut next_check = NEXT_QUALITY_CHECK
            .lock()
            .map_err(|_| "Geçmiş örnekleme durumu okunamadı.")?;
        if next_check.is_some_and(|next| now < next) {
            return Ok(());
        }
        *next_check = Some(now + QUALITY_INTERVAL);
    }
    append(
        &history_path()?,
        Entry::Quality {
            timestamp_ms: timestamp_ms()?,
            cumulative_avg_latency_ms: latency_ms,
            total_bypassed,
        },
    )
}

fn list_from(path: &Path) -> Result<serde_json::Value, String> {
    checked_parent(path)?;
    if !path
        .try_exists()
        .map_err(|err| format!("Geçmiş okunamadı. {err}"))?
    {
        return Ok(serde_json::json!({"entries": []}));
    }
    // A read handle can prevent MoveFileExW from replacing the destination on Windows.
    let lock = lock_file(path)?;
    lock.lock_shared()
        .map_err(|err| format!("Geçmiş okunamadı. {err}"))?;
    let mut history = History::read(path)?;
    history.entries.sort_by_key(Entry::timestamp_ms);
    Ok(serde_json::json!({"entries": history.entries}))
}

pub fn list() -> Result<serde_json::Value, String> {
    list_from(&history_path()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn test_path() -> PathBuf {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sieve-ui-history-{}-{}-{}",
            std::process::id(),
            timestamp_ms().unwrap(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        dir.join("history.json")
    }

    fn dns(timestamp_ms: u64, latency_ms: u64) -> Entry {
        Entry::Dns {
            timestamp_ms,
            latency_ms,
        }
    }

    fn quality(timestamp_ms: u64, cumulative_avg_latency_ms: u64, total_bypassed: u64) -> Entry {
        Entry::Quality {
            timestamp_ms,
            cumulative_avg_latency_ms,
            total_bypassed,
        }
    }

    fn speed(timestamp_ms: u64) -> Entry {
        Entry::Speed {
            timestamp_ms,
            direct_mbps: Some(32.5),
            sieve_mbps: None,
        }
    }

    #[test]
    fn empty_history_does_not_create_a_file() {
        let path = test_path();
        assert_eq!(list_from(&path).unwrap(), json!({"entries": []}));
        assert!(!path.exists());
        assert!(!path.with_extension("lock").exists());
    }

    #[test]
    fn persists_each_kind_with_numeric_fields_and_orders_by_timestamp() {
        let path = test_path();
        append(&path, speed(1002)).unwrap();
        append(&path, dns(1001, 0)).unwrap();
        append(&path, quality(1003, 25, 10)).unwrap();
        assert_eq!(
            list_from(&path).unwrap(),
            json!({"entries": [
                {"kind": "dns", "timestamp_ms": 1001, "latency_ms": 0},
                {"kind": "speed", "timestamp_ms": 1002, "direct_mbps": 32.5, "sieve_mbps": null},
                {"kind": "quality", "timestamp_ms": 1003, "cumulative_avg_latency_ms": 25, "total_bypassed": 10}
            ]})
        );
    }

    #[test]
    fn unchanged_quality_does_not_rewrite_and_new_connections_are_recorded() {
        let path = test_path();
        append(&path, quality(1000, 25, 10)).unwrap();
        append(&path, dns(1001, 8)).unwrap();
        let before = fs::read(&path).unwrap();
        append(&path, quality(1002, 25, 10)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), before);
        append(&path, quality(1003, 25, 11)).unwrap();
        append(&path, quality(1004, 25, 1)).unwrap();
        assert_eq!(History::read(&path).unwrap().entries.len(), 4);
    }

    #[test]
    fn passive_sampling_preserves_manual_results_and_history_is_bounded() {
        let path = test_path();
        let mut history = History::read(&path).unwrap();
        history.push(speed(0));
        history.push(dns(0, 5));
        for i in 1..=150 {
            history.push(quality(i, 20, i));
        }
        assert_eq!(history.entries.len(), MAX_QUALITY_ENTRIES + 2);
        assert!(matches!(history.entries[0], Entry::Speed { .. }));
        assert!(matches!(history.entries[1], Entry::Dns { .. }));
        assert_eq!(history.entries[2].timestamp_ms(), 71);

        for i in 151..=190 {
            history.push(dns(i, 5));
        }
        assert_eq!(history.entries.len(), MAX_ENTRIES);
        assert_eq!(history.entries[0].timestamp_ms(), 71);
        assert_eq!(history.entries.last().unwrap().timestamp_ms(), 190);
    }

    #[test]
    fn malformed_unsupported_and_oversized_histories_are_preserved() {
        let path = test_path();
        let inputs = [
            b"{\"version\":1,\"entries\":[".to_vec(),
            b"{\"version\":2,\"entries\":[]}".to_vec(),
            b"{\"version\":1,\"entries\":[{\"kind\":\"speed\",\"timestamp_ms\":0,\"direct_mbps\":-5,\"sieve_mbps\":null}]}".to_vec(),
            b"{\"version\":1,\"entries\":[{\"kind\":\"dns\",\"timestamp_ms\":0,\"latency_ms\":5,\"domain\":\"example.test\"}]}".to_vec(),
            vec![b' '; MAX_FILE_BYTES as usize + 1],
        ];
        for bytes in inputs {
            fs::write(&path, &bytes).unwrap();
            assert!(list_from(&path).is_err());
            assert!(append(&path, dns(10, 5)).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn concurrent_reads_and_writes_preserve_samples() {
        let path = test_path();
        append(&path, dns(0, 0)).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for _ in 0..20 {
                    let result = list_from(&path).unwrap();
                    let entries = result["entries"].as_array().unwrap();
                    assert!(!entries.is_empty());
                    assert!(entries.windows(2).all(|pair| {
                        pair[0]["timestamp_ms"].as_u64().unwrap()
                            < pair[1]["timestamp_ms"].as_u64().unwrap()
                    }));
                }
            });
            for i in 1..12 {
                let path = &path;
                scope.spawn(move || append(path, dns(i, i)).unwrap());
            }
        });
        let result = list_from(&path).unwrap();
        let entries = result["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 12);
        for (i, entry) in entries.iter().enumerate() {
            assert_eq!(entry["timestamp_ms"], i as u64);
            assert_eq!(entry["latency_ms"], i as u64);
        }
    }

    #[test]
    fn only_positive_finite_speeds_are_valid() {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -5.0] {
            assert!(!valid_speed(invalid));
        }
        assert!(valid_speed(0.01));
    }
}
