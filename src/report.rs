//! Laporan diagnostik lokal: validasi path dan penulis ZIP stored (tanpa kompresi).

use chrono::{DateTime, Datelike, Local, Timelike};
use std::path::{Path, PathBuf};

/// Isi laporan yang dikumpulkan backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportData {
    pub doctor_txt: String,
    pub state_json: String,
    pub guard_log: String,
    pub system_txt: String,
    pub app_txt: String,
    pub egress_txt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportEntry {
    pub name: &'static str,
    pub data: Vec<u8>,
}

pub const FILE_DOCTOR: &str = "doctor.txt";
pub const FILE_STATE: &str = "state.json";
pub const FILE_GUARD_LOG: &str = "guard.log";
pub const FILE_SYSTEM: &str = "system.txt";
pub const FILE_APP: &str = "app.txt";
pub const FILE_EGRESS: &str = "egress.txt";

/// Susun daftar file laporan dalam urutan tetap.
pub fn build_entries(data: &ReportData) -> Vec<ReportEntry> {
    vec![
        ReportEntry {
            name: FILE_DOCTOR,
            data: data.doctor_txt.as_bytes().to_vec(),
        },
        ReportEntry {
            name: FILE_STATE,
            data: data.state_json.as_bytes().to_vec(),
        },
        ReportEntry {
            name: FILE_GUARD_LOG,
            data: data.guard_log.as_bytes().to_vec(),
        },
        ReportEntry {
            name: FILE_SYSTEM,
            data: data.system_txt.as_bytes().to_vec(),
        },
        ReportEntry {
            name: FILE_APP,
            data: data.app_txt.as_bytes().to_vec(),
        },
        ReportEntry {
            name: FILE_EGRESS,
            data: data.egress_txt.as_bytes().to_vec(),
        },
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportPathError {
    Empty,
    NotZip,
    ParentMissing(String),
    ParentNotDir(String),
    Exists(String),
}

fn expand_tilde(input: &str, home: &Path) -> String {
    let trimmed = input.trim();
    if trimmed == "~" {
        return home.display().to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home.join(rest).display().to_string();
    }
    trimmed.to_string()
}

/// Validasi tujuan laporan sebelum operasi dijalankan.
pub fn validate_report_path(input: &str, home: &Path) -> Result<PathBuf, ReportPathError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ReportPathError::Empty);
    }
    let expanded = expand_tilde(trimmed, home);
    let path = PathBuf::from(&expanded);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if file_name.is_empty()
        || !file_name.to_ascii_lowercase().ends_with(".zip")
        || file_name.eq_ignore_ascii_case(".zip")
    {
        return Err(ReportPathError::NotZip);
    }
    let Some(parent) = path.parent() else {
        return Err(ReportPathError::ParentMissing(".".into()));
    };
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    if !parent.exists() {
        return Err(ReportPathError::ParentMissing(parent.display().to_string()));
    }
    if !parent.is_dir() {
        return Err(ReportPathError::ParentNotDir(parent.display().to_string()));
    }
    if path.exists() {
        return Err(ReportPathError::Exists(path.display().to_string()));
    }
    Ok(path)
}

/// Path bawaan: `~/openhop-report-YYYYMMDD-HHMMSS.zip`.
pub fn default_report_path(home: &Path, now: &DateTime<Local>) -> PathBuf {
    home.join(format!(
        "openhop-report-{}.zip",
        now.format("%Y%m%d-%H%M%S")
    ))
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn dos_datetime(now: &DateTime<Local>) -> (u16, u16) {
    let year = now.year().clamp(1980, 2107) as u16;
    let month = now.month() as u16;
    let day = now.day() as u16;
    let hour = now.hour() as u16;
    let minute = now.minute() as u16;
    let second = now.second() as u16;
    let time = (hour << 11) | (minute << 5) | (second / 2);
    let date = ((year - 1980) << 9) | (month << 5) | day;
    (time, date)
}

/// Penulis ZIP sederhana: metode 0 (stored), flag UTF-8, CRC32.
pub fn build_zip(entries: &[ReportEntry], now: &DateTime<Local>) -> Vec<u8> {
    let (dos_time, dos_date) = dos_datetime(now);
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let name = entry.name.as_bytes();
        let crc = crc32(&entry.data);
        let offset = out.len() as u32;
        // Local file header.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // versi minimum
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // flag: nama UTF-8
        out.extend_from_slice(&0u16.to_le_bytes()); // metode: stored
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name);
        out.extend_from_slice(&entry.data);

        // Central directory header.
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&0x031Eu16.to_le_bytes()); // dibuat oleh Unix, versi 3.0
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&dos_time.to_le_bytes());
        central.extend_from_slice(&dos_date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // komentar
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // atribut internal
        central.extend_from_slice(&0u32.to_le_bytes()); // atribut eksternal
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    // End of central directory.
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Tulis laporan ZIP ke path baru. Tidak pernah menimpa file yang sudah ada.
pub fn write_report_zip(
    path: &Path,
    data: &ReportData,
    now: &DateTime<Local>,
) -> Result<u64, String> {
    let entries = build_entries(data);
    let bytes = build_zip(&entries, now);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                format!("file sudah ada: {}", path.display())
            }
            _ => format!("gagal membuat {}: {e}", path.display()),
        })?;
    use std::io::Write as _;
    file.write_all(&bytes)
        .map_err(|e| format!("gagal menulis {}: {e}", path.display()))?;
    file.flush()
        .map_err(|e| format!("gagal menyimpan {}: {e}", path.display()))?;
    Ok(bytes.len() as u64)
}

