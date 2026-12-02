//! Tunables. Um lugar so pra mexer.
use std::path::PathBuf;
use std::time::Duration;

// --- concorrencia ---
pub const MAX_CONCURRENT_DOWNLOADS: usize = 3;
pub const MAX_CONCURRENT_EXTRACTS: usize = 8;

// --- tempos ---
pub const EXTRACT_TIMEOUT: Duration = Duration::from_secs(45);
pub const CACHE_TTL: Duration = Duration::from_secs(300);
pub const CACHE_MAX: u64 = 500;
pub const JOB_TTL: Duration = Duration::from_secs(1800);
pub const CLEANUP_INTERVAL: Duration = Duration::from_secs(600);

// --- limites de abuso: (classe, rajada, recarga por segundo) ---
pub const RATE_API: (u32, u64) = (120, 2); // geral
pub const RATE_DETECT: (u32, u64) = (60, 1); // deteccao (barata)
pub const RATE_HEAVY: (u32, u64) = (8, 1); // extract/download (caro)

// --- limites do yt-dlp ---
pub const PLAYLIST_CAP: usize = 60; // itens maximos por album/playlist

pub fn bind_addr() -> String {
    // 8181: 8080 ja pode estar ocupado por outro servico local (localhost cairia nele)
    std::env::var("VELOZ_ADDR").unwrap_or_else(|_| "0.0.0.0:8181".into())
}

pub fn downloads_dir() -> PathBuf {
    std::env::var("VELOZ_DOWNLOADS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("downloads"))
}

pub fn static_dir() -> PathBuf {
    if let Ok(d) = std::env::var("VELOZ_STATIC") {
        return PathBuf::from(d);
    }
    let mut candidates: Vec<PathBuf> = vec![PathBuf::from("static")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("static"));
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static"));
    candidates
        .into_iter()
        .find(|p| p.join("index.html").exists())
        .unwrap_or_else(|| PathBuf::from("static"))
}
