//! fila de jobs: semaforo de concorrencia, progresso real, cancelamento,
//! coleta de arquivos e zip de album.
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use dashmap::DashMap;
use serde::Serialize;
use tokio::io::AsyncBufReadExt;
use tokio::task::AbortHandle;
use uuid::Uuid;

use crate::config;
use crate::core::downloader::{self, PROGRESS_PREFIX};
use crate::core::extractor::friendly_engine_error;
use crate::core::model::{FormatKind, PlatformInfo};
use crate::error::AppError;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Progress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub speed_bps: Option<u64>,
    pub eta_s: Option<u64>,
    pub percent: Option<f64>,
    pub phase: u32,
    pub stage: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug)]
pub enum JobState {
    Queued,
    Running(Progress),
    Done(Vec<FileEntry>),
    Failed(String),
    Canceled,
}

pub struct Job {
    pub id: String,
    pub url: String,
    pub format_id: String,
    pub format_label: String,
    pub kind: FormatKind,
    pub platform: PlatformInfo,
    pub title: String,
    pub thumbnail: Option<String>,
    pub dir: PathBuf,
    pub allow_playlist: bool,
    pub extra_args: Vec<String>,
    pub created_at: Instant,
    pub state: RwLock<JobState>,
    abort: RwLock<Option<AbortHandle>>,
}

#[derive(Serialize)]
pub struct JobView {
    pub id: String,
    pub url: String,
    pub title: String,
    pub platform: PlatformInfo,
    pub format_label: String,
    pub kind: FormatKind,
    pub status: String,
    pub progress: Option<Progress>,
    pub files: Vec<FileEntry>,
    pub error: Option<String>,
    pub thumbnail: Option<String>,
}

impl Job {
    pub fn view(&self) -> JobView {
        let st = self.state.read().unwrap();
        let (status, progress, files, error) = match &*st {
            JobState::Queued => ("queued".into(), None, Vec::new(), None),
            JobState::Running(p) => ("running".into(), Some(p.clone()), Vec::new(), None),
            JobState::Done(f) => ("done".into(), None, f.clone(), None),
            JobState::Failed(m) => ("failed".into(), None, Vec::new(), Some(m.clone())),
            JobState::Canceled => ("canceled".into(), None, Vec::new(), None),
        };
        JobView {
            id: self.id.clone(),
            url: self.url.clone(),
            title: self.title.clone(),
            platform: self.platform.clone(),
            format_label: self.format_label.clone(),
            kind: self.kind,
            status,
            progress,
            files,
            error,
            thumbnail: self.thumbnail.clone(),
        }
    }

    pub fn cancel(&self) {
        let mut st = self.state.write().unwrap();
        match &*st {
            JobState::Queued | JobState::Running(_) => {
                *st = JobState::Canceled;
                drop(st);
                if let Some(h) = self.abort.read().unwrap().as_ref() {
                    h.abort(); // kill_on_drop mata o yt-dlp junto
                }
            }
            _ => {}
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(
            *self.state.read().unwrap(),
            JobState::Done(_) | JobState::Failed(_) | JobState::Canceled
        )
    }

    fn set_terminal(&self, next: JobState) {
        let mut st = self.state.write().unwrap();
        if matches!(*st, JobState::Canceled) {
            return; // cancelado por fora: nao sobrescreve
        }
        *st = next;
    }
}

pub struct NewJob {
    pub url: String,
    pub format_id: String,
    pub format_label: String,
    pub kind: FormatKind,
    pub platform: PlatformInfo,
    pub title: String,
    pub thumbnail: Option<String>,
    pub allow_playlist: bool,
    pub extra_args: Vec<String>,
}

pub struct JobManager {
    pub jobs: DashMap<String, Arc<Job>>,
    pub downloads: Arc<tokio::sync::Semaphore>,
}

impl JobManager {
    pub fn new() -> Self {
        Self {
            jobs: DashMap::new(),
            downloads: Arc::new(tokio::sync::Semaphore::new(
                config::MAX_CONCURRENT_DOWNLOADS,
            )),
        }
    }

    pub fn get(&self, id: &str) -> Result<Arc<Job>, AppError> {
        self.jobs.get(id).map(|e| e.clone()).ok_or(AppError::JobNotFound)
    }

    pub fn start(&self, req: NewJob) -> Result<Arc<Job>, AppError> {
        let id = Uuid::new_v4().to_string();
        let dir = config::downloads_dir().join(&id);
        std::fs::create_dir_all(&dir)
            .map_err(|e| AppError::Internal(format!("falha ao criar diretorio do job: {e}")))?;

        let job = Arc::new(Job {
            id: id.clone(),
            url: req.url,
            format_id: req.format_id,
            format_label: req.format_label,
            kind: req.kind,
            platform: req.platform,
            title: req.title,
            thumbnail: req.thumbnail,
            dir,
            allow_playlist: req.allow_playlist,
            extra_args: req.extra_args,
            created_at: Instant::now(),
            state: RwLock::new(JobState::Queued),
            abort: RwLock::new(None),
        });

        self.jobs.insert(id, job.clone());

        let sem = self.downloads.clone();
        let j = job.clone();
        let handle = tokio::spawn(async move {
            let _permit = match sem.acquire().await {
                Ok(p) => p,
                Err(_) => return,
            };
            if matches!(*j.state.read().unwrap(), JobState::Canceled) {
                return;
            }
            *j.state.write().unwrap() = JobState::Running(Progress {
                phase: 1,
                ..Default::default()
            });
            let result = run_process(&j).await;
            drop(_permit);
            match result {
                Ok(files) => j.set_terminal(JobState::Done(files)),
                Err(msg) => j.set_terminal(JobState::Failed(msg)),
            }
        });
        *job.abort.write().unwrap() = Some(handle.abort_handle());
        Ok(job)
    }

