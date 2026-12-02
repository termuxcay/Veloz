//! rate limit: token bucket por IP e classe de rota, em memoria.
use std::net::IpAddr;
use std::time::Instant;

use dashmap::DashMap;

use crate::config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RateClass {
    Api,
    Detect,
    Heavy,
}

impl RateClass {
    pub fn limits(self) -> (u32, u64) {
        match self {
            RateClass::Api => config::RATE_API,
            RateClass::Detect => config::RATE_DETECT,
            RateClass::Heavy => config::RATE_HEAVY,
        }
    }
}

pub fn class_for_path(path: &str) -> RateClass {
    if path.ends_with("/detect") {
        RateClass::Detect
    } else if path.ends_with("/extract") || path.ends_with("/download") {
        RateClass::Heavy
    } else {
        RateClass::Api
    }
}

struct Bucket {
    tokens: f64,
    last: Instant,
}

pub struct RateLimiter {
    buckets: DashMap<(IpAddr, RateClass), std::sync::Mutex<Bucket>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: DashMap::new(),
        }
    }

    /// consome 1 token; Err(()) se estourou o limite
    pub fn check(&self, ip: IpAddr, class: RateClass) -> Result<(), ()> {
        let (burst, refill_per_sec) = class.limits();
        let burst = burst as f64;
        let refill = refill_per_sec as f64;
        let now = Instant::now();

        let cell = self.buckets.entry((ip, class)).or_insert_with(|| {
            std::sync::Mutex::new(Bucket {
                tokens: burst,
                last: now,
            })
        });
        let mut b = cell.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = now.duration_since(b.last).as_secs_f64();
        b.tokens = (b.tokens + elapsed * refill).min(burst);
        b.last = now;
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            Ok(())
        } else {
            Err(())
        }
    }

    /// remove buckets parados (chamado no cleanup)
    pub fn sweep(&self) {
        let idle = std::time::Duration::from_secs(1800);
        let now = Instant::now();
        self.buckets.retain(|_, cell| {
            let b = cell.get_mut().unwrap_or_else(|e| e.into_inner());
            now.duration_since(b.last) < idle
        });
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn classes_have_independent_buckets() {
        let rl = RateLimiter::new();
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        for _ in 0..config::RATE_HEAVY.0 {
            assert!(rl.check(ip, RateClass::Heavy).is_ok());
        }
        assert!(rl.check(ip, RateClass::Heavy).is_err());
        // Api class must still have full burst available
        assert!(rl.check(ip, RateClass::Api).is_ok());
        assert!(rl.check(ip, RateClass::Detect).is_ok());
    }

    #[test]
    fn path_classification() {
        assert_eq!(class_for_path("/api/detect"), RateClass::Detect);
        assert_eq!(class_for_path("/api/extract"), RateClass::Heavy);
        assert_eq!(class_for_path("/api/download"), RateClass::Heavy);
        assert_eq!(class_for_path("/api/health"), RateClass::Api);
        assert_eq!(class_for_path("/api/jobs/123"), RateClass::Api);
    }
}
