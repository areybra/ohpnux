#![allow(dead_code)]
//! Server proxy lokal 127.0.0.1:41987, runtime egress, dan deteksi Tor.

use crate::commands::{self, TOR_UNIT};
use crate::egress::{
    EGRESS_IP_URL, ProxyEntry, ProxyKind, TOR_HOST, TOR_PORT, WARP_PORT, parse_proxy_entries,
};
use crate::model::{CustomStatus, EgressMode, EgressStatus, Settings, TorStatus};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_HEADER_BYTES: usize = 64 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const CLIENT_HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const PROXY_IP_PROBE_INTERVAL: Duration = Duration::from_secs(15);

// ---------------------------------------------------------------------------
// Runtime
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RuntimeInner {
    mode: EgressMode,
    proxy_listening: bool,
    proxy_error: Option<String>,
    custom_kind: ProxyKind,
    custom_entries: Vec<ProxyEntry>,
    custom_index: usize,
    warp_port: u16,
    tor_user: String,
    tor_password: String,
    tor_port: u16,
    tor_status: TorStatus,
    probe_ip: Option<String>,
    hops: u64,
    last_upstream_error: Option<String>,
}

/// State egress yang dibagi antara server proxy, backend, worker, dan UI.
pub struct EgressRuntime {
    inner: Mutex<RuntimeInner>,
    tunnels: Mutex<HashMap<u64, Vec<TcpStream>>>,
    next_tunnel: AtomicU64,
}

impl EgressRuntime {
    pub fn in_memory() -> Arc<Self> {
        let (user, password) = new_tor_credentials();
        Arc::new(Self {
            inner: Mutex::new(RuntimeInner {
                mode: EgressMode::Warp,
                // Runtime in-memory mewakili server virtual yang selalu siap di tes.
                proxy_listening: true,
                proxy_error: None,
                custom_kind: ProxyKind::Socks5,
                custom_entries: Vec::new(),
                custom_index: 0,
                warp_port: WARP_PORT,
                tor_user: user,
                tor_password: password,
                tor_port: TOR_PORT,
                tor_status: TorStatus::NotRunning,
                probe_ip: None,
                hops: 0,
                last_upstream_error: None,
            }),
            tunnels: Mutex::new(HashMap::new()),
            next_tunnel: AtomicU64::new(1),
        })
    }