    pub fn active_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|e| {
                matches!(
                    *e.state.read().unwrap(),
                    JobState::Queued | JobState::Running(_)
                )
            })
            .count()
    }

    pub fn total_count(&self) -> usize {
        self.jobs.len()
    }

    /// expira jobs antigos e seus arquivos
    pub fn cleanup(&self) {
        let now = Instant::now();
        let mut dead: Vec<(String, PathBuf)> = Vec::new();
        self.jobs.retain(|_, job| {
            if now.duration_since(job.created_at) < config::JOB_TTL {
                return true;
            }
            if job.is_terminal() {
                dead.push((job.id.clone(), job.dir.clone()));
                false
            } else {
                true
            }
        });
        for (_, dir) in dead {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

impl Default for JobManager {
    fn default() -> Self {
        Self::new()
    }
}

async fn run_process(job: &Arc<Job>) -> Result<Vec<FileEntry>, String> {
    let mut cmd = downloader::build(
        &job.url,
        &job.format_id,
        &job.dir,
        job.allow_playlist,
        &job.extra_args,
    )
    .map_err(|_| "formato invalido".to_string())?;

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "yt-dlp nao encontrado no PATH".to_string()
        } else {
            format!("falha ao iniciar yt-dlp: {e}")
        }
    })?;

    let stdout = child.stdout.take().ok_or("sem stdout")?;
    let stderr = child.stderr.take().ok_or("sem stderr")?;
    let err_buf: Arc<RwLock<Vec<u8>>> = Arc::new(RwLock::new(Vec::new()));
    {
        let buf = err_buf.clone();
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut stderr = stderr;
            let mut tmp = [0u8; 4096];
            let mut total = 0usize;
            loop {
                match stderr.read(&mut tmp).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        total += n;
                        if total > 64 * 1024 {
                            break; // guarda so o comeco
                        }
                        buf.write().unwrap().extend_from_slice(&tmp[..n]);
                    }
                }
            }
        });
    }

    let mut last_bytes: u64 = 0;
    let mut phase: u32 = 1;
    let mut lines = tokio::io::BufReader::new(stdout).lines();

    loop {
        let line = match lines.next_line().await {
            Ok(Some(l)) => l,
            Ok(None) => break,
            Err(e) => return Err(falha_io(&e)),
        };
        if let Some(rest) = line.strip_prefix(PROGRESS_PREFIX) {
            if let Some(p) = parse_progress(rest, last_bytes, &mut phase) {
                last_bytes = p.downloaded;
                *job.state.write().unwrap() = JobState::Running(p);
            }
        } else if let Some(stage) = detect_stage(&line) {
            let mut st = job.state.write().unwrap();
            if let JobState::Running(ref mut p) = *st {
                p.stage = Some(stage.to_string());
                p.percent = Some(100.0);
                p.speed_bps = None;
                p.eta_s = None;
            }
        }
    }

    let status = child.wait().await.map_err(|e| falha_io(&e))?;
    if !status.success() {
        let raw = String::from_utf8_lossy(&err_buf.read().unwrap()).to_string();
        return Err(friendly_engine_error(&raw));
    }

    collect_files(job).await
}

fn falha_io(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::BrokenPipe {
        "processo interrompido".into()
    } else {
        format!("falha de E/S no processo: {e}")
    }
}

fn detect_stage(line: &str) -> Option<&'static str> {
    if line.starts_with("[Merger]") {
        Some("mesclando vídeo e áudio...")
    } else if line.starts_with("[ExtractAudio]") {
        Some("convertendo áudio...")
    } else if line.starts_with("[Fixup") {
        Some("finalizando arquivo...")
    } else {
        None
    }
}

fn parse_progress(rest: &str, last_bytes: u64, phase: &mut u32) -> Option<Progress> {
    let parts: Vec<&str> = rest.split('|').collect();
    if parts.len() < 5 {
        return None;
    }
    let downloaded = parse_num(parts[0]).unwrap_or(0);
    if downloaded > 0 && downloaded < last_bytes && last_bytes > 0 {
        *phase += 1; // comecou a baixar a proxima stream (audio depois de video)
    }
    let total = parse_num(parts[1]).or_else(|| parse_num(parts[2]));
    let speed_bps = parse_speed(parts[3]);
    let eta_s = parse_num(parts[4]);
    let percent = total.filter(|t| *t > 0).map(|t| {
        ((downloaded as f64 / t as f64) * 100.0).clamp(0.0, 100.0)
    });
    Some(Progress {
        downloaded,
        total,
        speed_bps,
        eta_s,
        percent,
        phase: *phase,
        stage: None,
    })
}