/// Pembaca ZIP stored untuk verifikasi test (tidak dipakai di kode produksi).
#[cfg(test)]
pub fn read_zip_for_test(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 30 <= bytes.len()
        && u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) == 0x0403_4b50
    {
        let method = u16::from_le_bytes(bytes[i + 8..i + 10].try_into().unwrap());
        if method != 0 {
            return Err(format!("metode kompresi tidak didukung: {method}"));
        }
        let crc = u32::from_le_bytes(bytes[i + 14..i + 18].try_into().unwrap());
        let comp = u32::from_le_bytes(bytes[i + 18..i + 22].try_into().unwrap()) as usize;
        let uncomp = u32::from_le_bytes(bytes[i + 22..i + 26].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes(bytes[i + 26..i + 28].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(bytes[i + 28..i + 30].try_into().unwrap()) as usize;
        let name_start = i + 30;
        let name_end = name_start + name_len;
        let data_start = name_end + extra_len;
        let data_end = data_start + comp;
        if data_end > bytes.len() {
            return Err("ZIP terpotong".into());
        }
        let name = String::from_utf8(bytes[name_start..name_end].to_vec())
            .map_err(|e| format!("nama tidak valid: {e}"))?;
        let data = bytes[data_start..data_end].to_vec();
        if comp != uncomp {
            return Err("ukuran tidak cocok".into());
        }
        if crc32(&data) != crc {
            return Err(format!("CRC salah untuk {name}"));
        }
        out.push((name, data));
        i = data_end;
    }
    // Pastikan central directory tepat setelah entri terakhir.
    if i + 4 > bytes.len() || u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) != 0x0201_4b50
    {
        return Err("central directory tidak ditemukan".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_data() -> ReportData {
        ReportData {
            doctor_txt: "✓ semua lulus\n".into(),
            state_json: "{\"hops\":1}\n".into(),
            guard_log: "baris log\n".into(),
            system_txt: "os: Test\n".into(),
            app_txt: "version: 0.1.0\n".into(),
            egress_txt: "egress_mode: Warp\n".into(),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "openhop-report-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_ts_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn crc32_known_vectors() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"hello"), 0x3610_A686);
    }

    #[test]
    fn validate_report_path_rules() {
        let home = temp_dir("validate");
        let missing = home.join("tidak-ada");
        assert_eq!(
            validate_report_path("  ", &home),
            Err(ReportPathError::Empty)
        );
        assert_eq!(
            validate_report_path("/tmp/laporan.txt", &home),
            Err(ReportPathError::NotZip)
        );
        assert_eq!(
            validate_report_path("/tmp/.zip", &home),
            Err(ReportPathError::NotZip)
        );
        match validate_report_path(&format!("{}/laporan.zip", missing.display()), &home) {
            Err(ReportPathError::ParentMissing(p)) => assert_eq!(p, missing.display().to_string()),
            other => panic!("seharusnya ParentMissing, dapat {:?}", other),
        }
        let existing = home.join("sudah.zip");
        std::fs::write(&existing, "x").unwrap();
        assert_eq!(
            validate_report_path(&existing.display().to_string(), &home),
            Err(ReportPathError::Exists(existing.display().to_string()))
        );
        let ok = validate_report_path("~/laporan.zip", &home).unwrap();
        assert_eq!(ok, home.join("laporan.zip"));
        let ok = validate_report_path(&format!("{}/laporan.zip", home.display()), &home).unwrap();
        assert_eq!(ok, home.join("laporan.zip"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn default_path_has_timestamp_and_home() {
        use chrono::TimeZone;
        let home = Path::new("/home/u");
        let now = Local.with_ymd_and_hms(2026, 12, 28, 9, 5, 7).unwrap();
        assert_eq!(
            default_report_path(home, &now),
            PathBuf::from("/home/u/openhop-report-20261228-090507.zip")
        );
    }

    /// Pembaca ZIP stored minimal untuk memverifikasi hasil.
    fn read_zip_stored(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut i = 0usize;
        while i + 30 <= bytes.len()
            && u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) == 0x0403_4b50
        {
            let method = u16::from_le_bytes(bytes[i + 8..i + 10].try_into().unwrap());
            assert_eq!(method, 0);
            let crc = u32::from_le_bytes(bytes[i + 14..i + 18].try_into().unwrap());
            let comp = u32::from_le_bytes(bytes[i + 18..i + 22].try_into().unwrap()) as usize;
            let uncomp = u32::from_le_bytes(bytes[i + 22..i + 26].try_into().unwrap()) as usize;
            let name_len = u16::from_le_bytes(bytes[i + 26..i + 28].try_into().unwrap()) as usize;
            let extra_len = u16::from_le_bytes(bytes[i + 28..i + 30].try_into().unwrap()) as usize;
            let name_start = i + 30;
            let name =
                String::from_utf8(bytes[name_start..name_start + name_len].to_vec()).unwrap();
            let data_start = name_start + name_len + extra_len;
            let data = bytes[data_start..data_start + comp].to_vec();
            assert_eq!(comp, uncomp);
            assert_eq!(crc32(&data), crc, "CRC salah untuk {name}");
            out.push((name, data));
            i = data_start + comp;
        }
        out
    }

    #[test]
    fn zip_contains_all_report_files_and_is_valid() {
        use chrono::TimeZone;
        let now = Local.with_ymd_and_hms(2026, 12, 28, 9, 5, 7).unwrap();
        let data = sample_data();
        let entries = build_entries(&data);
        assert_eq!(
            entries.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec![
                FILE_DOCTOR,
                FILE_STATE,
                FILE_GUARD_LOG,
                FILE_SYSTEM,
                FILE_APP,
                FILE_EGRESS
            ]
        );
        let bytes = build_zip(&entries, &now);
        // EOCD di akhir file.
        let eocd = &bytes[bytes.len() - 22..];
        assert_eq!(&eocd[..4], &0x0605_4b50u32.to_le_bytes());
        assert_eq!(u16::from_le_bytes(eocd[10..12].try_into().unwrap()), 6);
        let parsed = read_zip_stored(&bytes);
        assert_eq!(parsed.len(), 6);
        assert_eq!(parsed[0].0, "doctor.txt");
        assert_eq!(parsed[0].1, sample_data().doctor_txt.as_bytes());
        assert_eq!(parsed[1].0, "state.json");
        assert_eq!(parsed[2].0, "guard.log");
        assert_eq!(parsed[3].0, "system.txt");
        assert_eq!(parsed[4].0, "app.txt");
        assert_eq!(parsed[4].1, sample_data().app_txt.as_bytes());
        assert_eq!(parsed[5].0, "egress.txt");
        assert_eq!(parsed[5].1, sample_data().egress_txt.as_bytes());

        // Central directory menunjuk offset local header yang benar.
        let cd_offset = u32::from_le_bytes(eocd[16..20].try_into().unwrap()) as usize;
        assert_eq!(
            &bytes[cd_offset..cd_offset + 4],
            &0x0201_4b50u32.to_le_bytes()
        );
        // Panjang nama file entri pertama ("doctor.txt") = 10, di offset 28 header central.
        assert_eq!(
            u16::from_le_bytes(bytes[cd_offset + 28..cd_offset + 30].try_into().unwrap()),
            10
        );
        assert_eq!(&bytes[cd_offset + 46..cd_offset + 56], b"doctor.txt");
    }

    #[test]
    fn write_report_never_overwrites() {
        use chrono::TimeZone;
        let dir = temp_dir("write");
        let path = dir.join("laporan.zip");
        let now = Local.with_ymd_and_hms(2026, 12, 28, 9, 5, 7).unwrap();
        let size = write_report_zip(&path, &sample_data(), &now).unwrap();
        assert!(size > 22);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.len() as u64, size);
        let entries = read_zip_stored(&bytes);
        assert_eq!(entries.len(), 6);
        assert_eq!(entries.last().map(|(n, _)| n.as_str()), Some(FILE_EGRESS));
        let err = write_report_zip(&path, &sample_data(), &now).unwrap_err();
        assert!(err.contains("sudah ada"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
