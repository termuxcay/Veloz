//! extracao de metadados via yt-dlp (-J). subprocesso isolado com timeout.
use std::process::Stdio;

use serde_json::Value;
use tokio::process::Command;

use crate::config;
use crate::core::detect::{detect_platform, normalize_url};
use crate::core::formats::{build_formats, refine_content_type};
use crate::core::model::MediaInfo;
use crate::error::AppError;
use crate::state::SharedState;

pub async fn extract(raw_url: &str, state: &SharedState) -> Result<MediaInfo, AppError> {
    let url = normalize_url(raw_url)?;
    let normalized = url.to_string();

    if let Some(hit) = state.cache.get(&normalized).await {
        return Ok((*hit).clone());
    }

    if state.engine.yt_dlp.is_none() {
        return Err(AppError::EngineMissing);
    }

    let (platform, hint) = detect_platform(&url);
    let allow_playlist = (platform.allow_playlist)(&url);

    let _permit = state
        .extract_sem
        .acquire()
        .await
        .map_err(|_| AppError::Internal("semaforo fechado".into()))?;

    let mut cmd = Command::new("yt-dlp");
    cmd.arg("-J")
        .arg("--no-warnings")
        .arg("--socket-timeout")
        .arg("20")
        .arg("--playlist-end")
        .arg(config::PLAYLIST_CAP.to_string());
    if allow_playlist {
        cmd.arg("--yes-playlist");
        if platform.id == "youtube" {
            cmd.arg("--flat-playlist");
        }
    } else {
        cmd.arg("--no-playlist");
    }
    for a in platform.args {
        cmd.arg(a);
    }
    cmd.arg(url.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::EngineMissing
        } else {
            AppError::Internal(format!("falha ao iniciar yt-dlp: {e}"))
        }
    })?;

    let output = tokio::time::timeout(config::EXTRACT_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| AppError::Timeout)?
        .map_err(|e| AppError::Internal(format!("falha ao ler saida do yt-dlp: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Extract(friendly_engine_error(&stderr)));
    }

    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| AppError::Internal(format!("JSON invalido do yt-dlp: {e}")))?;

    let content_type = refine_content_type(hint, &json);
    let is_playlist = json.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        || json.get("entries").and_then(|v| v.as_array()).is_some();
    let is_album = is_playlist;

    let title = json
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Sem titulo")
        .to_string();
    let thumbnail = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            json.get("thumbnails")
                .and_then(|t| t.as_array())
                .and_then(|a| a.last())
                .and_then(|t| t.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string())
        });
    let uploader = json
        .get("uploader")
        .or_else(|| json.get("channel"))
        .or_else(|| json.get("artist"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let webpage_url = json
        .get("webpage_url")
        .or_else(|| json.get("original_url"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| Some(normalized.clone()));
    let duration = json.get("duration").and_then(|v| v.as_f64());
    let entry_count = json
        .get("entries")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter(|e| !e.is_null()).count());

    let formats = build_formats(&json, content_type, is_album);
    if formats.is_empty() {
        return Err(AppError::Extract("nenhum formato disponivel para essa midia".into()));
    }

    let media = MediaInfo {
        url: normalized.clone(),
        platform: platform.info(),
        content_type,
        supported: platform.id != "generic",
        id: json
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        title,
        duration,
        thumbnail,
        uploader,
        webpage_url,
        formats,
        is_album,
        entry_count,
        source: json
            .get("extractor_key")
            .or_else(|| json.get("extractor"))
            .and_then(|v| v.as_str())
            .unwrap_or("generic")
            .to_string(),
    };

    state.cache.put(normalized, media.clone().into()).await;
    Ok(media)
}

/// traduz erro crua do yt-dlp em mensagem clara pro usuario
pub fn friendly_engine_error(stderr: &str) -> String {
    let lower = stderr.to_lowercase();
    let raw = stderr
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with("ERROR:"))
        .map(|l| l.trim_start().trim_start_matches("ERROR:").trim().to_string())
        .unwrap_or_else(|| {
            stderr
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("erro desconhecido")
                .trim()
                .to_string()
        });
    let short = if raw.chars().count() > 220 {
        let t: String = raw.chars().take(220).collect();
        format!("{t}...")
    } else {
        raw
    };

    if lower.contains("unsupported url") {
        "esse link nao e suportado pelo motor de extracao".into()
    } else if lower.contains("private video")
        || lower.contains("video unavailable")
        || lower.contains("not available")
        || lower.contains("has been removed")
        || lower.contains("http error 404")
        || lower.contains("404 not found")
    {
        "o conteudo esta indisponivel, privado ou foi removido".into()
    } else if lower.contains("sign in") || lower.contains("login") || lower.contains("cookies") {
        "o conteudo exige login - nao suportado por enquanto".into()
    } else if lower.contains("geo") || lower.contains("not available in your country") {
        "conteudo bloqueado para a sua regiao".into()
    } else if lower.contains("requested format is not available") {
        "esse formato nao esta disponivel para essa midia".into()
    } else if lower.contains("429") || lower.contains("rate-limit") {
        "o site limitou as requisicoes - tente de novo em alguns minutos".into()
    } else if lower.contains("getaddrinfo")
        || lower.contains("network is unreachable")
        || lower.contains("unable to connect")
        || lower.contains("timed out")
        || lower.contains("connection refused")
    {
        "falha de rede ao acessar o site".into()
    } else {
        short
    }
}

#[cfg(test)]
mod tests {
    use super::friendly_engine_error;

    #[test]
    fn translates_common_errors() {
        assert!(friendly_engine_error("ERROR: Private video").contains("privado"));
        assert!(friendly_engine_error("ERROR: Sign in to confirm you’re not a bot").contains("login"));
        assert!(friendly_engine_error("ERROR: Unsupported URL: https://x").contains("suportado"));
        assert!(friendly_engine_error("ERROR: HTTP Error 429: Too Many Requests").contains("limitou"));
        assert!(friendly_engine_error("ERROR: unable to connect: timed out").contains("rede"));
    }
}
