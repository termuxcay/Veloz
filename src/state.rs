use std::sync::Arc;

use tokio::sync::Semaphore;

use crate::config;
use crate::core::cache::MetaCache;
use crate::core::jobs::JobManager;
use crate::core::ratelimit::RateLimiter;

#[derive(Clone, Debug)]
pub struct EngineInfo {
    pub yt_dlp: Option<String>,
    pub ffmpeg: bool,
}

pub struct AppState {
    pub cache: MetaCache,
    pub jobs: JobManager,
    pub limiter: RateLimiter,
    pub engine: EngineInfo,
    pub extract_sem: Arc<Semaphore>,
}

pub type SharedState = Arc<AppState>;

impl AppState {
    pub fn new(engine: EngineInfo) -> SharedState {
        Arc::new(Self {
            cache: MetaCache::new(),
            jobs: JobManager::new(),
            limiter: RateLimiter::new(),
            engine,
            extract_sem: Arc::new(Semaphore::new(config::MAX_CONCURRENT_EXTRACTS)),
        })
    }
}
