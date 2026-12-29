use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Default)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<Uuid, VecDeque<Instant>>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks the sliding 60-second window for `agent_id`.
    /// Returns `Ok(())` and records the request if within `limit_rpm`,
    /// otherwise returns `Err(retry_after_secs)`.
    pub fn check_and_record(&self, agent_id: Uuid, limit_rpm: i32) -> Result<(), u64> {
        let now = Instant::now();
        self.check_and_record_at(agent_id, limit_rpm, now)
    }

    fn check_and_record_at(
        &self,
        agent_id: Uuid,
        limit_rpm: i32,
        now: Instant,
    ) -> Result<(), u64> {
        let limit = limit_rpm.max(1) as usize;
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let queue = map.entry(agent_id).or_default();

        while let Some(&front) = queue.front() {
            if now.duration_since(front) >= WINDOW {
                queue.pop_front();
            } else {
                break;
            }
        }

        if queue.len() >= limit {
            let oldest = *queue.front().expect("queue is non-empty when at limit");
            let remaining = WINDOW.saturating_sub(now.duration_since(oldest));
            let retry_after = remaining.as_secs().max(1);
            return Err(retry_after);
        }

        queue.push_back(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_rpm_and_resets_after_window() {
        let limiter = RateLimiter::new();
        let agent_id = Uuid::new_v4();
        let start = Instant::now();

        assert!(limiter.check_and_record_at(agent_id, 2, start).is_ok());
        assert!(limiter
            .check_and_record_at(agent_id, 2, start + Duration::from_secs(10))
            .is_ok());

        let err = limiter
            .check_and_record_at(agent_id, 2, start + Duration::from_secs(20))
            .expect_err("third call should be rate limited");
        assert!(err >= 1 && err <= 60);

        // Once 60s have passed since the first call, one slot frees up.
        assert!(limiter
            .check_and_record_at(agent_id, 2, start + Duration::from_secs(61))
            .is_ok());
    }
}