    pub fn from_settings(settings: &Settings, hops: u64) -> Arc<Self> {
        let (user, password) = new_tor_credentials();
        let entries = parse_proxy_entries(&settings.custom_proxies);
        let index = if entries.is_empty() {
            0
        } else {
            settings.custom_proxy_index.min(entries.len() - 1)
        };
        Arc::new(Self {
            inner: Mutex::new(RuntimeInner {
                mode: settings.connection_mode,
                proxy_listening: false,
                proxy_error: None,
                custom_kind: settings.custom_proxy_type,
                custom_entries: entries,
                custom_index: index,
                warp_port: WARP_PORT,
                tor_user: user,
                tor_password: password,
                tor_port: TOR_PORT,
                tor_status: TorStatus::NotRunning,
                probe_ip: None,
                hops,
                last_upstream_error: None,
            }),
            tunnels: Mutex::new(HashMap::new()),
            next_tunnel: AtomicU64::new(1),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RuntimeInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn mode(&self) -> EgressMode {
        self.lock().mode
    }

    pub fn apply_mode(&self, mode: EgressMode) {
        {
            let mut inner = self.lock();
            inner.mode = mode;
            inner.last_upstream_error = None;
        }
        self.close_all_tunnels();
    }

    pub fn custom_kind(&self) -> ProxyKind {
        self.lock().custom_kind
    }

    pub fn custom_entries(&self) -> Vec<ProxyEntry> {
        self.lock().custom_entries.clone()
    }

    pub fn custom_index(&self) -> usize {
        self.lock().custom_index
    }

    pub fn set_custom(&self, kind: ProxyKind, entries: Vec<ProxyEntry>, index: usize) {
        let mut inner = self.lock();
        let len = entries.len();
        inner.custom_kind = kind;
        inner.custom_entries = entries;
        inner.custom_index = if len == 0 { 0 } else { index.min(len - 1) };
        inner.last_upstream_error = None;
    }

    pub fn current_custom_entry(&self) -> Option<ProxyEntry> {
        let inner = self.lock();
        inner.custom_entries.get(inner.custom_index).cloned()
    }

    pub fn rotate_tor_credentials(&self) {
        let (user, password) = new_tor_credentials();
        {
            let mut inner = self.lock();
            inner.tor_user = user;
            inner.tor_password = password;
            inner.last_upstream_error = None;
        }
        self.close_all_tunnels();
    }

    pub fn tor_credentials(&self) -> (String, String) {
        let inner = self.lock();
        (inner.tor_user.clone(), inner.tor_password.clone())
    }

    /// Hanya untuk tes: arahkan upstream Tor ke port SOCKS5 palsu.
    #[cfg(test)]
    pub(crate) fn set_tor_port(&self, port: u16) {
        self.lock().tor_port = port;
    }

    /// Hanya untuk tes: arahkan upstream WARP ke proxy HTTP palsu.
    #[cfg(test)]
    pub(crate) fn set_warp_port(&self, port: u16) {
        self.lock().warp_port = port;
    }

    pub fn next_custom_index(&self) -> usize {
        let mut inner = self.lock();
        let len = inner.custom_entries.len();
        if len == 0 {
            inner.custom_index = 0;
            return 0;
        }
        inner.custom_index = (inner.custom_index + 1) % len;
        inner.last_upstream_error = None;
        let index = inner.custom_index;
        drop(inner);
        self.close_all_tunnels();
        index
    }

    pub fn close_all_tunnels(&self) {
        let mut tunnels = self.tunnels.lock().unwrap_or_else(|e| e.into_inner());
        for (_, streams) in tunnels.drain() {
            for stream in streams {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    pub fn active_tunnels(&self) -> usize {
        self.tunnels.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn last_upstream_error(&self) -> Option<String> {
        self.lock().last_upstream_error.clone()
    }

    pub fn clear_upstream_error(&self) {
        self.lock().last_upstream_error = None;
    }

    fn set_upstream_error(&self, message: Option<String>) {
        self.lock().last_upstream_error = message;
    }

    pub fn snapshot(&self) -> EgressStatus {
        let inner = self.lock();
        let label = inner
            .custom_entries
            .get(inner.custom_index)
            .map(ProxyEntry::label);
        EgressStatus {
            mode: inner.mode,
            proxy_listening: inner.proxy_listening,
            proxy_error: inner.proxy_error.clone(),
            tor: inner.tor_status.clone(),
            custom: CustomStatus {
                count: inner.custom_entries.len(),
                index: inner.custom_index,
                label,
                valid: !inner.custom_entries.is_empty(),
            },
            egress_ip: inner.probe_ip.clone(),
        }
    }

    pub fn set_tor_status(&self, status: TorStatus) {
        self.lock().tor_status = status;
    }

    pub fn tor_status(&self) -> TorStatus {
        self.lock().tor_status.clone()
    }

    pub fn set_probe_ip(&self, ip: Option<String>) {
        self.lock().probe_ip = ip;
    }

    pub fn set_listening(&self, listening: bool) {
        self.lock().proxy_listening = listening;
    }

    pub fn set_proxy_error(&self, error: Option<String>) {
        self.lock().proxy_error = error;
    }

    pub fn hops(&self) -> u64 {
        self.lock().hops
    }

    pub fn set_hops(&self, hops: u64) {
        self.lock().hops = hops;
    }

    pub fn increment_hops(&self) -> u64 {
        let mut inner = self.lock();
        inner.hops = inner.hops.saturating_add(1);
        inner.hops
    }

    fn register_tunnel(self: &Arc<Self>, client: &TcpStream, upstream: &TcpStream) -> TunnelGuard {
        let id = self.next_tunnel.fetch_add(1, Ordering::SeqCst);
        let mut streams = Vec::new();
        if let Ok(s) = client.try_clone() {
            streams.push(s);
        }
        if let Ok(s) = upstream.try_clone() {
            streams.push(s);
        }
        self.tunnels
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, streams);
        TunnelGuard {
            runtime: self.clone(),
            id,
        }
    }
}

struct TunnelGuard {
    runtime: Arc<EgressRuntime>,
    id: u64,
}

impl Drop for TunnelGuard {
    fn drop(&mut self) {
        self.runtime
            .tunnels
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.id);
    }
}

// ---------------------------------------------------------------------------
// Kredensial Tor acak
// ---------------------------------------------------------------------------

static RANDOM_COUNTER: AtomicU64 = AtomicU64::new(1);

fn random_bytes(len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom")
        && file.read_exact(&mut out).is_ok()
    {
        return out;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut state =
        nanos ^ ((std::process::id() as u64) << 32) ^ RANDOM_COUNTER.fetch_add(1, Ordering::SeqCst);
    for chunk in out.chunks_mut(8) {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        for (i, b) in chunk.iter_mut().enumerate() {
            *b = (state >> (i * 8)) as u8;
        }
    }
    out
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn new_tor_credentials() -> (String, String) {
    (to_hex(&random_bytes(8)), to_hex(&random_bytes(16)))
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

pub struct ProxyServer {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    runtime: Arc<EgressRuntime>,
    join: Option<JoinHandle<()>>,
}

impl ProxyServer {
    pub fn start(runtime: Arc<EgressRuntime>, port: u16) -> Result<Self, String> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = match TcpListener::bind(addr) {
            Ok(l) => l,
            Err(err) => {
                let message = format!("Gagal membuka proxy lokal 127.0.0.1:{port}: {err}");
                runtime.set_listening(false);
                runtime.set_proxy_error(Some(message.clone()));
                return Err(message);
            }
        };
        let local_addr = listener.local_addr().map_err(|e| e.to_string())?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Gagal mengatur listener proxy: {e}"))?;
        runtime.set_listening(true);
        runtime.set_proxy_error(None);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let runtime_thread = runtime.clone();
        let join = thread::spawn(move || {
            while !stop_thread.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).ok();
                        let rt = runtime_thread.clone();
                        thread::spawn(move || {
                            handle_client(stream, rt);
                        });
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => {
                        if stop_thread.load(Ordering::SeqCst) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        });
        Ok(Self {
            addr: local_addr,
            stop,
            runtime,
            join: Some(join),
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }
}

impl Drop for ProxyServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Membangunkan accept yang sedang menunggu.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
        self.runtime.close_all_tunnels();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        self.runtime.set_listening(false);
    }
}

// ---------------------------------------------------------------------------
// Penanganan klien
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Request {
    method: String,
    target: String,
    version: String,
    headers: Vec<(String, String)>,
    leftover: Vec<u8>,
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn read_headers(stream: &mut TcpStream) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream
            .read(&mut chunk)
            .map_err(|e| format!("gagal membaca header: {e}"))?;
        if n == 0 {
            return Err("koneksi ditutup sebelum header lengkap".into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_header_end(&buf) {
            let head = buf[..pos + 4].to_vec();
            let rest = buf[pos + 4..].to_vec();
            return Ok((head, rest));
        }
        if buf.len() > MAX_HEADER_BYTES {
            return Err("header melebihi 64 KB".into());
        }
    }
}

fn parse_request(head: &[u8], leftover: Vec<u8>) -> Result<Request, String> {
    let text = std::str::from_utf8(head).map_err(|_| "header bukan UTF-8".to_string())?;
    let mut lines = text.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| "baris permintaan kosong".to_string())?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| "metode kosong".to_string())?
        .to_string();
    let target = parts
        .next()
        .ok_or_else(|| "target kosong".to_string())?
        .to_string();
    let version = parts
        .next()
        .ok_or_else(|| "versi kosong".to_string())?
        .to_string();
    if parts.next().is_some() || !version.starts_with("HTTP/") {
        return Err("format baris permintaan tidak valid".into());
    }
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_string(), value.trim().to_string()));
        } else {
            return Err("header tidak valid".into());
        }
    }
    Ok(Request {
        method,
        target,
        version,
        headers,
        leftover,
    })
}

fn send_response(stream: &mut TcpStream, code: u16, reason: &str, body: &str) {
    let text = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.as_bytes().len()
    );
    let _ = stream.write_all(text.as_bytes());
    let _ = stream.flush();
}

fn bad_gateway(stream: &mut TcpStream, runtime: &Arc<EgressRuntime>, message: &str) {
    runtime.set_upstream_error(Some(message.to_string()));
    send_response(stream, 502, "Bad Gateway", message);
}

fn host_header(headers: &[(String, String)]) -> Option<String> {
    headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.clone())
}

fn header_block(request_line: &str, headers: &[(String, String)]) -> String {
    let mut out = format!("{request_line}\r\n");
    for (name, value) in headers {
        out.push_str(name);
        out.push_str(": ");
        out.push_str(value);
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    out
}

fn replace_or_add_header(
    headers: &[(String, String)],
    name: &str,
    value: &str,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = headers
        .iter()
        .filter(|(n, _)| !n.eq_ignore_ascii_case(name))
        .cloned()
        .collect();
    out.push((name.to_string(), value.to_string()));
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b2 & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn basic_auth_value(entry: &ProxyEntry) -> Option<String> {
    if entry.has_credentials() {
        let raw = format!("{}:{}", entry.user, entry.password);
        Some(format!("Basic {}", base64_encode(raw.as_bytes())))
    } else {
        None
    }
}

fn connect_with_timeout(host: &str, port: u16) -> Result<TcpStream, String> {
    let mut addrs = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("gagal menerjemahkan {host}:{port}: {e}"))?;
    let addr = addrs
        .next()
        .ok_or_else(|| format!("alamat {host}:{port} tidak ditemukan"))?;
    let stream = TcpStream::connect_timeout(&addr, HANDSHAKE_TIMEOUT)
        .map_err(|e| format!("gagal tersambung ke {host}:{port}: {e}"))?;
    stream.set_nonblocking(false).ok();
    stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|e| e.to_string())?;
    Ok(stream)
}

fn connect_upstream(addr: &str) -> Result<TcpStream, String> {
    connect_with_timeout("127.0.0.1", addr.parse::<u16>().unwrap_or(0))
}

