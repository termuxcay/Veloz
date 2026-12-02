//! cache TTL de extracoes (evita re-rodar yt-dlp na mesma URL)
use std::sync::Arc;

use moka::future::Cache;

use crate::config;
use crate::core::model::MediaInfo;

pub struct MetaCache {
    inner: Cache<String, Arc<MediaInfo>>,
}

impl MetaCache {
    pub fn new() -> Self {
        Self {
            inner: Cache::builder()
                .max_capacity(config::CACHE_MAX)
                .time_to_live(config::CACHE_TTL)
                .build(),
        }
    }

    pub async fn get(&self, key: &str) -> Option<Arc<MediaInfo>> {
        self.inner.get(key).await
    }

    pub async fn put(&self, key: String, value: Arc<MediaInfo>) {
        self.inner.insert(key, value).await;
    }
}

impl Default for MetaCache {
    fn default() -> Self {
        Self::new()
    }
}
