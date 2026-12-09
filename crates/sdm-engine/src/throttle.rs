use parking_lot::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

struct State {
    rate: Option<u64>,
    tokens: f64,
    capacity: f64,
    last: Instant,
}

/// Global byte-per-second limiter shared by every worker of every task.
pub struct TokenBucket {
    state: Mutex<State>,
    notify: Notify,
}

impl TokenBucket {
    pub fn new(rate: Option<u64>) -> Self {
        let capacity = capacity_for(rate);
        Self {
            state: Mutex::new(State {
                rate,
                tokens: capacity,
                capacity,
                last: Instant::now(),
            }),
            notify: Notify::new(),
        }
    }

    pub fn set_rate(&self, rate: Option<u64>) {
        let capacity = capacity_for(rate);
        let mut state = self.state.lock();
        state.rate = rate;
        state.capacity = capacity;
        state.tokens = capacity;
        state.last = Instant::now();
        drop(state);
        self.notify.notify_waiters();
    }

    pub fn rate(&self) -> Option<u64> {
        self.state.lock().rate
    }

    /// Returns false if cancelled while waiting.
    pub async fn acquire(&self, bytes: u64, cancel: &CancellationToken) -> bool {
        let mut left = bytes as f64;
        while left > 0.0 {
            let mut wait = Duration::ZERO;
            let done = {
                let mut state = self.state.lock();
                let Some(rate) = state.rate else {
                    return true;
                };
                let now = Instant::now();
                let elapsed = now.duration_since(state.last).as_secs_f64();
                state.last = now;
                state.tokens = (state.tokens + elapsed * rate as f64).min(state.capacity);

                // Consume at most one bucket capacity per pass so a single huge
                // network read can never deadlock against the burst ceiling.
                let want = left.min(state.capacity.max(1.0));
                if state.tokens >= want {
                    state.tokens -= want;
                    left -= want;
                    left <= 0.0
                } else {
                    let need = want - state.tokens;
                    let secs = (need / rate.max(1) as f64).clamp(0.002, 0.200);
                    wait = Duration::from_secs_f64(secs);
                    false
                }
            };
            if done {
                return true;
            }
            if wait > Duration::ZERO {
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = cancel.cancelled() => return false,
                }
            }
        }
        true
    }
}

fn capacity_for(rate: Option<u64>) -> f64 {
    match rate {
        Some(r) if r > 0 => (r as f64 / 4.0).clamp(1_024.0, 4.0 * 1024.0 * 1024.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unlimited_is_instant() {
        let bucket = TokenBucket::new(None);
        let token = CancellationToken::new();
        let start = Instant::now();
        assert!(bucket.acquire(10 << 20, &token).await);
        assert!(start.elapsed() < Duration::from_millis(50));
    }

    #[tokio::test]
    async fn cancelled_wait_returns_false() {
        let bucket = TokenBucket::new(Some(1));
        let token = CancellationToken::new();
        token.cancel();
        assert!(!bucket.acquire(1 << 20, &token).await);
    }
}