fn status_code_from_head(head: &[u8]) -> Option<u16> {
    let text = std::str::from_utf8(head).ok()?;
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    let _version = parts.next()?;
    parts.next()?.parse().ok()
}

/// Kirim CONNECT ke HTTP proxy dan kembalikan sisa byte setelah header respons.
fn http_proxy_connect(
    proxy: &mut TcpStream,
    target: &str,
    headers: &[(String, String)],
    auth: Option<&str>,
    keep_client_auth: bool,
) -> Result<Vec<u8>, String> {
    let mut forward: Vec<(String, String)> = headers
        .iter()
        .filter(|(n, _)| keep_client_auth || !n.eq_ignore_ascii_case("proxy-authorization"))
        .cloned()
        .collect();
    if !forward.iter().any(|(n, _)| n.eq_ignore_ascii_case("host")) {
        forward.push(("Host".into(), target.to_string()));
    }
    if let Some(value) = auth {
        forward = replace_or_add_header(&forward, "Proxy-Authorization", value);
    }
    let request = header_block(&format!("CONNECT {target} HTTP/1.1"), &forward);
    proxy
        .write_all(request.as_bytes())
        .map_err(|e| format!("gagal mengirim CONNECT ke proxy: {e}"))?;
    proxy.flush().ok();
    let (head, rest) = read_headers(proxy).map_err(|e| format!("respons CONNECT gagal: {e}"))?;
    match status_code_from_head(&head) {
        Some(code) if (200..300).contains(&code) => Ok(rest),
        Some(code) => Err(format!("proxy menolak CONNECT dengan status {code}")),
        None => Err("respons CONNECT bukan HTTP".into()),
    }
}

fn write_all_chunks(stream: &mut TcpStream, parts: &[&[u8]]) -> Result<(), String> {
    for part in parts {
        if !part.is_empty() {
            stream
                .write_all(part)
                .map_err(|e| format!("gagal menulis ke upstream: {e}"))?;
        }
    }
    stream.flush().ok();
    Ok(())
}

fn split_authority(target: &str) -> Result<(String, u16), String> {
    let target = target.trim();
    if let Some(rest) = target.strip_prefix('[') {
        let (host, tail) = rest
            .split_once(']')
            .ok_or_else(|| "IPv6 tidak lengkap".to_string())?;
        let port = tail
            .strip_prefix(':')
            .ok_or_else(|| "port tidak ada".to_string())?
            .parse::<u16>()
            .map_err(|_| "port tidak valid".to_string())?;
        if port == 0 {
            return Err("port 0 tidak valid".into());
        }
        return Ok((host.to_string(), port));
    }
    let (host, port_s) = target
        .rsplit_once(':')
        .ok_or_else(|| "target tanpa port".to_string())?;
    if host.contains(':') {
        return Err("IPv6 harus memakai tanda kurung siku".into());
    }
    let port = port_s
        .parse::<u16>()
        .map_err(|_| "port tidak valid".to_string())?;
    if host.is_empty() || port == 0 {
        return Err("host atau port tidak valid".into());
    }
    Ok((host.to_string(), port))
}

fn absolute_http_parts(url: &str) -> Result<(String, String, u16, String), String> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        "permintaan HTTP biasa harus berbentuk absolut http://host/path".to_string()
    })?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    if authority.is_empty() {
        return Err("host absolut kosong".into());
    }
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let (h, tail) = after
            .split_once(']')
            .ok_or_else(|| "IPv6 tidak lengkap".to_string())?;
        let port = tail
            .strip_prefix(':')
            .map(|p| p.parse::<u16>().map_err(|_| "port tidak valid".to_string()))
            .transpose()?
            .unwrap_or(80);
        (h.to_string(), port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        (
            h.to_string(),
            p.parse::<u16>()
                .map_err(|_| "port tidak valid".to_string())?,
        )
    } else {
        (authority.to_string(), 80)
    };
    if host.is_empty() || port == 0 {
        return Err("host atau port tidak valid".into());
    }
    Ok((host, path, port, authority.to_string()))
}

fn socks5_handshake(
    stream: &mut TcpStream,
    host: &str,
    port: u16,
    user: &str,
    password: &str,
) -> Result<(), String> {
    let use_auth = !user.is_empty() || !password.is_empty();
    let method = if use_auth { 0x02u8 } else { 0x00u8 };
    stream
        .write_all(&[0x05, 0x01, method])
        .map_err(|e| format!("sapaan SOCKS5 gagal: {e}"))?;
    let mut reply = [0u8; 2];
    stream
        .read_exact(&mut reply)
        .map_err(|e| format!("balasan sapaan SOCKS5 gagal: {e}"))?;
    if reply[0] != 0x05 {
        return Err("upstream bukan server SOCKS5".into());
    }
    if reply[1] == 0xFF {
        return Err("server SOCKS5 menolak metode autentikasi".into());
    }
    if reply[1] == 0x02 {
        let u = user.as_bytes();
        let p = password.as_bytes();
        if u.len() > 255 || p.len() > 255 {
            return Err("kredensial SOCKS5 terlalu panjang".into());
        }
        let mut auth = Vec::with_capacity(3 + u.len() + p.len());
        auth.push(0x01);
        auth.push(u.len() as u8);
        auth.extend_from_slice(u);
        auth.push(p.len() as u8);
        auth.extend_from_slice(p);
        stream
            .write_all(&auth)
            .map_err(|e| format!("autentikasi SOCKS5 gagal dikirim: {e}"))?;
        let mut auth_reply = [0u8; 2];
        stream
            .read_exact(&mut auth_reply)
            .map_err(|e| format!("balasan autentikasi SOCKS5 gagal: {e}"))?;
        if auth_reply[1] != 0x00 {
            return Err("autentikasi SOCKS5 ditolak".into());
        }
    } else if reply[1] != method {
        return Err("server SOCKS5 memilih metode yang tidak diminta".into());
    }

    let mut req = vec![0x05, 0x01, 0x00];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            req.push(0x01);
            req.extend_from_slice(&ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            req.push(0x04);
            req.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            let bytes = host.as_bytes();
            if bytes.len() > 255 {
                return Err("nama host terlalu panjang untuk SOCKS5".into());
            }
            req.push(0x03);
            req.push(bytes.len() as u8);
            req.extend_from_slice(bytes);
        }
    }
    req.extend_from_slice(&port.to_be_bytes());
    stream
        .write_all(&req)
        .map_err(|e| format!("permintaan CONNECT SOCKS5 gagal: {e}"))?;
    let mut head = [0u8; 4];
    stream
        .read_exact(&mut head)
        .map_err(|e| format!("balasan CONNECT SOCKS5 gagal: {e}"))?;
    if head[0] != 0x05 {
        return Err("balasan SOCKS5 tidak dikenal".into());
    }
    if head[1] != 0x00 {
        return Err(format!("SOCKS5 menolak koneksi (kode {})", head[1]));
    }
    let addr_len = match head[3] {
        0x01 => 4usize,
        0x04 => 16usize,
        0x03 => {
            let mut len = [0u8; 1];
            stream
                .read_exact(&mut len)
                .map_err(|e| format!("balasan SOCKS5 terputus: {e}"))?;
            len[0] as usize
        }
        _ => return Err("tipe alamat SOCKS5 tidak dikenal".into()),
    };
    let mut skip = vec![0u8; addr_len + 2];
    stream
        .read_exact(&mut skip)
        .map_err(|e| format!("balasan SOCKS5 terputus: {e}"))?;
    Ok(())
}

