//! mapeia o JSON do yt-dlp para opcoes de qualidade pro usuario.
use serde_json::Value;

use crate::core::model::{ContentType, FormatKind, FormatOption};

const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif"];

fn as_u64(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().map(|f| f as u64))
}

fn as_f64(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn str_of(v: &Value) -> Option<String> {
    v.as_str().map(|s| s.to_string())
}

fn fmts(json: &Value) -> Vec<&Value> {
    json.get("formats")
        .and_then(|f| f.as_array())
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn is_video_fmt(f: &Value) -> bool {
    f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none") != "none"
        && f.get("height").and_then(|v| v.as_u64()).is_some()
}

fn is_audio_only(f: &Value) -> bool {
    let v = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
    let a = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none");
    v == "none" && a != "none"
}

fn is_image_fmt(f: &Value) -> bool {
    let ext = f.get("ext").and_then(|v| v.as_str()).unwrap_or("");
    IMAGE_EXTS.contains(&ext)
        && f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none") == "none"
}

fn tbr_of(f: &Value) -> f64 {
    f.get("tbr")
        .or_else(|| f.get("vbr"))
        .and_then(as_f64)
        .unwrap_or(0.0)
}

fn filesize_of(f: &Value) -> Option<u64> {
    as_u64(f.get("filesize").unwrap_or(&Value::Null))
        .or_else(|| as_u64(f.get("filesize_approx").unwrap_or(&Value::Null)))
}

fn fps_of(f: &Value) -> Option<u64> {
    as_u64(f.get("fps").unwrap_or(&Value::Null))
}

/// refina o tipo real do conteudo com o que o yt-dlp trouxe
pub fn refine_content_type(hint: ContentType, json: &Value) -> ContentType {
    let is_playlist = json.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        || json.get("entries").and_then(|v| v.as_array()).is_some();

    if is_playlist {
        return ContentType::Album;
    }

    let list = fmts(json);
    let has_video = list.iter().any(|f| is_video_fmt(f));
    let has_image = list.iter().any(|f| is_image_fmt(f));
    let has_audio_only = list.iter().any(|f| is_audio_only(f));

    let top_ext = json.get("ext").and_then(|v| v.as_str()).unwrap_or("");
    let top_is_image = IMAGE_EXTS.contains(&top_ext)
        && json.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none") == "none"
        && !has_video;

    if top_is_image || (!has_video && has_image && !has_audio_only) {
        return ContentType::Image;
    }
    if !has_video && has_audio_only {
        return ContentType::Audio;
    }
    if has_video {
        return match hint {
            ContentType::Short | ContentType::Reel | ContentType::Video => hint,
            ContentType::Image | ContentType::Album | ContentType::Unknown => {
                ContentType::Video
            }
            ContentType::Audio => ContentType::Video,
            ContentType::Post => ContentType::Video,
        };
    }
    if hint != ContentType::Unknown {
        return hint;
    }
    ContentType::Unknown
}

/// monta as opcoes de download para uma midia
pub fn build_formats(json: &Value, content_type: ContentType, _is_album: bool) -> Vec<FormatOption> {
    let mut out: Vec<FormatOption> = Vec::new();
    let list = fmts(json);

    match content_type {
        ContentType::Image => {
            let img = list.iter().copied().find(|f| is_image_fmt(f));
            let ext = json
                .get("ext")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or_else(|| img.and_then(|f| str_of(f.get("ext").unwrap_or(&Value::Null))))
                .unwrap_or_else(|| "jpg".into());
            let (w, h) = (
                as_u64(json.get("width").unwrap_or(&Value::Null)),
                as_u64(json.get("height").unwrap_or(&Value::Null)),
            );
            let note = match (w, h) {
                (Some(w), Some(h)) => Some(format!("resolucao original {w}x{h}")),
                _ => Some("resolucao original".into()),
            };
            out.push(FormatOption {
                id: "image:original".into(),
                kind: FormatKind::Image,
                label: format!("Imagem original ({})", ext.to_uppercase()),
                ext,
                height: h,
                fps: None,
                bitrate_kbps: None,
                filesize: img.and_then(filesize_of),
                note,
            });
        }
        ContentType::Album => {
            let n = json
                .get("entries")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter(|e| !e.is_null()).count())
                .unwrap_or(0);
            if n > 0 && all_entries_images(json) {
                out.push(FormatOption {
                    id: "image:all".into(),
                    kind: FormatKind::Image,
                    label: format!("Album completo ({n} imagens)"),
                    ext: "zip".into(),
                    height: None,
                    fps: None,
                    bitrate_kbps: None,
                    filesize: None,
                    note: Some("empacotado em zip".into()),
                });
            } else if n > 0 {
                out.push(FormatOption {
                    id: "video:all".into(),
                    kind: FormatKind::Video,
                    label: format!("Playlist completa ({n} itens)"),
                    ext: "mp4".into(),
                    height: None,
                    fps: None,
                    bitrate_kbps: None,
                    filesize: None,
                    note: Some("um arquivo por item".into()),
                });
                let entry_list: Vec<&Value> = if !list.is_empty() {
                    list.clone()
                } else {
                    json.get("entries")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.iter().find(|e| !e.is_null()))
                        .map(fmts)
                        .unwrap_or_default()
                };
                push_audio_options(&mut out, &entry_list);
                if !out.iter().any(|o| o.id == "audio:best") {
                    out.push(FormatOption {
                        id: "audio:best".into(),
                        kind: FormatKind::Audio,
                        label: "Original (melhor áudio)".into(),
                        ext: "m4a".into(),
                        height: None,
                        fps: None,
                        bitrate_kbps: None,
                        filesize: None,
                        note: Some("zero transcoding, qualidade do original".into()),
                    });
                }
            }
        }
        ContentType::Audio => {
            push_audio_options(&mut out, &list);
        }
        _ => {
            push_video_options(&mut out, &list);
            push_audio_options(&mut out, &list);
        }
    }

    if out.is_empty() {
        // ultimo recurso: oferece o melhor disponivel
        out.push(FormatOption {
            id: "video:best".into(),
            kind: FormatKind::Video,
            label: "Melhor qualidade disponivel".into(),
            ext: "mp4".into(),
            height: None,
            fps: None,
            bitrate_kbps: None,
            filesize: None,
            note: None,
        });
    }
    out
}

