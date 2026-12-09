use std::io;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;

pub const MIN_PART: u64 = 1 << 20; // 1 MiB
pub const MAX_PART: u64 = 32 << 20; // 32 MiB
const MIN_SPLIT: u64 = 4 << 20; // never split below 4 MiB remaining

pub fn chunk_size(total: u64, threads: u8) -> u64 {
    let workers = threads.clamp(1, 32) as u64;
    let ideal = total / (workers * 8).max(1);
    ideal.clamp(MIN_PART, MAX_PART).min(total.max(1))
}

/// Initial plan: roughly 8 parts per worker so live reconfiguration has slack.
pub fn plan(total: u64, threads: u8) -> Vec<(u64, u64)> {
    if total == 0 {
        return Vec::new();
    }
    let size = chunk_size(total, threads);
    let mut out = Vec::new();
    let mut start = 0;
    while start < total {
        let end = (start + size).min(total);
        out.push((start, end));
        start = end;
    }
    out
}

pub fn part_file(dir: &Path, start: u64) -> PathBuf {
    dir.join(format!("part-{start:016x}.part"))
}

/// Raw part files as (start, length). Sorted by start.
pub async fn scan_files(dir: &Path) -> io::Result<Vec<(u64, u64)>> {
    let mut files = Vec::new();
    let mut rd = match fs::read_dir(dir).await {
        Ok(rd) => rd,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(files),
        Err(e) => return Err(e),
    };
    while let Some(entry) = rd.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(hex) = name
            .strip_prefix("part-")
            .and_then(|s| s.strip_suffix(".part"))
        else {
            continue;
        };
        let Ok(start) = u64::from_str_radix(hex, 16) else {
            continue;
        };
        let len = entry.metadata().await?.len();
        if len > 0 {
            files.push((start, len));
        }
    }
    files.sort_unstable_by_key(|(start, _)| *start);
    Ok(files)
}

/// Merge adjacent/overlapping (start, length) into covered (start, end) intervals.
pub fn coverage(files: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for &(start, len) in files {
        if len == 0 {
            continue;
        }
        let end = start.saturating_add(len);
        match out.last_mut() {
            Some(last) if start <= last.1 => {
                if end > last.1 {
                    last.1 = end;
                }
            }
            _ => out.push((start, end)),
        }
    }
    out
}

pub fn covered_bytes(covered: &[(u64, u64)]) -> u64 {
    covered.iter().map(|(s, e)| e.saturating_sub(*s)).sum()
}

/// Uncovered ranges, split into pieces no larger than `max_len` for balancing.
pub fn gaps(covered: &[(u64, u64)], total: u64, max_len: u64) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut pos = 0u64;
    for &(start, end) in covered {
        if start > pos {
            split_into(&mut out, pos, start.min(total), max_len);
        }
        pos = pos.max(end).min(total);
        if pos >= total {
            break;
        }
    }
    if pos < total {
        split_into(&mut out, pos, total, max_len);
    }
    out
}

fn split_into(out: &mut Vec<(u64, u64)>, start: u64, end: u64, max_len: u64) {
    let max_len = max_len.max(1);
    let mut pos = start;
    while pos < end {
        let next = (pos + max_len).min(end);
        out.push((pos, next));
        pos = next;
    }
}

/// Concatenate all part files in order into the final path, then remove the part dir.
pub async fn merge(dir: &Path, final_path: &Path, total: u64) -> io::Result<()> {
    let files = scan_files(dir).await?;
    let covered = coverage(&files);
    if covered.len() != 1 || covered[0] != (0, total) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "temporary parts do not cover the whole file",
        ));
    }

    let mut tmp_os = final_path.as_os_str().to_owned();
    tmp_os.push(".sdm-merge");
    let tmp_path = PathBuf::from(tmp_os);
    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent).await?;
    }

    let mut out = fs::File::create(&tmp_path).await?;
    let mut expected = 0u64;
    for (start, len) in &files {
        if *start != expected {
            let _ = fs::remove_file(&tmp_path).await;
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("part gap at {expected} (found {start})"),
            ));
        }
        let mut part = fs::File::open(part_file(dir, *start)).await?;
        tokio::io::copy(&mut part, &mut out).await?;
        expected += len;
    }
    out.flush().await?;
    out.sync_all().await?;
    drop(out);

    if expected != total {
        let _ = fs::remove_file(&tmp_path).await;
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("merged size {expected} != {total}"),
        ));
    }
    if final_path.exists() {
        let _ = fs::remove_file(final_path).await;
    }
    fs::rename(&tmp_path, final_path).await?;
    let _ = fs::remove_dir_all(dir).await;
    Ok(())
}

pub async fn remove_parts(dir: &Path) {
    let _ = fs::remove_dir_all(dir).await;
}

pub fn can_split(remaining: u64) -> bool {
    remaining >= MIN_SPLIT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_covers_exactly() {
        let parts = plan(10 * 1024 * 1024 + 7, 8);
        assert_eq!(parts.first().unwrap().0, 0);
        assert_eq!(parts.last().unwrap().1, 10 * 1024 * 1024 + 7);
        for w in parts.windows(2) {
            assert_eq!(w[0].1, w[1].0);
        }
    }

    #[test]
    fn tiny_file_is_single_part() {
        assert_eq!(plan(100, 32), vec![(0, 100)]);
    }

    #[test]
    fn coverage_and_gaps() {
        let covered = coverage(&[(0, 3 << 20), (4 << 20, 1 << 20)]);
        assert_eq!(covered, vec![(0, 3 << 20), (4 << 20, 5 << 20)]);
        let holes = gaps(&covered, 6 << 20, 1 << 20);
        assert_eq!(holes, vec![(3 << 20, 4 << 20), (5 << 20, 6 << 20)]);
        assert_eq!(covered_bytes(&covered), 4 << 20);
    }

    #[tokio::test]
    async fn scan_reads_offsets_from_names() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(part_file(dir.path(), 0), b"abc")
            .await
            .unwrap();
        tokio::fs::write(part_file(dir.path(), 16), b"de")
            .await
            .unwrap();
        let files = scan_files(dir.path()).await.unwrap();
        assert_eq!(files, vec![(0, 3), (16, 2)]);
        assert_eq!(coverage(&files), vec![(0, 3), (16, 18)]);
    }

    #[tokio::test]
    async fn merge_concatenates_in_start_order() {
        let dir = tempfile::tempdir().unwrap();
        let parts = dir.path().join("x.sdm-part");
        tokio::fs::create_dir_all(&parts).await.unwrap();
        tokio::fs::write(part_file(&parts, 0), b"hello")
            .await
            .unwrap();
        tokio::fs::write(part_file(&parts, 5), b"world")
            .await
            .unwrap();
        let out = dir.path().join("x.bin");
        merge(&parts, &out, 10).await.unwrap();
        assert_eq!(tokio::fs::read(&out).await.unwrap(), b"helloworld");
        assert!(!parts.exists());
    }
}