fn entry_kind(entry: &ProxyEntry, fallback: ProxyKind) -> ProxyKind {
    match entry.scheme.as_str() {
        "http" => ProxyKind::Http,
        "socks5" => ProxyKind::Socks5,
        _ => fallback,
    }
}

enum Upstream {
    /// Upstream HTTP yang menerima request absolut apa adanya.
    HttpAbsolute(TcpStream),
    /// Tunnel TCP yang sudah tersambung ke target (SOCKS5 atau HTTP CONNECT).
    Tunnel(TcpStream, Vec<u8>),
    /// HTTP biasa yang diteruskan melalui SOCKS5 dalam bentuk origin-form.
    SocksRelay(TcpStream),
}

fn establish_connect(
    target: &str,
    request: &Request,
    runtime: &Arc<EgressRuntime>,
) -> Result<Upstream, String> {
    let (mode, kind, entry, tor_user, tor_password, tor_port, warp_port) = {
        let inner = runtime.lock();
        (
            inner.mode,
            inner.custom_kind,
            inner.custom_entries.get(inner.custom_index).cloned(),
            inner.tor_user.clone(),
            inner.tor_password.clone(),
            inner.tor_port,
            inner.warp_port,
        )
    };
    match mode {
        EgressMode::Warp => {
            let mut upstream = connect_upstream(&warp_port.to_string())?;
            let rest = http_proxy_connect(&mut upstream, target, &request.headers, None, true)?;
            Ok(Upstream::Tunnel(upstream, rest))
        }
        EgressMode::Tor => {
            let mut upstream = connect_with_timeout(TOR_HOST, tor_port)?;
            let (host, port) = split_authority(target)?;
            socks5_handshake(&mut upstream, &host, port, &tor_user, &tor_password)
                .map_err(|e| format!("Tor SOCKS5 gagal: {e}"))?;
            Ok(Upstream::Tunnel(upstream, Vec::new()))
        }
        EgressMode::Custom => {
            let entry = entry.ok_or_else(|| "Daftar proxy kustom kosong".to_string())?;
            if entry_kind(&entry, kind) == ProxyKind::Http {
                let mut upstream = connect_with_timeout(&entry.host, entry.port)?;
                let auth = basic_auth_value(&entry);
                let rest = http_proxy_connect(
                    &mut upstream,
                    target,
                    &request.headers,
                    auth.as_deref(),
                    false,
                )?;
                Ok(Upstream::Tunnel(upstream, rest))
            } else {
                let mut upstream = connect_with_timeout(&entry.host, entry.port)?;
                let (host, port) = split_authority(target)?;
                socks5_handshake(&mut upstream, &host, port, &entry.user, &entry.password)
                    .map_err(|e| format!("SOCKS5 kustom gagal: {e}"))?;
                Ok(Upstream::Tunnel(upstream, Vec::new()))
            }
        }
    }
}

fn establish_plain_http(
    request: &Request,
    runtime: &Arc<EgressRuntime>,
) -> Result<(Upstream, Vec<u8>), String> {
    let (host, path, port, authority) = absolute_http_parts(&request.target)?;
    let (mode, kind, entry, tor_user, tor_password, tor_port, warp_port) = {
        let inner = runtime.lock();
        (
            inner.mode,
            inner.custom_kind,
            inner.custom_entries.get(inner.custom_index).cloned(),
            inner.tor_user.clone(),
            inner.tor_password.clone(),
            inner.tor_port,
            inner.warp_port,
        )
    };
    match mode {
        EgressMode::Warp => {
            let upstream = connect_upstream(&warp_port.to_string())?;
            let bytes = header_block(
                &format!("{} {} {}", request.method, request.target, request.version),
                &request.headers,
            )
            .into_bytes();
            Ok((Upstream::HttpAbsolute(upstream), bytes))
        }
        EgressMode::Tor => {
            let mut upstream = connect_with_timeout(TOR_HOST, tor_port)?;
            socks5_handshake(&mut upstream, &host, port, &tor_user, &tor_password)
                .map_err(|e| format!("Tor SOCKS5 gagal: {e}"))?;
            let headers: Vec<(String, String)> = request
                .headers
                .iter()
                .filter(|(n, _)| {
                    !n.eq_ignore_ascii_case("proxy-connection")
                        && !n.eq_ignore_ascii_case("proxy-authorization")
                })
                .cloned()
                .collect();
            let bytes = header_block(
                &format!("{} {} {}", request.method, path, request.version),
                &headers,
            )
            .into_bytes();
            Ok((Upstream::SocksRelay(upstream), bytes))
        }
        EgressMode::Custom => {
            let entry = entry.ok_or_else(|| "Daftar proxy kustom kosong".to_string())?;
            if entry_kind(&entry, kind) == ProxyKind::Http {
                let mut headers = request.headers.clone();
                if let Some(auth) = basic_auth_value(&entry) {
                    headers = replace_or_add_header(&headers, "Proxy-Authorization", &auth);
                }
                let upstream = connect_with_timeout(&entry.host, entry.port)?;
                let first_line = format!(
                    "{} http://{}{} {}",
                    request.method, authority, path, request.version
                );
                let bytes = header_block(&first_line, &headers).into_bytes();
                Ok((Upstream::HttpAbsolute(upstream), bytes))
            } else {
                let mut upstream = connect_with_timeout(&entry.host, entry.port)?;
                socks5_handshake(&mut upstream, &host, port, &entry.user, &entry.password)
                    .map_err(|e| format!("SOCKS5 kustom gagal: {e}"))?;
                let headers: Vec<(String, String)> = request
                    .headers
                    .iter()
                    .filter(|(n, _)| {
                        !n.eq_ignore_ascii_case("proxy-connection")
                            && !n.eq_ignore_ascii_case("proxy-authorization")
                    })
                    .cloned()
                    .collect();
                let bytes = header_block(
                    &format!("{} {} {}", request.method, path, request.version),
                    &headers,
                )
                .into_bytes();
                Ok((Upstream::SocksRelay(upstream), bytes))
            }
        }
    }
}

fn copy_one_way(mut from: TcpStream, mut to: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) => {
                let _ = to.shutdown(std::net::Shutdown::Both);
                return Ok(());
            }
            Ok(n) => {
                if to.write_all(&buf[..n]).is_err() {
                    let _ = from.shutdown(std::net::Shutdown::Both);
                    return Ok(());
                }
            }
            Err(_) => {
                let _ = to.shutdown(std::net::Shutdown::Both);
                return Ok(());
            }
        }
    }
}

