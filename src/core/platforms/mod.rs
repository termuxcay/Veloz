//! Plataformas suportadas. Cada modulo define deteccao (host + path hint);
//! a extracao em si e sempre yt-dlp (processo isolado por tarefa).
pub mod facebook;
pub mod generic;
pub mod instagram;
pub mod pinterest;
pub mod tiktok;
pub mod twitter;
pub mod youtube;

use url::Url;

use super::model::{ContentType, PlatformInfo};

pub struct Platform {
    pub id: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub hosts: &'static [&'static str],
    /// hint de tipo de conteudo pelo path (pre-rede, instantaneo)
    pub path_hint: fn(&Url) -> Option<ContentType>,
    /// se essa URL deve extrair playlist/album completo
    pub allow_playlist: fn(&Url) -> bool,
    /// args extras do yt-dlp especificos da plataforma
    pub args: &'static [&'static str],
}

impl Platform {
    pub fn info(&self) -> PlatformInfo {
        PlatformInfo {
            id: self.id.to_string(),
            name: self.name.to_string(),
            color: self.color.to_string(),
        }
    }
}

pub static ALL: &[&Platform] = &[
    &youtube::YOUTUBE,
    &tiktok::TIKTOK,
    &instagram::INSTAGRAM,
    &facebook::FACEBOOK,
    &twitter::TWITTER,
    &pinterest::PINTEREST,
];

pub fn generic() -> &'static Platform {
    &generic::GENERIC
}

fn normalize_host(host: &str) -> String {
    let h = host.to_ascii_lowercase();
    for prefix in ["www.", "m.", "mobile."] {
        if let Some(rest) = h.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    h
}

/// procura a plataforma pelo host (aceita subdominios listados explicitamente)
pub fn by_host(host: &str) -> Option<&'static Platform> {
    let full = host.to_ascii_lowercase();
    let base = normalize_host(host);
    ALL.iter().copied().find(|p| {
        p.hosts
            .iter()
            .any(|h| *h == full || *h == base || base.ends_with(&format!(".{h}")))
    })
}

