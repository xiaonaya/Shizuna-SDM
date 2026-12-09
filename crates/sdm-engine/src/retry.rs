use reqwest::header::HeaderMap;
use std::time::Duration;

/// Exponential backoff with a small deterministic jitter: 400ms, 800ms, 1.6s, ... capped at 15s.
pub fn backoff(attempt: u32) -> Duration {
    let exp = attempt.min(6);
    let ms = (400u64 << exp).min(15_000);
    let jitter = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0))
        % 250;
    Duration::from_millis(ms + jitter)
}

/// Honor Retry-After (seconds only), capped at 30s.
pub fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;
    let secs: u64 = value.trim().parse().ok()?;
    Some(Duration::from_secs(secs.min(30)))
}