/// aceita "12345", "12345.0", "NA", ""
fn parse_num(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("NA") || s.eq_ignore_ascii_case("None") {
        return None;
    }
    s.parse::<f64>().ok().map(|f| f.max(0.0) as u64)
}

/// aceita "1.23MiB/s", "512KiB/s", "123456", "NA"
fn parse_speed(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("NA") || s.eq_ignore_ascii_case("None") {
        return None;
    }
    let num_end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(s.len());
    let (num, unit) = s.split_at(num_end);
    let value: f64 = num.parse().ok()?;
    let unit = unit.trim_start_matches("/s").trim();
    let mult = if unit.starts_with('G') {
        1024.0 * 1024.0 * 1024.0
    } else if unit.starts_with('M') {
        1024.0 * 1024.0
    } else if unit.starts_with('K') {
        1024.0
    } else {
        1.0
    };
    Some((value * mult) as u64)
}

async fn collect_files(job: &Arc<Job>) -> Result<Vec<FileEntry>, String> {
    let dir = job.dir.clone();
    let files = match tokio::task::spawn_blocking(move || scan_dir(&dir)).await {
        Ok(Ok(f)) => f,
        Ok(Err(e)) => return Err(format!("falha ao listar arquivos: {e}")),
        Err(e) => return Err(format!("falha ao listar arquivos: {e}")),
    };

    if files.is_empty() {
        return Err("o download terminou mas nenhum arquivo foi gerado".into());
    }

    let entries = if files.len() > 1 {
        // album: empacota em zip
        let zip_name = sanitize_name(&job.title);
        let zip_path = job.dir.join(format!("{zip_name}.zip"));
        let files_to_zip = files.clone();
        let zp = zip_path.clone();
        tokio::task::spawn_blocking(move || zip_files(&files_to_zip, &zp))
            .await
            .map_err(|e| format!("falha ao criar zip: {e}"))?
            .map_err(|e| e.to_string())?;
        let size = std::fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
        vec![FileEntry {
            name: format!("{zip_name}.zip"),
            size,
            url: format!("/api/jobs/{}/file/0", job.id),
        }]
    } else {
        let name = files[0].0.clone();
        let size = files[0].1;
        vec![FileEntry {
            name,
            size,
            url: format!("/api/jobs/{}/file/0", job.id),
        }]
    };
    Ok(entries)
}

/// lista os arquivos finais (ignora .part, .ytdl, info json, thumbnails)
fn scan_dir(dir: &Path) -> std::io::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".part")
            || lower.ends_with(".ytdl")
            || lower.ends_with(".temp")
            || lower.ends_with(".json")
            || lower.ends_with(".jpg") && lower.contains("[") && lower.contains("thumbnail")
            || lower.contains(".f") && lower.ends_with(".part")
        {
            continue;
        }
        out.push((name, entry.metadata()?.len()));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn zip_files(files: &[(String, u64)], zip_path: &Path) -> std::io::Result<()> {
    let file = std::fs::File::create(zip_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, _) in files {
        let src = zip_path.parent().unwrap_or(Path::new(".")).join(name);
        zip.start_file(name.clone(), opts)
            .map_err(std::io::Error::other)?;
        let mut rf = std::fs::File::open(src)?;
        std::io::copy(&mut rf, &mut zip)?;
    }
    zip.finish().map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

pub fn sanitize_name(title: &str) -> String {
    let mut out: String = title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_matches('.').to_string();
    if out.is_empty() {
        out = "album".into();
    }
    let truncated: String = out.chars().take(80).collect();
    truncated
}

/// remove pastas antigas de downloads de execucoes anteriores no boot
pub fn clean_stale_downloads(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_and_phases() {
        let mut phase = 1;
        let p1 = parse_progress("500|1000|NA|512KiB/s|1", 0, &mut phase).unwrap();
        assert_eq!(p1.downloaded, 500);
        assert_eq!(p1.total, Some(1000));
        assert_eq!(p1.percent, Some(50.0));
        assert_eq!(p1.speed_bps, Some(512 * 1024));
        assert_eq!(p1.eta_s, Some(1));
        assert_eq!(phase, 1);

        // Next stream starts with smaller downloaded_bytes -> increments phase
        let p2 = parse_progress("100|400|NA|1.5MiB/s|2", 500, &mut phase).unwrap();
        assert_eq!(p2.phase, 2);
        assert_eq!(p2.speed_bps, Some((1.5 * 1024.0 * 1024.0) as u64));
    }

    #[test]
    fn sanitizes_filenames() {
        assert_eq!(sanitize_name("a/b:c*d?"), "a_b_c_d_");
        assert_eq!(sanitize_name("..."), "album");
        assert_eq!(sanitize_name(""), "album");
    }
}