fn bridge(
    mut client: TcpStream,
    mut upstream: TcpStream,
    initial_c2u: Vec<u8>,
    initial_u2c: Vec<u8>,
) {
    let _ = client.set_read_timeout(None);
    let _ = client.set_write_timeout(None);
    let _ = upstream.set_read_timeout(None);
    let _ = upstream.set_write_timeout(None);
    if !initial_c2u.is_empty() && upstream.write_all(&initial_c2u).is_err() {
        return;
    }
    if !initial_u2c.is_empty() && client.write_all(&initial_u2c).is_err() {
        return;
    }
    let (Ok(c_read), Ok(c_write), Ok(u_read), Ok(u_write)) = (
        client.try_clone(),
        client.try_clone(),
        upstream.try_clone(),
        upstream.try_clone(),
    ) else {
        return;
    };
    let t1 = thread::spawn(move || copy_one_way(c_read, u_write));
    let t2 = thread::spawn(move || copy_one_way(u_read, c_write));
    let _ = t1.join();
    let _ = t2.join();
}

fn handle_client_inner(mut client: TcpStream, runtime: Arc<EgressRuntime>) -> Result<(), String> {
    client
        .set_read_timeout(Some(CLIENT_HEADER_TIMEOUT))
        .map_err(|e| e.to_string())?;
    client
        .set_write_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|e| e.to_string())?;

    let (head, leftover) = match read_headers(&mut client) {
        Ok(v) => v,
        Err(_) => return Ok(()),
    };
    let request = match parse_request(&head, leftover) {
        Ok(r) => r,
        Err(err) => {
            send_response(&mut client, 400, "Bad Request", &err);
            return Ok(());
        }
    };

    if request.method == "CONNECT" {
        let upstream = match establish_connect(&request.target, &request, &runtime) {
            Ok(u) => u,
            Err(err) => {
                bad_gateway(&mut client, &runtime, &err);
                return Ok(());
            }
        };
        let (upstream_stream, upstream_rest) = match upstream {
            Upstream::Tunnel(stream, rest) => (stream, rest),
            _ => {
                bad_gateway(&mut client, &runtime, "upstream tidak mendukung CONNECT");
                return Ok(());
            }
        };
        let guard = runtime.register_tunnel(&client, &upstream_stream);
        runtime.clear_upstream_error();
        client
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .map_err(|e| e.to_string())?;
        client.flush().ok();
        // Ambil koneksi klien asli untuk bridge setelah semua penulisan selesai.
        bridge(client, upstream_stream, request.leftover, upstream_rest);
        drop(guard);
        return Ok(());
    }

    const ALLOWED: &[&str] = &[
        "GET", "POST", "PUT", "DELETE", "HEAD", "OPTIONS", "PATCH", "TRACE",
    ];
    if !ALLOWED.contains(&request.method.as_str()) {
        send_response(
            &mut client,
            405,
            "Method Not Allowed",
            "metode tidak didukung",
        );
        return Ok(());
    }
    let (upstream, bytes) = match establish_plain_http(&request, &runtime) {
        Ok(pair) => pair,
        Err(err) => {
            bad_gateway(&mut client, &runtime, &err);
            return Ok(());
        }
    };
    let mut stream = match upstream {
        Upstream::HttpAbsolute(s) | Upstream::SocksRelay(s) => s,
        Upstream::Tunnel(_, _) => {
            bad_gateway(&mut client, &runtime, "upstream tidak valid");
            return Ok(());
        }
    };
    let mut initial_c2u = bytes;
    if !request.leftover.is_empty() {
        initial_c2u.extend_from_slice(&request.leftover);
    }
    let guard = runtime.register_tunnel(&client, &stream);
    if stream.write_all(&initial_c2u).is_err() {
        bad_gateway(
            &mut client,
            &runtime,
            "gagal meneruskan permintaan ke upstream",
        );
        drop(guard);
        return Ok(());
    }
    stream.flush().ok();
    runtime.clear_upstream_error();
    bridge(client, stream, Vec::new(), Vec::new());
    drop(guard);
    Ok(())
}

pub fn handle_client(stream: TcpStream, runtime: Arc<EgressRuntime>) {
    let _ = handle_client_inner(stream, runtime);
}

// ---------------------------------------------------------------------------
// Probe IP dan status Tor
// ---------------------------------------------------------------------------

/// Probe IP egress lewat proxy lokal. Gagal/timeout → None.
pub fn probe_egress_ip(port: u16) -> Option<String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .ok()?;
    let url = EGRESS_IP_URL
        .strip_prefix("http://")
        .unwrap_or(EGRESS_IP_URL);
    let (authority, path) = match url.find('/') {
        Some(i) => (&url[..i], &url[i..]),
        None => (url, "/"),
    };
    let request = format!(
        "GET http://{authority}{path} HTTP/1.1\r\nHost: {authority}\r\nUser-Agent: openhop-control-center\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).ok()?;
    stream.flush().ok();
    let mut response = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                response.extend_from_slice(&buf[..n]);
                if response.len() > 64 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&response);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let first = head.lines().next()?;
    let code = first.split_whitespace().nth(1)?;
    if !code.starts_with('2') {
        return None;
    }
    let ip = body.trim();
    ip.parse::<IpAddr>().ok().map(|parsed| parsed.to_string())
}

pub fn check_tor_status(host: &str, port: u16) -> TorStatus {
    let installed = commands::tor_unit_exists(TOR_UNIT, Path::new("/usr/bin/systemctl"));
    check_tor_status_with(host, port, installed)
}

