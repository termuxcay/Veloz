use url::Url;

use super::Platform;
use crate::core::model::ContentType;

pub static TWITTER: Platform = Platform {
    id: "twitter",
    name: "X (Twitter)",
    color: "#FFFFFF",
    hosts: &["x.com", "twitter.com", "t.co", "twimg.com"],
    path_hint: |url: &Url| -> Option<ContentType> {
        let p = url.path();
        if p.starts_with("/status/") || p.starts_with("/i/status/") {
            return None; // pode ser video, imagem ou album - refine na extracao
        }
        if p.starts_with("/photo/") {
            return Some(ContentType::Image);
        }
        None
    },
    allow_playlist: |url: &Url| -> bool {
        // status com varias fotos vira playlist no yt-dlp; video unico nao muda
        url.path().contains("/status/")
    },
    args: &[],
};