fn all_entries_images(json: &Value) -> bool {
    let entries = match json.get("entries").and_then(|v| v.as_array()) {
        Some(e) if !e.is_empty() => e,
        _ => return false,
    };
    entries.iter().all(|e| {
        let ext = e.get("ext").and_then(|v| v.as_str()).unwrap_or("");
        IMAGE_EXTS.contains(&ext)
    })
}

fn push_video_options(out: &mut Vec<FormatOption>, list: &[&Value]) {
    // melhor formato por altura: prefere progressivo (audio junto), mp4 e bitrate alto
    let mut best: std::collections::HashMap<u64, (f64, &Value)> = Default::default();
    for f in list {
        if !is_video_fmt(f) {
            continue;
        }
        let h = match f.get("height").and_then(|v| v.as_u64()) {
            Some(h) => h,
            None => continue,
        };
        let progressive = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none") != "none";
        let mp4 = f.get("ext").and_then(|v| v.as_str()) == Some("mp4");
        let fps = fps_of(f).unwrap_or(30);
        let score = tbr_of(f) + if progressive { 1000.0 } else { 0.0 } + if mp4 { 500.0 } else { 0.0 }
            + if fps >= 50 { 100.0 } else { 0.0 };
        match best.entry(h) {
            std::collections::hash_map::Entry::Occupied(mut o) => {
                if score > o.get().0 {
                    o.insert((score, f));
                }
            }
            std::collections::hash_map::Entry::Vacant(v) => {
                v.insert((score, f));
            }
        }
    }

    let mut heights: Vec<u64> = best.keys().copied().collect();
    heights.sort_unstable();
    heights.dedup();

    for &h in &heights {
        let (_, f) = best[&h];
        let ext = f.get("ext").and_then(|v| v.as_str()).unwrap_or("mp4");
        let progressive = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none") != "none";
        let fps = fps_of(f).unwrap_or(30);
        let label = if fps >= 50 {
            format!("{h}p{fps} {}", ext.to_uppercase())
        } else {
            format!("{h}p {}", ext.to_uppercase())
        };
        let tbr = tbr_of(f) as u64;
        out.push(FormatOption {
            id: format!("video:{h}"),
            kind: FormatKind::Video,
            label,
            ext: ext.to_string(),
            height: Some(h),
            fps: Some(fps),
            bitrate_kbps: (tbr > 0).then_some(tbr),
            filesize: filesize_of(f),
            note: Some(if progressive {
                "audio incluso".into()
            } else {
                "video + audio (mescla automatica)".into()
            }),
        });
    }

    if !out.iter().any(|o| o.id == "video:best") {
        out.push(FormatOption {
            id: "video:best".into(),
            kind: FormatKind::Video,
            label: "Melhor qualidade (original)".into(),
            ext: "mp4".into(),
            height: heights.last().copied(),
            fps: None,
            bitrate_kbps: None,
            filesize: None,
            note: Some("preserva a qualidade original".into()),
        });
    }
}

