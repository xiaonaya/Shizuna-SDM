use percent_encoding::percent_decode_str;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Windows-safe basename. Never returns a path: separators are stripped first.
pub fn sanitize_filename(input: &str) -> String {
    let base = input.rsplit(['/', '\\']).next().unwrap_or(input).trim();
    let mut out = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let mut s = out
        .trim()
        .trim_end_matches(|c| c == '.' || c == ' ')
        .to_string();
    if s.is_empty() {
        s = "download".to_string();
    }
    let stem = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        s = format!("_{s}");
    }
    if s.chars().count() > 180 {
        let ext = Path::new(&s)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        let keep = 180usize.saturating_sub(ext.chars().count());
        let head: String = s.chars().take(keep).collect();
        s = format!("{}{}", head.trim_end_matches(['.', ' ']), ext);
    }
    s
}

pub fn part_dir_for(final_path: &Path) -> PathBuf {
    let name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "download".to_string());
    final_path.with_file_name(format!(".{name}.sdm-part"))
}

/// Pick a non-colliding destination; also avoids overwriting an unfinished part dir.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let safe = sanitize_filename(name);
    let mut candidate = dir.join(&safe);
    if !candidate.exists() && !part_dir_for(&candidate).exists() {
        return candidate;
    }
    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|s| s.to_str());
    for i in 1..1000 {
        let file = match ext {
            Some(ext) => format!("{stem} ({i}).{ext}"),
            None => format!("{stem} ({i})"),
        };
        candidate = dir.join(file);
        if !candidate.exists() && !part_dir_for(&candidate).exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-{}", now_ms()))
}

pub fn domain_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn filename_from_url(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let last = parsed.path_segments()?.filter(|s| !s.is_empty()).last()?;
    let decoded = percent_decode_str(last).decode_utf8_lossy().to_string();
    if decoded.is_empty() {
        None
    } else {
        Some(decoded)
    }
}

pub fn filename_from_content_disposition(value: &str) -> Option<String> {
    for raw in value.split(';') {
        let seg = raw.trim();
        let lower = seg.to_ascii_lowercase();
        if let Some(rest) = lower
            .strip_prefix("filename*=")
            .map(|_| &seg["filename*=".len()..])
        {
            let rest = rest.trim();
            let encoded = rest.splitn(3, '\'').nth(2).unwrap_or(rest);
            let decoded = percent_decode_str(encoded).decode_utf8_lossy().to_string();
            let decoded = decoded.trim_matches('"').trim().to_string();
            if !decoded.is_empty() {
                return Some(decoded);
            }
        } else if lower.starts_with("filename=") {
            let rest = seg["filename=".len()..].trim();
            let val = rest.trim_matches('"').trim().to_string();
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    None
}

pub fn parse_content_range_total(value: &str) -> Option<u64> {
    value.rsplit('/').next()?.trim().parse::<u64>().ok()
}

pub fn truncate_middle(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max || max < 8 {
        return s.to_string();
    }
    let tail_len = max / 2;
    let head_len = max.saturating_sub(1).saturating_sub(tail_len);
    let head: String = s.chars().take(head_len).collect();
    let tail: String = s.chars().skip(count - tail_len).collect::<String>();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_windows_paths() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename(r"C:\temp\a<b>.zip"), "a_b_.zip");
        assert_eq!(sanitize_filename("CON"), "_CON");
        assert_eq!(sanitize_filename("name. "), "name");
        assert_eq!(sanitize_filename("   "), "download");
    }

    #[test]
    fn parses_disposition() {
        assert_eq!(
            filename_from_content_disposition("attachment; filename=\"a b.zip\""),
            Some("a b.zip".into())
        );
        assert_eq!(
            filename_from_content_disposition(
                "attachment; filename*=UTF-8''%E6%B5%8B%E8%AF%95.zip"
            ),
            Some("测试.zip".into())
        );
    }

    #[test]
    fn parses_range_total() {
        assert_eq!(parse_content_range_total("bytes 0-0/12345"), Some(12345));
        assert_eq!(parse_content_range_total("bytes */99"), Some(99));
        assert_eq!(parse_content_range_total("garbage"), None);
    }

    #[test]
    fn truncates_middle() {
        assert_eq!(truncate_middle("abcdefghijklmnop", 10).chars().count(), 10);
    }
}
