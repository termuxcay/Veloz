mod api;
mod config;
mod core;
mod error;
mod state;

use std::net::SocketAddr;

use axum::routing::{get, post};
use axum::{middleware, Router};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use crate::state::{AppState, EngineInfo};

fn probe_engine() -> EngineInfo {
    let yt_dlp = std::process::Command::new("yt-dlp")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let ffmpeg = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    EngineInfo { yt_dlp, ffmpeg }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "veloz=info,tower_http=info".into()),
        )
        .init();

    let engine = probe_engine();
    if engine.yt_dlp.is_none() {
        tracing::warn!("yt-dlp nao encontrado no PATH - /api/extract vai retornar ENGINE_MISSING");
    }
    if !engine.ffmpeg {
        tracing::warn!("ffmpeg nao encontrado - mescla de streams e mp3 podem falhar");
    }
    let dl_dir = config::downloads_dir();
    std::fs::create_dir_all(&dl_dir)
        .expect("nao consegui criar o diretorio de downloads");
    crate::core::jobs::clean_stale_downloads(&dl_dir);

    let state = AppState::new(engine);

    // cleanup periodico: jobs/arquivos expirados + buckets de rate limit parados
    {
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(config::CLEANUP_INTERVAL).await;
                st.jobs.cleanup();
                st.limiter.sweep();
                tracing::debug!(jobs = st.jobs.total_count(), "cleanup done");
            }
        });
    }

    let static_dir = config::static_dir();
    let serve = ServeDir::new(&static_dir)
        .fallback(ServeFile::new(static_dir.join("index.html")));

    let api = Router::new()
        .route("/health", get(api::handlers::health))
        .route("/detect", get(api::handlers::detect_handler))
        .route("/extract", post(api::handlers::extract_handler))
        .route("/download", post(api::handlers::download_handler))
        .route("/jobs/{id}", get(api::handlers::job_handler))
        .route("/jobs/{id}/cancel", post(api::handlers::cancel_handler))
        .route("/jobs/{id}/file/{idx}", get(api::handlers::file_handler));

    let app = Router::new()
        .nest("/api", api)
        .fallback_service(serve)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            api::rate_limit_mw,
        ))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = config::bind_addr();
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("nao consegui escutar em {addr}: {e}"));
    tracing::info!("veloz rodando em http://{}", addr);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("servidor morreu");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("sinal de encerramento recebido, desligando veloz...");
}
