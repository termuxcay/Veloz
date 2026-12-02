use url::Url;

use super::Platform;
use crate::core::model::ContentType;

pub static INSTAGRAM: Platform = Platform {
    id: "instagram",
    name: "Instagram",
    color: "#E1306C",
    hosts: &["instagram.com", "instagr.am", "cdninstagram.com"],
    path_hint: |url: &Url| -> Option<ContentType> {
        let p = url.path();
        if p.starts_with("/reel/") || p.starts_with("/reels/") {
            return Some(ContentType::Reel);
        }
        if p.starts_with("/p/") {
            return Some(ContentType::Album); // 1 imagem ou carrossel - refine na extracao
        }
        if p.starts_with("/tv/") {
            return Some(ContentType::Video);
        }
        if p.starts_with("/stories/") {
            return Some(ContentType::Video);
        }
        None
    },
    allow_playlist: |url: &Url| -> bool {
        // carrossel de fotos: yt-dlp expoe como playlist
        url.path().starts_with("/p/")
    },
    args: &[],
};