fn push_audio_options(out: &mut Vec<FormatOption>, list: &[&Value]) {
    let best_audio = list
        .iter()
        .copied()
        .filter(|f| is_audio_only(f))
        .max_by(|a, b| tbr_of(a).partial_cmp(&tbr_of(b)).unwrap_or(std::cmp::Ordering::Equal));

    if let Some(f) = best_audio {
        let ext = f.get("ext").and_then(|v| v.as_str()).unwrap_or("m4a");
        let kbps = tbr_of(f) as u64;
        let label = if kbps > 0 {
            format!("Original ({kbps} kbps)")
        } else {
            "Original (melhor áudio)".into()
        };
        out.push(FormatOption {
            id: "audio:best".into(),
            kind: FormatKind::Audio,
            label,
            ext: ext.to_string(),
            height: None,
            fps: None,
            bitrate_kbps: (kbps > 0).then_some(kbps),
            filesize: filesize_of(f),
            note: Some("zero transcoding, qualidade do original".into()),
        });
        if ext == "m4a" || ext == "aac" {
            out.push(FormatOption {
                id: "audio:m4a".into(),
                kind: FormatKind::Audio,
                label: "M4A (AAC)".into(),
                ext: "m4a".into(),
                height: None,
                fps: None,
                bitrate_kbps: (kbps > 0).then_some(kbps),
                filesize: filesize_of(f),
                note: Some("sem reencode quando o original ja e AAC".into()),
            });
        }
    }

    for q in [320u32, 192, 128] {
        out.push(FormatOption {
            id: format!("audio:mp3:{q}"),
            kind: FormatKind::Audio,
            label: format!("MP3 {q} kbps"),
            ext: "mp3".into(),
            height: None,
            fps: None,
            bitrate_kbps: Some(q as u64),
            filesize: None,
            note: Some(if q == 320 {
                "melhor qualidade mp3".into()
            } else {
                "arquivo menor".into()
            }),
        });
    }
}

/// valida um format_id sintetico contra a midia
pub fn validate_format_id(formats: &[FormatOption], id: &str) -> bool {
    formats.iter().any(|f| f.id == id)
}

pub fn format_label(formats: &[FormatOption], id: &str) -> Option<String> {
    formats.iter().find(|f| f.id == id).map(|f| f.label.clone())
}

pub fn format_kind(formats: &[FormatOption], id: &str) -> Option<FormatKind> {
    formats.iter().find(|f| f.id == id).map(|f| f.kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_video_and_audio_options() {
        let j = json!({
            "formats": [
                {"vcodec": "avc1", "acodec": "none", "height": 1080, "ext": "mp4", "tbr": 2500.0, "fps": 60},
                {"vcodec": "avc1", "acodec": "mp4a", "height": 720, "ext": "mp4", "tbr": 1200.0, "fps": 30},
                {"vcodec": "none", "acodec": "mp4a", "ext": "m4a", "tbr": 128.0}
            ]
        });
        let ct = refine_content_type(ContentType::Unknown, &j);
        assert_eq!(ct, ContentType::Video);
        let opts = build_formats(&j, ct, false);
        assert!(validate_format_id(&opts, "video:1080"));
        assert!(validate_format_id(&opts, "video:720"));
        assert!(validate_format_id(&opts, "video:best"));
        assert!(validate_format_id(&opts, "audio:best"));
        assert!(validate_format_id(&opts, "audio:m4a"));
        assert!(validate_format_id(&opts, "audio:mp3:320"));
    }

    #[test]
    fn builds_image_option_without_trailing_dot() {
        let j = json!({
            "ext": "jpg",
            "vcodec": "none",
            "width": 1080,
            "height": 1350
        });
        let ct = refine_content_type(ContentType::Image, &j);
        assert_eq!(ct, ContentType::Image);
        let opts = build_formats(&j, ct, false);
        assert_eq!(opts.len(), 1);
        assert_eq!(opts[0].id, "image:original");
        assert_eq!(opts[0].label, "Imagem original (JPG)");
    }

    #[test]
    fn album_playlist_has_video_all_and_audio_best() {
        let j = json!({
            "_type": "playlist",
            "entries": [
                {"id": "1", "ext": "mp4"},
                {"id": "2", "ext": "mp4"}
            ]
        });
        let ct = refine_content_type(ContentType::Album, &j);
        assert_eq!(ct, ContentType::Album);
        let opts = build_formats(&j, ct, true);
        assert!(validate_format_id(&opts, "video:all"));
        assert!(validate_format_id(&opts, "audio:best"));
        assert!(validate_format_id(&opts, "audio:mp3:320"));
    }
}
