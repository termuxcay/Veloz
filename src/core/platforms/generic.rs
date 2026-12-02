use super::Platform;

/// fallback: tenta mesmo assim via extractor generico do yt-dlp.
pub static GENERIC: Platform = Platform {
    id: "generic",
    name: "Link detectado",
    color: "#8B93A7",
    hosts: &[],
    path_hint: |_| None,
    allow_playlist: |_| false,
    args: &[],
};
