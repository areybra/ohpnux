//! Parser daftar proxy kustom dan konstanta egress.

use serde::{Deserialize, Serialize};

pub const PROXY_PORT: u16 = 41987;
pub const WARP_PORT: u16 = 40000;
pub const TOR_HOST: &str = "127.0.0.1";
pub const TOR_PORT: u16 = 9050;
pub const MAX_PROXIES: usize = 5000;
pub const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024;
pub const EGRESS_IP_URL: &str = "http://api.ipify.org";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyKind {
    #[default]
    Socks5,
    Http,
}

impl<'de> Deserialize<'de> for ProxyKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Ok(ProxyKind::normalize(&raw))
    }
}

impl ProxyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProxyKind::Socks5 => "socks5",
            ProxyKind::Http => "http",
        }
    }

    pub fn normalize(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "http" | "https" => ProxyKind::Http,
            _ => ProxyKind::Socks5,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProxyEntry {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    /// `""` = ikuti tipe daftar; `"socks5"` atau `"http"` dari skema URL.
    pub scheme: String,
}

impl ProxyEntry {
    /// Label aman tanpa kredensial: `host:port` (IPv6 dalam kurung siku).
    pub fn label(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn has_credentials(&self) -> bool {
        !self.user.is_empty() || !self.password.is_empty()
    }
}

fn scheme_name(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "socks5" | "socks5h" | "socks" => Some("socks5"),
        "http" | "https" => Some("http"),
        _ => None,
    }
}

/// Uraikan satu entri proxy dalam format yang biasa dipakai penyedia proxy.
pub fn parse_proxy_item(item: &str) -> Option<ProxyEntry> {
    let clean = item.trim().trim_matches('/');
    if clean.is_empty() || clean.starts_with('#') {
        return None;
    }
    let mut scheme = "";
    let mut rest = clean;
    if let Some((head, tail)) = clean.split_once("://") {
        scheme = scheme_name(head)?;
        rest = tail.trim_matches('/');
    }
    let mut user = String::new();
    let mut password = String::new();
    let mut hostport = rest;
    if let Some((creds, host_part)) = rest.rsplit_once('@') {
        let (u, p) = creds.split_once(':').unwrap_or((creds, ""));
        user = u.to_string();
        password = p.to_string();
        hostport = host_part;
    }
    let host: String;
    let port_s: String;
    if let Some(after) = hostport.strip_prefix('[') {
        let (h, tail) = after.split_once(']')?;
        host = h.to_string();
        port_s = tail.trim_start_matches(':').to_string();
    } else {
        let parts: Vec<&str> = hostport.split(':').collect();
        let looks_like_ipv6 = hostport.contains("::")
            || (parts.len() >= 5
                && parts
                    .iter()
                    .all(|p| p.len() <= 4 && p.chars().all(|c| c.is_ascii_hexdigit())));
        if parts.len() == 1 && parts[0].chars().all(|c| c.is_ascii_digit()) && !parts[0].is_empty()
        {
            host = "127.0.0.1".into();
            port_s = parts[0].to_string();
        } else if parts.len() == 2 {
            host = parts[0].to_string();
            port_s = parts[1].to_string();
        } else if looks_like_ipv6 || !user.is_empty() || parts.len() < 4 {
            let (h, p) = hostport.rsplit_once(':')?;
            host = h.to_string();
            port_s = p.to_string();
        } else if parts[1].chars().all(|c| c.is_ascii_digit())
            && !parts[1].is_empty()
            && !(parts.len() >= 4
                && parts[3].chars().all(|c| c.is_ascii_digit())
                && parts[2].contains('.'))
        {
            // host:port:user:password
            host = parts[0].to_string();
            port_s = parts[1].to_string();
            user = parts[2].to_string();
            password = parts[3..].join(":");
        } else {
            // user:password:host:port
            let n = parts.len();
            user = parts[0].to_string();
            password = parts[1..n - 2].join(":");
            host = parts[n - 2].to_string();
            port_s = parts[n - 1].to_string();
        }
    }
    let host = host.trim().to_string();
    if host.is_empty() || port_s.is_empty() || !port_s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let port: u32 = port_s.parse().ok()?;
    if port == 0 || port > 65535 {
        return None;
    }
    Some(ProxyEntry {
        host,
        port: port as u16,
        user,
        password,
        scheme: scheme.to_string(),
    })
}

/// Semua proxy valid dari teks tempelan/impor, urut, maksimum 5000.
pub fn parse_proxy_entries(raw: &str) -> Vec<ProxyEntry> {
    let mut out = Vec::new();
    for item in raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        if let Some(entry) = parse_proxy_item(item) {
            out.push(entry);
            if out.len() >= MAX_PROXIES {
                break;
            }
        }
    }
    out
}

pub fn has_valid_proxy(raw: &str) -> bool {
    !parse_proxy_entries(raw).is_empty()
}

