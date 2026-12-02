//! monta o comando yt-dlp de download a partir do format_id sintetico.
use std::path::Path;

use tokio::process::Command;

use crate::error::AppError;

pub const PROGRESS_PREFIX: &str = "VELOZ|";

fn video_selector(height: Option<u64>) -> String {
    match height {
        Some(h) => format!(
            "bv*[height<={h}][ext=mp4]+ba[ext=m4a]\
             /bv*[height<={h}]+ba[ext=m4a]\
             /bv*[height<={h}]+ba\
             /b[height<={h}][ext=mp4]\
             /b[height<={h}]\
             /bv*[height<={h}]\
             /b"
        ),
        None => "bv*+ba/bv*/b".into(),
    }
}

fn output_template(dir: &Path, playlist: bool) -> String {
    let tpl = if playlist {
        "%(playlist_index)02d - %(title).100B [%(id)s].%(ext)s"
    } else {
        "%(title).100B [%(id)s].%(ext)s"
    };
    dir.join(tpl).to_string_lossy().into_owned()
}

/// monta o comando. o caller garante que format_id e valido pra midia.
pub fn build(
    url: &str,
    format_id: &str,
    dir: &Path,
    allow_playlist: bool,
    extra_args: &[String],
) -> Result<Command, AppError> {
    let mut cmd = Command::new("yt-dlp");
    let playlist = allow_playlist || format_id.ends_with(":all");

    let mut merge_mp4 = false;
    let mut do_extract_audio = false;
    let mut audio_quality: Option<u32> = None;

    if format_id == "video:best" || playlist && format_id.starts_with("video:") {
        cmd.args(["-f", &video_selector(None)]);
        merge_mp4 = true;
    } else if let Some(h) = format_id
        .strip_prefix("video:")
        .filter(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty())
    {
        let height: u64 = h.parse().map_err(|_| AppError::BadFormat)?;
        cmd.args(["-f", &video_selector(Some(height))]);
        merge_mp4 = true;
    } else if format_id == "audio:best" {
        cmd.args(["-f", "bestaudio/best"]);
    } else if format_id == "audio:m4a" {
        cmd.args(["-f", "bestaudio[ext=m4a]/bestaudio"]);
        do_extract_audio = true;
    } else if let Some(q) = format_id
        .strip_prefix("audio:mp3:")
        .filter(|s| !s.is_empty())
    {
        let q: u32 = q.parse().map_err(|_| AppError::BadFormat)?;
        cmd.args(["-f", "bestaudio/best"]);
        do_extract_audio = true;
        audio_quality = Some(q);
    } else if format_id == "image:original" || format_id == "image:all" {
        cmd.args([
            "-f",
            "best[ext=jpg]/best[ext=jpeg]/best[ext=png]/best[ext=webp]/best[ext=avif]/best",
        ]);
    } else {
        return Err(AppError::BadFormat);
    }

    if do_extract_audio {
        cmd.arg("-x");
        let (fmt, qual) = match format_id {
            "audio:m4a" => ("m4a", None),
            _ => ("mp3", audio_quality),
        };
        cmd.args(["--audio-format", fmt]);
        if let Some(q) = qual {
            cmd.args(["--audio-quality", &format!("{q}K")]);
        }
    }

    if merge_mp4 {
        cmd.args(["--merge-output-format", "mp4"]);
    }

    cmd.args(["-o", &output_template(dir, playlist)]);
    cmd.arg("--newline")
        .arg("--progress-template")
        .arg(format!(
            "download:{PROGRESS_PREFIX}%(progress.downloaded_bytes)s|\
             %(progress.total_bytes)s|%(progress.total_bytes_estimate)s|\
             %(progress.speed)s|%(progress.eta)s"
        ))
        .arg("--no-warnings");

    if playlist {
        cmd.arg("--yes-playlist");
    } else {
        cmd.arg("--no-playlist");
    }

    for a in extra_args {
        cmd.arg(a);
    }

    #[cfg(windows)]
    cmd.arg("--windows-filenames");

    cmd.arg(url);
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    Ok(cmd)
}

pub fn mime_for(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "opus" => "audio/ogg",
        "ogg" | "oga" => "audio/ogg",
        "wav" => "audio/wav",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "zip" => "application/zip",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

/// Content-Disposition com suporte a UTF-8 (titulos com acento)
pub fn content_disposition(filename: &str) -> String {
    let ascii: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded = percent_encode_utf8(filename);
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

fn percent_encode_utf8(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_and_disposition() {
        assert_eq!(mime_for("MP4"), "video/mp4");
        assert_eq!(mime_for("mp3"), "audio/mpeg");
        assert_eq!(mime_for("zip"), "application/zip");
        assert_eq!(mime_for("unknown"), "application/octet-stream");

        let cd = content_disposition("vídeo teste [123].mp4");
        assert!(cd.contains("attachment; filename="));
        assert!(cd.contains("filename*=UTF-8''"));
    }

    #[test]
    fn build_rejects_bad_format() {
        let res = build(
            "https://youtu.be/dQw4w9WgXcQ",
            "video:invalid",
            Path::new("downloads/test"),
            false,
            &[],
        );
        assert!(res.is_err());
    }

    #[test]
    fn build_accepts_valid_formats() {
        for fmt in ["video:best", "video:720", "audio:best", "audio:m4a", "audio:mp3:320", "image:original"] {
            let res = build(
                "https://youtu.be/dQw4w9WgXcQ",
                fmt,
                Path::new("downloads/test"),
                false,
                &[],
            );
            assert!(res.is_ok(), "failed for {fmt}");
        }
    }
}
