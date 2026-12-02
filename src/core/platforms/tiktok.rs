use url::Url;

use super::Platform;
use crate::core::model::ContentType;

pub static TIKTOK: Platform = Platform {
    id: "tiktok",
    name: "TikTok",
    color: "#00F2EA",
    hosts: &["tiktok.com", "vm.tiktok.com", "vt.tiktok.com", "tiktokv.com"],
    path_hint: |url: &Url| -> Option<ContentType> {
        let p = url.path();
        if p.starts_with("/photo/") {
            return Some(ContentType::Album);
        }
        if p.contains("/video/") || p.starts_with("/live/") {
            return Some(ContentType::Video);
        }
        None // encurtadores (vm.tiktok.com) -> refine na extracao
    },
    allow_playlist: |url: &Url| -> bool {
        url.path().starts_with("/photo/")
    },
    args: &[],
};
