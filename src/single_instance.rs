//! Kunci satu instance lewat socket Unix di `$XDG_RUNTIME_DIR`.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

pub const SOCKET_FILE: &str = "openhop-control-center.sock";
pub const SHOW_MESSAGE: &str = "show\n";

/// Tentukan path socket dari `XDG_RUNTIME_DIR` (fallback ke direktori sementara).
pub fn socket_path(runtime_dir: Option<&str>, uid: u32) -> PathBuf {
    match runtime_dir.filter(|s| !s.is_empty()) {
        Some(dir) => Path::new(dir).join(SOCKET_FILE),
        None => std::env::temp_dir().join(format!("openhop-control-center-{uid}.sock")),
    }
}

pub fn default_socket_path() -> PathBuf {
    let uid = unsafe { libc::getuid() };
    socket_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref(), uid)
}

/// Kirim pesan "show" ke instance yang sedang berjalan.
pub fn send_show(path: &Path) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;
    stream.write_all(SHOW_MESSAGE.as_bytes())?;
    stream.flush()
}

pub enum Acquire {
    /// Instance ini yang pertama; listener sudah berjalan.
    Primary {
        guard: InstanceGuard,
        events: Receiver<()>,
        warning: Option<String>,
    },
    /// Instance lain sudah berjalan dan sudah menerima pesan "show".
    Secondary,
}

pub struct InstanceGuard {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Bangunkan accept() dengan koneksi kosong.
        let _ = UnixStream::connect(&self.path);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Coba ambil peran instance utama. Jika socket sudah aktif, kirim "show" dan
/// kembalikan `Secondary`.
pub fn acquire(path: &Path) -> Result<Acquire, String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if path.exists() {
        match send_show(path) {
            Ok(()) => return Ok(Acquire::Secondary),
            Err(_) => {
                // Socket basi: tidak ada listener. Coba bersihkan.
                let _ = std::fs::remove_file(path);
            }
        }
    }
    let listener = match UnixListener::bind(path) {
        Ok(l) => l,
        Err(bind_err) => {
            // Mungkin kalah balapan dengan instance lain; coba kirim pesan.
            if send_show(path).is_ok() {
                return Ok(Acquire::Secondary);
            }
            return Err(format!(
                "gagal membuat socket {}: {bind_err}",
                path.display()
            ));
        }
    };
    let _ = listener.set_nonblocking(true);
    let (tx, rx): (Sender<()>, Receiver<()>) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let path_owned = path.to_path_buf();
    let join = std::thread::Builder::new()
        .name("openhop-single-instance".into())
        .spawn(move || {
            loop {
                if stop_thread.load(Ordering::SeqCst) {
                    break;
                }
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                        let mut buf = [0u8; 64];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        let msg = String::from_utf8_lossy(&buf[..n]);
                        if msg.trim() == "show" {
                            let _ = tx.send(());
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => {
                        std::thread::sleep(Duration::from_millis(40));
                    }
                }
                let _ = &path_owned;
            }
        })
        .map_err(|e| format!("gagal membuat thread single instance: {e}"))?;
    Ok(Acquire::Primary {
        guard: InstanceGuard {
            path: path.to_path_buf(),
            stop,
            join: Some(join),
        },
        events: rx,
        warning: None,
    })
}

/// Ambil semua pesan "show" yang tertunda tanpa memblokir.
pub fn drain_events(events: &Receiver<()>) -> usize {
    let mut count = 0;
    while let Ok(()) = events.try_recv() {
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::TryRecvError;

    fn temp_socket(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "openhop-si-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_ts_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("openhop-control-center.sock")
    }

    fn wait_event(rx: &Receiver<()>, timeout: Duration) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed() < timeout {
            match rx.try_recv() {
                Ok(()) => return true,
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(10)),
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        false
    }

    #[test]
    fn path_uses_runtime_dir_or_fallback() {
        assert_eq!(
            socket_path(Some("/run/user/1000"), 1000),
            PathBuf::from("/run/user/1000/openhop-control-center.sock")
        );
        assert_eq!(
            socket_path(None, 1000),
            std::env::temp_dir().join("openhop-control-center-1000.sock")
        );
        assert_eq!(
            socket_path(Some(""), 7),
            std::env::temp_dir().join("openhop-control-center-7.sock")
        );
    }

    #[test]
    fn primary_receives_show_from_second_instance() {
        let path = temp_socket("primary");
        let (guard, rx) = match acquire(&path).unwrap() {
            Acquire::Primary { guard, events, .. } => (guard, events),
            Acquire::Secondary => panic!("seharusnya instance utama"),
        };
        assert!(path.exists());
        match acquire(&path).unwrap() {
            Acquire::Secondary => {}
            Acquire::Primary { .. } => panic!("seharusnya instance kedua"),
        }
        assert!(
            wait_event(&rx, Duration::from_secs(2)),
            "pesan show tidak diterima"
        );
        assert_eq!(drain_events(&rx), 0);
        let msg = send_show(&path);
        assert!(msg.is_ok());
        assert!(wait_event(&rx, Duration::from_secs(2)));
        drop(guard);
        assert!(!path.exists(), "socket harus dihapus saat guard dilepas");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn stale_socket_is_replaced() {
        let path = temp_socket("stale");
        // Buat file socket tanpa listener.
        {
            let listener = UnixListener::bind(&path).unwrap();
            drop(listener);
        }
        assert!(path.exists());
        match acquire(&path).unwrap() {
            Acquire::Primary { guard, .. } => {
                assert!(path.exists());
                drop(guard);
            }
            Acquire::Secondary => panic!("socket basi seharusnya diganti"),
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
