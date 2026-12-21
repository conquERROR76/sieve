use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use tokio::sync::broadcast;

use crate::paths::{has_reparse_point_in_chain, AppPaths};

const MAX_ENTRIES: usize = 500;
const MAX_LOG_BYTES: u64 = 1024 * 1024; // 1 MB

enum LogCmd {
    Line(String),
    Truncate,
    Flush(mpsc::SyncSender<()>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub seq: u64,
    pub line: String,
}

pub struct LogBus {
    entries: Mutex<VecDeque<LogEntry>>,
    next_seq: AtomicU64,
    file_enabled: AtomicBool,
    tx: broadcast::Sender<LogEntry>,
    file_tx: OnceLock<mpsc::SyncSender<LogCmd>>,
}

static GLOBAL_LOG: OnceLock<LogBus> = OnceLock::new();

impl LogBus {
    pub fn global() -> &'static LogBus {
        GLOBAL_LOG.get_or_init(|| {
            let (tx, _) = broadcast::channel(256);
            Self {
                entries: Mutex::new(VecDeque::with_capacity(MAX_ENTRIES)),
                next_seq: AtomicU64::new(1),
                file_enabled: AtomicBool::new(true),
                tx,
                file_tx: OnceLock::new(),
            }
        })
    }

    pub fn set_file_enabled(&self, enabled: bool) {
        self.file_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<LogEntry> {
        self.tx.subscribe()
    }

    pub fn write(&self, message: impl AsRef<str>) {
        let now = Local::now().format("%H:%M:%S");
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let entry = LogEntry {
            seq,
            line: format!("{}  {}", now, message.as_ref()),
        };

        {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            if guard.len() >= MAX_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(entry.clone());
        }

        if self.file_enabled.load(Ordering::Relaxed) {
            self.enqueue_file_line(entry.line.clone());
        }

        let _ = self.tx.send(entry);
    }

    fn open_log_safe(path: &Path) -> Option<File> {
        let parent = path.parent()?;
        if !parent.as_os_str().is_empty() {
            if has_reparse_point_in_chain(parent) {
                return None;
            }
            let _ = fs::create_dir_all(parent);
            if has_reparse_point_in_chain(parent) {
                return None;
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::Foundation::HANDLE;
            use windows::Win32::Storage::FileSystem::{
                GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
                FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
            };

            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
                .open(path)
                .ok()?;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            let ok = unsafe {
                GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info).is_ok()
            };
            if !ok || (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0 {
                return None;
            }
            Some(file)
        }
        #[cfg(not(windows))]
        {
            if has_reparse_point_in_chain(path) {
                return None;
            }
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)
                .ok()
        }
    }

    fn ensure_writer(&self) -> &mpsc::SyncSender<LogCmd> {
        self.file_tx.get_or_init(|| {
            let (sender, receiver) = mpsc::sync_channel::<LogCmd>(512);
            let _ = std::thread::Builder::new()
                .name("sieve-log-writer".into())
                .spawn(move || {
                    while let Ok(first) = receiver.recv() {
                        match first {
                            LogCmd::Flush(ack) => {
                                let _ = ack.send(());
                            }
                            LogCmd::Truncate => {
                                let path = AppPaths::get().log_path();
                                if let Some(f) = Self::open_log_safe(&path) {
                                    let _ = f.set_len(0);
                                }
                            }
                            LogCmd::Line(line) => {
                                let path = AppPaths::get().log_path();
                                if let Some(mut f) = Self::open_log_safe(&path) {
                                    if let Ok(meta) = f.metadata() {
                                        if meta.len() > MAX_LOG_BYTES {
                                            let _ = f.set_len(0);
                                        }
                                    }
                                    let _ = f.seek(SeekFrom::End(0));
                                    let _ = writeln!(f, "{}", line);
                                    while let Ok(next) = receiver.try_recv() {
                                        match next {
                                            LogCmd::Line(l) => {
                                                let _ = writeln!(f, "{}", l);
                                            }
                                            LogCmd::Truncate => {
                                                let _ = f.set_len(0);
                                                let _ = f.seek(SeekFrom::Start(0));
                                            }
                                            LogCmd::Flush(ack) => {
                                                let _ = f.flush();
                                                let _ = ack.send(());
                                            }
                                        }
                                    }
                                    let _ = f.flush();
                                }
                            }
                        }
                    }
                });
            sender
        })
    }

    fn enqueue_file_line(&self, line: String) {
        let _ = self.ensure_writer().try_send(LogCmd::Line(line));
    }

    pub fn flush(&self) {
        if let Some(tx) = self.file_tx.get() {
            let (ack_tx, ack_rx) = mpsc::sync_channel(1);
            if tx.send(LogCmd::Flush(ack_tx)).is_ok() {
                let _ = ack_rx.recv_timeout(std::time::Duration::from_millis(500));
            }
        }
    }

    pub fn snapshot(&self) -> Vec<String> {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().map(|e| e.line.clone()).collect()
    }

    pub fn snapshot_since(&self, since_seq: u64) -> Vec<LogEntry> {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .filter(|e| e.seq > since_seq)
            .cloned()
            .collect()
    }

    pub fn clear(&self) {
        {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            guard.clear();
        }
        if self.file_enabled.load(Ordering::Relaxed) {
            if let Some(tx) = self.file_tx.get() {
                let _ = tx.try_send(LogCmd::Truncate);
            } else {
                let path = AppPaths::get().log_path();
                if path.exists() {
                    if let Some(f) = Self::open_log_safe(&path) {
                        let _ = f.set_len(0);
                    }
                }
            }
        }
    }
}

pub fn log_line(message: impl AsRef<str>) {
    LogBus::global().write(message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_log_streaming_continues_past_500_entries() {
        let (tx, _) = broadcast::channel(8);
        let bus = LogBus {
            entries: Mutex::new(VecDeque::with_capacity(MAX_ENTRIES)),
            next_seq: AtomicU64::new(1),
            file_enabled: AtomicBool::new(false),
            tx,
            file_tx: OnceLock::new(),
        };
        for i in 0..520 {
            bus.write(format!("msg {}", i));
        }
        let all = bus.snapshot_since(0);
        assert_eq!(all.len(), MAX_ENTRIES);
        let last_seq = all.last().unwrap().seq;
        assert_eq!(last_seq, 520);

        bus.write("msg 520");
        let delta = bus.snapshot_since(last_seq);
        assert_eq!(delta.len(), 1);
        assert_eq!(delta[0].seq, 521);
        assert!(delta[0].line.contains("msg 520"));
    }
}