pub fn check_tor_status_with(host: &str, port: u16, installed: bool) -> TorStatus {
    if !installed {
        return TorStatus::NotInstalled;
    }
    let mut addrs = match (host, port).to_socket_addrs() {
        Ok(a) => a,
        Err(_) => return TorStatus::NotRunning,
    };
    let Some(addr) = addrs.next() else {
        return TorStatus::NotRunning;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else {
        return TorStatus::NotRunning;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
    if stream.write_all(&[0x05, 0x01, 0x00]).is_err() {
        return TorStatus::NotRunning;
    }
    let mut reply = [0u8; 2];
    if stream.read_exact(&mut reply).is_ok() && reply == [0x05, 0x00] {
        TorStatus::Running {
            host: host.to_string(),
            port,
        }
    } else {
        TorStatus::NotRunning
    }
}

/// Cek apakah IP berubah perlu probe; dipakai worker untuk membatasi 1×/15 dtk.
pub fn probe_due(last: Option<Instant>) -> bool {
    last.is_none_or(|t| t.elapsed() >= PROXY_IP_PROBE_INTERVAL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egress::parse_proxy_entries;
    fn read_http_head(stream: &mut TcpStream) -> (String, Vec<u8>) {
        let (head, rest) = read_headers(stream).unwrap();
        (String::from_utf8_lossy(&head).into_owned(), rest)
    }

    fn client_connect(port: u16, target: &str) -> TcpStream {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(c, "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").unwrap();
        c
    }

    fn assert_proxy_ok(c: &mut TcpStream) {
        let (head, _) = read_http_head(c);
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    }

    /// Pasang server proxy lokal dengan mode WARP lalu arahkan WARP ke server palsu.
    #[test]
    fn proxy_handles_warp_plain_and_connect() {
        let runtime = EgressRuntime::in_memory();

        // Server upstream HTTP palsu pengganti WARP.
        let warp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let warp_port = warp_listener.local_addr().unwrap().port();
        runtime.set_warp_port(warp_port);
        let warp_thread = thread::spawn(move || {
            // CONNECT pertama
            let (mut c, _) = warp_listener.accept().unwrap();
            let (head, _) = read_http_head(&mut c);
            assert!(head.starts_with("CONNECT example.test:443"));
            c.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
            let mut buf = [0u8; 64];
            let n = c.read(&mut buf).unwrap();
            c.write_all(
                format!(
                    "echo:{}",
                    &buf[..n].iter().map(|b| *b as char).collect::<String>()
                )
                .as_bytes(),
            )
            .unwrap();

            // HTTP biasa kedua
            let (mut c2, _) = warp_listener.accept().unwrap();
            let (head2, _) = read_http_head(&mut c2);
            assert!(head2.starts_with("GET http://plain.test/a HTTP/1.1"));
            c2.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello")
                .unwrap();
        });

        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let port = server.local_addr().port();

        // CONNECT dengan header tambahan.
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(
            c,
            "CONNECT example.test:443 HTTP/1.1\r\nHost: example.test:443\r\nX-Test: 1\r\n\r\n"
        )
        .unwrap();
        assert_proxy_ok(&mut c);
        // Kirim data; upstream palsu mengembalikan echo.
        c.write_all(b"ping").unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut buf = [0u8; 64];
        let n = c.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"echo:ping");
        drop(c);

        // HTTP biasa
        let mut c2 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c2.write_all(
            b"GET http://plain.test/a HTTP/1.1\r\nHost: plain.test\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
        let mut response = String::new();
        c2.read_to_string(&mut response).unwrap();
        assert!(response.ends_with("hello"), "{response}");

        warp_thread.join().unwrap();
    }

    #[test]
    fn socks5_custom_supports_auth_and_domain() {
        // Server SOCKS5 palsu: cek autentikasi user/pass dan domain target.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socks_port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut hello = [0u8; 3];
            s.read_exact(&mut hello).unwrap();
            assert_eq!(hello, [5, 1, 2]);
            s.write_all(&[5, 2]).unwrap();
            let mut hdr = [0u8; 2];
            s.read_exact(&mut hdr).unwrap();
            let mut user = vec![0u8; hdr[1] as usize];
            s.read_exact(&mut user).unwrap();
            let mut plen = [0u8; 1];
            s.read_exact(&mut plen).unwrap();
            let mut pass = vec![0u8; plen[0] as usize];
            s.read_exact(&mut pass).unwrap();
            assert_eq!(&user, b"alice");
            assert_eq!(&pass, b"secret");
            s.write_all(&[1, 0]).unwrap();
            let mut req = [0u8; 4];
            s.read_exact(&mut req).unwrap();
            assert_eq!(req, [5, 1, 0, 3]);
            let mut len = [0u8; 1];
            s.read_exact(&mut len).unwrap();
            let mut host = vec![0u8; len[0] as usize];
            s.read_exact(&mut host).unwrap();
            assert_eq!(&host, b"target.test");
            let mut port = [0u8; 2];
            s.read_exact(&mut port).unwrap();
            assert_eq!(u16::from_be_bytes(port), 8080);
            s.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).unwrap();
            // Teruskan satu pesan echo.
            let mut buf = [0u8; 32];
            let n = s.read(&mut buf).unwrap();
            s.write_all(&buf[..n]).unwrap();
        });

        let runtime = EgressRuntime::in_memory();
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Socks5,
            parse_proxy_entries(&format!("alice:secret@127.0.0.1:{socks_port}")),
            0,
        );
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let mut c = client_connect(server.local_addr().port(), "target.test:8080");
        assert_proxy_ok(&mut c);
        c.write_all(b"halo").unwrap();
        let mut buf = [0u8; 16];
        let n = c.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"halo");
    }

    #[test]
    fn http_custom_proxy_uses_basic_auth_and_connect() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (head, _) = read_http_head(&mut s);
            assert!(head.starts_with("CONNECT target.test:443 HTTP/1.1"));
            let lower = head.to_ascii_lowercase();
            assert!(lower.contains("proxy-authorization: basic "));
            let expected = base64_encode(b"bob:pw");
            assert!(head.contains(&expected), "auth tidak ada: {head}");
            s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                .unwrap();
            let mut buf = [0u8; 32];
            let n = s.read(&mut buf).unwrap();
            s.write_all(&buf[..n]).unwrap();
        });
        let runtime = EgressRuntime::in_memory();
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Http,
            parse_proxy_entries(&format!("bob:pw@127.0.0.1:{proxy_port}")),
            0,
        );
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let mut c = client_connect(server.local_addr().port(), "target.test:443");
        assert_proxy_ok(&mut c);
        c.write_all(b"data").unwrap();
        let mut buf = [0u8; 16];
        let n = c.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"data");
    }

    #[test]
    fn tor_credentials_rotate_and_old_tunnel_closes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let fake_tor_port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        thread::spawn(move || {
            for _ in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut hello = [0u8; 3];
                s.read_exact(&mut hello).unwrap();
                assert_eq!(hello, [5, 1, 2]);
                s.write_all(&[5, 2]).unwrap();
                let mut hdr = [0u8; 2];
                s.read_exact(&mut hdr).unwrap();
                let mut user = vec![0u8; hdr[1] as usize];
                s.read_exact(&mut user).unwrap();
                let mut plen = [0u8; 1];
                s.read_exact(&mut plen).unwrap();
                let mut pass = vec![0u8; plen[0] as usize];
                s.read_exact(&mut pass).unwrap();
                seen2
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&user).to_string());
                s.write_all(&[1, 0]).unwrap();
                // Baca CONNECT SOCKS5 dari proxy: 4 byte + host (ATYP 3) + port.
                let mut req = [0u8; 5];
                s.read_exact(&mut req).unwrap();
                assert_eq!(req, [5, 1, 0, 3, 11]);
                let mut host = vec![0u8; 11];
                s.read_exact(&mut host).unwrap();
                assert_eq!(&host, b"example.com");
                let mut port = [0u8; 2];
                s.read_exact(&mut port).unwrap();
                assert_eq!(u16::from_be_bytes(port), 443);
                s.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).unwrap();
                let mut buf = [0u8; 32];
                loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if s.write_all(&buf[..n]).is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        });

        let rt = EgressRuntime::in_memory();
        rt.set_tor_port(fake_tor_port);
        rt.apply_mode(EgressMode::Tor);
        let server = ProxyServer::start(rt.clone(), 0).unwrap();
        let port = server.local_addr().port();
        let first_user = rt.tor_credentials().0;

        let mut c1 = client_connect(port, "example.com:443");
        assert_proxy_ok(&mut c1);
        c1.write_all(b"x").unwrap();
        let mut buf = [0u8; 32];
        let n = c1.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"x");

        // Rotasi menutup tunnel lama dan kredensial berubah.
        rt.rotate_tor_credentials();
        let n = c1.read(&mut buf).unwrap_or(0);
        assert_eq!(n, 0, "tunnel Tor lama harus tertutup");
        let second_user = rt.tor_credentials().0;
        assert_ne!(first_user, second_user);

        let mut c2 = client_connect(port, "example.com:443");
        assert_proxy_ok(&mut c2);
        c2.write_all(b"y").unwrap();
        let n = c2.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"y");

        let users = seen.lock().unwrap().clone();
        assert_eq!(users, vec![first_user, second_user]);
    }

    #[test]
    fn fail_closed_without_warp_when_custom_empty() {
        let runtime = EgressRuntime::in_memory();
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(ProxyKind::Socks5, Vec::new(), 0);
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let mut c = client_connect(server.local_addr().port(), "example.test:443");
        let (head, _) = read_http_head(&mut c);
        assert!(head.starts_with("HTTP/1.1 502"), "{head}");
        assert!(runtime.last_upstream_error().is_some());
    }

    #[test]
    fn invalid_requests_receive_400_or_405() {
        let runtime = EgressRuntime::in_memory();
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let port = server.local_addr().port();

        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(b"BREW / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let (head, _) = read_http_head(&mut c);
        assert!(head.starts_with("HTTP/1.1 405"), "{head}");

        let mut c2 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c2.write_all(b"bukan http\r\n\r\n").unwrap();
        let (head2, _) = read_http_head(&mut c2);
        assert!(head2.starts_with("HTTP/1.1 400"), "{head2}");

        let mut c3 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c3.write_all(b"GET /relative HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let (head3, _) = read_http_head(&mut c3);
        assert!(head3.starts_with("HTTP/1.1 502"), "{head3}");
    }

    #[test]
    fn occupied_port_fails_and_drop_closes_listener() {
        let runtime = EgressRuntime::in_memory();
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let addr = server.local_addr();
        let err = ProxyServer::start(runtime.clone(), addr.port())
            .err()
            .unwrap();
        assert!(err.contains("Gagal membuka"));
        assert!(!runtime.snapshot().proxy_listening);
        assert!(runtime.snapshot().proxy_error.is_some());
        drop(server);
        // Setelah drop, port dapat dibuka kembali.
        let again = ProxyServer::start(runtime.clone(), addr.port()).unwrap();
        drop(again);
    }

    #[test]
    fn mode_switch_closes_active_tunnel_and_uses_new_upstream() {
        // Dua upstream palsu: SOCKS5 pertama dan SOCKS5 kedua.
        fn serve_socks(listener: TcpListener, name: &'static str) -> u16 {
            let port = listener.local_addr().unwrap().port();
            thread::spawn(move || {
                while let Ok((mut s, _)) = listener.accept() {
                    let mut hello = [0u8; 3];
                    if s.read_exact(&mut hello).is_err() {
                        continue;
                    }
                    let _ = s.write_all(&[5, 0]);
                    let mut req = [0u8; 4];
                    if s.read_exact(&mut req).is_err() {
                        continue;
                    }
                    let mut rest = vec![0u8; 4];
                    if req[3] == 3 {
                        let len = req[2];
                        rest = vec![0u8; len as usize + 2];
                        let _ = s.read_exact(&mut rest);
                    } else if req[3] == 1 {
                        let mut tail = [0u8; 6];
                        let _ = s.read_exact(&mut tail);
                    }
                    // req[3] 3? belum membaca panjang; sederhana: abaikan.
                    let _ = s.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]);
                    let mut buf = [0u8; 64];
                    while let Ok(n) = s.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let reply = format!("{name}:{}", String::from_utf8_lossy(&buf[..n]));
                        if s.write_all(reply.as_bytes()).is_err() {
                            break;
                        }
                    }
                }
            });
            port
        }
        let l1 = TcpListener::bind("127.0.0.1:0").unwrap();
        let l2 = TcpListener::bind("127.0.0.1:0").unwrap();
        let p1 = serve_socks(l1, "one");
        let p2 = serve_socks(l2, "two");
        let runtime = EgressRuntime::in_memory();
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Socks5,
            parse_proxy_entries(&format!("127.0.0.1:{p1},127.0.0.1:{p2}")),
            0,
        );
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let port = server.local_addr().port();
        let mut c1 = client_connect(port, "a.test:80");
        assert_proxy_ok(&mut c1);
        c1.write_all(b"x").unwrap();
        // Mode switch menutup tunnel lama.
        runtime.next_custom_index();
        let mut buf = [0u8; 64];
        let n = c1.read(&mut buf).unwrap_or(0);
        assert_eq!(n, 0, "tunnel lama harus tertutup");
        let mut c2 = client_connect(port, "b.test:80");
        assert_proxy_ok(&mut c2);
        c2.write_all(b"y").unwrap();
        let mut buf2 = [0u8; 64];
        let n2 = c2.read(&mut buf2).unwrap();
        assert!(
            String::from_utf8_lossy(&buf2[..n2]).starts_with("two:"),
            "{}",
            String::from_utf8_lossy(&buf2[..n2])
        );
    }

    #[test]
    fn probe_ip_reads_body_through_proxy() {
        // Proxy HTTP lokal minimal yang menjawab body IP.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (head, _) = read_http_head(&mut s);
            assert!(head.starts_with("GET http://api.ipify.org/"));
            s.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n203.0.113.7",
            )
            .unwrap();
        });
        assert_eq!(probe_egress_ip(port).as_deref(), Some("203.0.113.7"));
        assert_eq!(probe_egress_ip(1), None);
    }

    #[test]
    fn tor_status_detection_with_fake_servers() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for _ in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut hello = [0u8; 3];
                if s.read_exact(&mut hello).is_err() {
                    continue;
                }
                if hello == [5, 1, 0] {
                    let _ = s.write_all(&[5, 0]);
                } else {
                    let _ = s.write_all(&[5, 0xff]);
                }
            }
        });
        assert_eq!(
            check_tor_status_with(TOR_HOST, port, true),
            TorStatus::Running {
                host: TOR_HOST.into(),
                port
            }
        );
        // Server bukan SOCKS5 menjawab asal.
        let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
        let port2 = listener2.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = listener2.accept().unwrap();
            let mut buf = [0u8; 8];
            let _ = s.read(&mut buf);
            let _ = s.write_all(b"bukan");
        });
        assert_eq!(
            check_tor_status_with(TOR_HOST, port2, true),
            TorStatus::NotRunning
        );
        assert_eq!(
            check_tor_status_with(TOR_HOST, 1, true),
            TorStatus::NotRunning
        );
        assert_eq!(
            check_tor_status_with(TOR_HOST, port, false),
            TorStatus::NotInstalled
        );
    }

    #[test]
    fn tor_rotation_changes_credentials() {
        let rt = EgressRuntime::in_memory();
        let (u1, p1) = rt.tor_credentials();
        rt.rotate_tor_credentials();
        let (u2, p2) = rt.tor_credentials();
        assert_ne!(u1, u2);
        assert_ne!(p1, p2);
        assert_eq!(u1.len(), 16);
        assert_eq!(p1.len(), 32);
    }

    fn spawn_echo_socks() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            while let Ok((mut s, _)) = listener.accept() {
                let mut hello = [0u8; 3];
                if s.read_exact(&mut hello).is_err() {
                    continue;
                }
                if s.write_all(&[5, 0]).is_err() {
                    continue;
                }
                let mut req = [0u8; 4];
                if s.read_exact(&mut req).is_err() {
                    continue;
                }
                let addr_len = match req[3] {
                    1 => 4,
                    4 => 16,
                    3 => {
                        let mut len = [0u8; 1];
                        if s.read_exact(&mut len).is_err() {
                            continue;
                        }
                        len[0] as usize
                    }
                    _ => continue,
                };
                let mut rest = vec![0u8; addr_len + 2];
                if s.read_exact(&mut rest).is_err() {
                    continue;
                }
                if s.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).is_err() {
                    continue;
                }
                let mut buf = [0u8; 64];
                loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if s.write_all(&buf[..n]).is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        });
        port
    }

    fn spawn_echo_http_proxy() -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        thread::spawn(move || {
            while let Ok((mut s, _)) = listener.accept() {
                let (head, _) = match read_headers(&mut s) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let text = String::from_utf8_lossy(&head);
                let first_line = text.lines().next().unwrap_or("").to_string();
                seen2.lock().unwrap().push(first_line);
                if s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    .is_err()
                {
                    continue;
                }
                let mut buf = [0u8; 64];
                loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if s.write_all(&buf[..n]).is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        });
        (port, seen)
    }

    #[test]
    fn warp_connect_forwards_client_proxy_authorization_header() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let warp_port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(String::new()));
        let seen2 = seen.clone();
        let upstream = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (head, _) = read_http_head(&mut s);
            *seen2.lock().unwrap() = head;
            s.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
            let mut buf = [0u8; 16];
            let n = s.read(&mut buf).unwrap();
            s.write_all(&buf[..n]).unwrap();
        });

        let runtime = EgressRuntime::in_memory();
        runtime.set_warp_port(warp_port);
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let mut c = TcpStream::connect(("127.0.0.1", server.local_addr().port())).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(
            c,
            "CONNECT example.test:443 HTTP/1.1\r\nHost: example.test:443\r\nProxy-Authorization: Basic dXNlcjpwYXNz\r\n\r\n"
        )
        .unwrap();
        assert_proxy_ok(&mut c);
        c.write_all(b"ok").unwrap();
        let mut buf = [0u8; 16];
        let n = c.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"ok");

        let head = seen.lock().unwrap().clone();
        assert!(
            head.to_ascii_lowercase().contains("proxy-authorization:"),
            "{head}"
        );
        assert!(head.contains("Basic dXNlcjpwYXNz"), "{head}");
        upstream.join().unwrap();
    }

    #[test]
    fn fail_closed_tor_and_custom_dead_upstreams_return_502_without_warp() {
        let closed_port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let warp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        warp_listener.set_nonblocking(true).unwrap();
        let warp_port = warp_listener.local_addr().unwrap().port();

        let runtime = EgressRuntime::in_memory();
        runtime.set_tor_port(closed_port);
        runtime.set_warp_port(warp_port);
        runtime.apply_mode(EgressMode::Tor);
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let port = server.local_addr().port();

        let mut c = client_connect(port, "example.test:443");
        let (head, _) = read_http_head(&mut c);
        assert!(head.starts_with("HTTP/1.1 502"), "{head}");
        assert!(runtime.last_upstream_error().is_some());

        let mut plain = TcpStream::connect(("127.0.0.1", port)).unwrap();
        plain
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        plain
            .write_all(
                b"GET http://plain.test/a HTTP/1.1\r\nHost: plain.test\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        let (plain_head, _) = read_http_head(&mut plain);
        assert!(plain_head.starts_with("HTTP/1.1 502"), "{plain_head}");

        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Socks5,
            parse_proxy_entries(&format!("127.0.0.1:{closed_port}")),
            0,
        );
        let mut c2 = client_connect(port, "example.test:443");
        let (head2, _) = read_http_head(&mut c2);
        assert!(head2.starts_with("HTTP/1.1 502"), "{head2}");

        match warp_listener.accept() {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Ok(_) => panic!("proxy mencoba fallback ke WARP"),
            Err(e) => panic!("accept error tak terduga: {e}"),
        }
    }

    #[test]
    fn http_custom_plain_request_forwards_with_entry_basic_auth() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_port = listener.local_addr().unwrap().port();
        let upstream = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (head, _) = read_http_head(&mut s);
            assert!(
                head.starts_with("GET http://plain.test/a?b=1 HTTP/1.1"),
                "{head}"
            );
            let expected = base64_encode(b"carol:pw");
            assert!(head.contains(&expected), "{head}");
            assert!(
                !head.contains("b2xk"),
                "auth lama tidak boleh lolos: {head}"
            );
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndone")
                .unwrap();
        });

        let runtime = EgressRuntime::in_memory();
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Http,
            parse_proxy_entries(&format!("carol:pw@127.0.0.1:{proxy_port}")),
            0,
        );
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let mut c = TcpStream::connect(("127.0.0.1", server.local_addr().port())).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(
            c,
            "GET http://plain.test/a?b=1 HTTP/1.1\r\nHost: plain.test\r\nProxy-Authorization: Basic b2xk\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        c.read_to_string(&mut response).unwrap();
        assert!(response.ends_with("done"), "{response}");
        upstream.join().unwrap();
    }

    #[test]
    fn apply_mode_closes_active_tunnel_and_routes_new_connection() {
        let socks_port = spawn_echo_socks();
        let (warp_port, seen) = spawn_echo_http_proxy();
        let runtime = EgressRuntime::in_memory();
        runtime.set_warp_port(warp_port);
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Socks5,
            parse_proxy_entries(&format!("127.0.0.1:{socks_port}")),
            0,
        );
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let port = server.local_addr().port();

        let mut c1 = client_connect(port, "a.test:443");
        assert_proxy_ok(&mut c1);
        c1.write_all(b"x").unwrap();
        let mut buf = [0u8; 16];
        let n = c1.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"x");

        runtime.apply_mode(EgressMode::Warp);
        let n = c1.read(&mut buf).unwrap_or(0);
        assert_eq!(n, 0, "tunnel lama harus tertutup setelah pindah mode");

        let mut c2 = client_connect(port, "b.test:443");
        assert_proxy_ok(&mut c2);
        c2.write_all(b"y").unwrap();
        let n = c2.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"y");
        let seen = seen.lock().unwrap().clone();
        assert!(
            seen.iter()
                .any(|line| line.starts_with("CONNECT b.test:443 HTTP/1.1")),
            "{seen:?}"
        );
    }

    #[test]
    fn drop_proxy_server_closes_active_tunnel_and_new_connections_fail() {
        let socks_port = spawn_echo_socks();
        let runtime = EgressRuntime::in_memory();
        runtime.apply_mode(EgressMode::Custom);
        runtime.set_custom(
            ProxyKind::Socks5,
            parse_proxy_entries(&format!("127.0.0.1:{socks_port}")),
            0,
        );
        let server = ProxyServer::start(runtime.clone(), 0).unwrap();
        let addr = server.local_addr();
        let mut c = client_connect(addr.port(), "a.test:443");
        assert_proxy_ok(&mut c);
        c.write_all(b"z").unwrap();
        let mut buf = [0u8; 16];
        let n = c.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"z");
        assert_eq!(runtime.active_tunnels(), 1);

        drop(server);
        let n = c.read(&mut buf).unwrap_or(0);
        assert_eq!(n, 0, "tunnel aktif harus ditutup saat server drop");
        assert_eq!(runtime.active_tunnels(), 0);
        assert!(!runtime.snapshot().proxy_listening);
        assert!(
            TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_err(),
            "koneksi baru harus gagal setelah server drop"
        );
    }
}
