//! Pembantu waktu dan format.

use chrono::{DateTime, Local, TimeZone};

pub fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

#[allow(dead_code)]
pub fn now_ts_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Format stempel waktu Unix dalam zona waktu lokal. `ts <= 0` menjadi "-".
pub fn format_epoch(ts: i64, fmt: &str) -> String {
    if ts <= 0 {
        return "-".into();
    }
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format(fmt).to_string(),
        None => "-".into(),
    }
}

/// Waktu ringkas: jam bila hari ini, tanggal dan jam bila bukan.
pub fn format_short_time(ts: i64) -> String {
    if ts <= 0 {
        return "-".into();
    }
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => {
            let now: DateTime<Local> = Local::now();
            if dt.date_naive() == now.date_naive() {
                dt.format("%H:%M").to_string()
            } else {
                dt.format("%d/%m %H:%M").to_string()
            }
        }
        None => "-".into(),
    }
}

#[allow(dead_code)]
pub fn format_clock(ts: i64) -> String {
    format_epoch(ts, "%H:%M:%S")
}

/// Format ukuran file dalam KB dengan satu desimal (minimal 0.1 KB).
pub fn format_kb(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    format!("{kb:.1}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_invalid_timestamps() {
        assert_eq!(format_epoch(0, "%H:%M"), "-");
        assert_eq!(format_epoch(-5, "%H:%M"), "-");
        assert_eq!(format_short_time(0), "-");
    }

    #[test]
    fn formats_known_timestamp_in_local_zone() {
        let dt: DateTime<Local> = Local.timestamp_opt(1_700_000_000, 0).single().unwrap();
        assert_eq!(
            format_epoch(1_700_000_000, "%Y-%m-%d %H:%M"),
            dt.format("%Y-%m-%d %H:%M").to_string()
        );
        assert_eq!(format_kb(1536), "1.5");
    }
}