/// Label aman (`host:port`) untuk setiap proxy valid.
pub fn parse_proxy_list(raw: &str) -> Vec<String> {
    parse_proxy_entries(raw)
        .iter()
        .map(ProxyEntry::label)
        .collect()
}

pub fn normalize_type(raw: &str) -> ProxyKind {
    ProxyKind::normalize(raw)
}

/// Ganti koma dan titik koma menjadi baris sebelum parsing impor.
pub fn normalize_import_text(raw: &str) -> String {
    raw.replace([',', ';'], "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_windows_formats() {
        let hostport = parse_proxy_item("127.0.0.1:8080").unwrap();
        assert_eq!((hostport.host.as_str(), hostport.port), ("127.0.0.1", 8080));
        assert!(!hostport.has_credentials());

        let hpup = parse_proxy_item("proxy.example:9000:alice:s3cret").unwrap();
        assert_eq!(hpup.label(), "proxy.example:9000");
        assert_eq!(hpup.user, "alice");
        assert_eq!(hpup.password, "s3cret");

        let athost = parse_proxy_item("bob:pw@10.0.0.5:1080").unwrap();
        assert_eq!(athost.host, "10.0.0.5");
        assert_eq!(athost.port, 1080);
        assert_eq!(athost.user, "bob");
        assert_eq!(athost.password, "pw");

        let uphost = parse_proxy_item("carol:pw:1.2.3.4:3128").unwrap();
        assert_eq!((uphost.host.as_str(), uphost.port), ("1.2.3.4", 3128));
        assert_eq!(uphost.user, "carol");
        assert_eq!(uphost.password, "pw");

        let scheme = parse_proxy_item("socks5://dave:pw@host.tld:1080").unwrap();
        assert_eq!(scheme.scheme, "socks5");
        assert_eq!((scheme.host.as_str(), scheme.port), ("host.tld", 1080));

        let http = parse_proxy_item("http://host.tld:8080").unwrap();
        assert_eq!(http.scheme, "http");

        let port_only = parse_proxy_item("8080").unwrap();
        assert_eq!(
            (port_only.host.as_str(), port_only.port),
            ("127.0.0.1", 8080)
        );
    }

    #[test]
    fn parses_ipv6_and_rejects_invalid() {
        let v6 = parse_proxy_item("[2001:db8::1]:1080").unwrap();
        assert_eq!(v6.host, "2001:db8::1");
        assert_eq!(v6.port, 1080);
        assert_eq!(v6.label(), "[2001:db8::1]:1080");

        let bare = parse_proxy_item("2001:db8::2:1080").unwrap();
        assert_eq!(bare.host, "2001:db8::2");
        assert_eq!(bare.port, 1080);

        let cred_v6 = parse_proxy_item("u:p@[2001:db8::3]:9050").unwrap();
        assert_eq!(cred_v6.label(), "[2001:db8::3]:9050");
        assert_eq!(cred_v6.user, "u");

        assert!(parse_proxy_item("").is_none());
        assert!(parse_proxy_item("# komentar").is_none());
        assert!(parse_proxy_item("host").is_none());
        assert!(parse_proxy_item("host:0").is_none());
        assert!(parse_proxy_item("host:99999").is_none());
        assert!(parse_proxy_item("host:abc").is_none());
        assert!(parse_proxy_item("ftp://host:21").is_none());
        assert!(parse_proxy_item(":8080").is_none());
    }

    #[test]
    fn parses_lists_with_separators_comments_and_limit() {
        let raw = "a:1, b:2; c:3\n# komentar\nd:4 # bukan komentar\ne:5";
        let entries = parse_proxy_entries(raw);
        let labels: Vec<String> = entries.iter().map(ProxyEntry::label).collect();
        assert!(labels.contains(&"a:1".into()));
        assert!(labels.contains(&"b:2".into()));
        assert!(labels.contains(&"c:3".into()));
        assert!(labels.contains(&"d:4".into()));
        assert!(!labels.iter().any(|l| l.contains('#')));
        assert!(has_valid_proxy("x:1234"));
        assert!(!has_valid_proxy("bukan proxy"));
        assert_eq!(parse_proxy_list("a:1 b:2"), vec!["a:1", "b:2"]);

        let mut big = String::new();
        for i in 0..6000 {
            big.push_str(&format!("h{}:{}\n", i, 1000 + (i % 5000)));
        }
        assert_eq!(parse_proxy_entries(&big).len(), MAX_PROXIES);
    }

    #[test]
    fn labels_never_contain_passwords() {
        let entries = parse_proxy_entries("u:secret@host:1 h:2:user:pass");
        for e in &entries {
            assert!(!e.label().contains("secret"));
            assert!(!e.label().contains("pass"));
        }
        assert_eq!(normalize_type("HTTP"), ProxyKind::Http);
        assert_eq!(normalize_type("aneh"), ProxyKind::Socks5);
    }
}
