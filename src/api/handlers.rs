use std::collections::HashMap;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_util::io::ReaderStream;

use crate::core::detect;
use crate::core::downloader;
use crate::core::extractor;
use crate::core::formats;
use crate::core::jobs::{JobState, JobView, NewJob};
use crate::core::model::{DetectedLink, MediaInfo};
use crate::error::{ApiResult, AppError};
use crate::state::SharedState;

pub async fn health(State(st): State<SharedState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "engine": {
            "yt_dlp": st.engine.yt_dlp,
            "ffmpeg": st.engine.ffmpeg,
        },
        "jobs": {
            "active": st.jobs.active_count(),
            "total": st.jobs.total_count(),
        },
    }))
}

/// GET /api/detect?url=...  (offline, instantaneo)
pub async fn detect_handler(Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<DetectedLink>> {
    let url = q.get("url").cloned().unwrap_or_default();
    Ok(Json(detect::detect(&url)?))
}

#[derive(Deserialize)]
pub struct ExtractReq {
    url: String,
}

/// POST /api/extract  {url}  -> metadados + formatos (cacheado 5min)
pub async fn extract_handler(
    State(st): State<SharedState>,
    Json(req): Json<ExtractReq>,
) -> ApiResult<Json<MediaInfo>> {
    Ok(Json(extractor::extract(&req.url, &st).await?))
}

#[derive(Deserialize)]
pub struct DownloadReq {
    url: String,
    format_id: String,
}

/// POST /api/download  {url, format_id}  -> cria job
pub async fn download_handler(
    State(st): State<SharedState>,
    Json(req): Json<DownloadReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let media = extractor::extract(&req.url, &st).await?;
    if !formats::validate_format_id(&media.formats, &req.format_id) {
        return Err(AppError::BadFormat);
    }
    let label = formats::format_label(&media.formats, &req.format_id)
        .unwrap_or_else(|| req.format_id.clone());
    let kind = formats::format_kind(&media.formats, &req.format_id).ok_or(AppError::BadFormat)?;

    let url_obj = detect::normalize_url(&req.url)?;
    let (platform, _) = detect::detect_platform(&url_obj);
    let allow_playlist = (platform.allow_playlist)(&url_obj) || media.is_album;
    let extra_args: Vec<String> = platform.args.iter().map(|s| s.to_string()).collect();

    let job = st.jobs.start(NewJob {
        url: media.url.clone(),
        format_id: req.format_id,
        format_label: label,
        kind,
        platform: media.platform.clone(),
        title: media.title.clone(),
        thumbnail: media.thumbnail.clone(),
        allow_playlist,
        extra_args,
    })?;

    tracing::info!(job = %job.id, format = %job.format_id, url = %job.url, "download started");
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "id": job.id, "title": job.title })),
    ))
}

/// GET /api/jobs/:id
pub async fn job_handler(
    State(st): State<SharedState>,
    Path(id): Path<String>,
) -> ApiResult<Json<JobView>> {
    Ok(Json(st.jobs.get(&id)?.view()))
}

/// POST /api/jobs/:id/cancel
pub async fn cancel_handler(
    State(st): State<SharedState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let job = st.jobs.get(&id)?;
    job.cancel();
    tracing::info!(job = %id, "download canceled");
    Ok(Json(json!({ "status": "canceled" })))
}

/// GET /api/jobs/:id/file/:idx  -> stream do arquivo pronto
pub async fn file_handler(
    State(st): State<SharedState>,
    Path((id, idx)): Path<(String, usize)>,
) -> ApiResult<Response> {
    let job = st.jobs.get(&id)?;
    let files = {
        let state = job.state.read().unwrap();
        match &*state {
            JobState::Done(f) => f.clone(),
            JobState::Failed(m) => {
                return Err(AppError::Extract(format!("download falhou: {m}")));
            }
            JobState::Canceled => {
                return Err(AppError::Extract("download cancelado".into()));
            }
            _ => return Err(AppError::Extract("download ainda em andamento".into())),
        }
    };
    let entry = files.get(idx).ok_or(AppError::JobNotFound)?;

    // nome vem da nossa propria listagem; mesmo assim bloqueia traversal
    if entry.name.contains("..") || entry.name.contains('/') || entry.name.contains('\\') {
        return Err(AppError::JobNotFound);
    }
    let path = job.dir.join(&entry.name);
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|e| AppError::Internal(format!("arquivo sumiu: {e}")))?;
    let len = file
        .metadata()
        .await
        .map_err(|e| AppError::Internal(format!("sem metadata: {e}")))?
        .len();
    let ext = entry.name.rsplit('.').next().unwrap_or("");

    let body = Body::from_stream(ReaderStream::new(file));
    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, downloader::mime_for(ext))
        .header(header::CONTENT_LENGTH, len)
        .header(
            header::CONTENT_DISPOSITION,
            downloader::content_disposition(&entry.name),
        )
        .header("Cache-Control", "no-store")
        .body(body)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(resp.into_response())
}
