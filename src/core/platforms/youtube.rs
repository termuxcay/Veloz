use url::Url;

use super::Platform;
use crate::core::model::ContentType;

pub static YOUTUBE: Platform = Platform {
    id: "youtube",
    name: "YouTube",
    color: "#FF0033",
    hosts: &[
        "youtube.com",
        "youtu.be",
        "music.youtube.com",
        "youtube-nocookie.com",
    ],
    path_hint: |url: &Url| -> Option<ContentType> {
        // encurtador: sempre video por padrao (a extracao refina shorts/live)
        if let Some(host) = url.host_str() {
            if host == "youtu.be" || host.ends_with(".youtu.be") {
                return Some(ContentType::Video);
            }
        }
        let p = url.path();
        if p.starts_with("/shorts/") {
            return Some(ContentType::Short);
        }
        if p.starts_with("/playlist") {
            return Some(ContentType::Album);
        }
        // watch?v=x&list=y -> video solo (comportamento esperado de bom download)
        if p.starts_with("/watch") || p.starts_with("/live/") || p == "/" {
            return Some(ContentType::Video);
        }
        None
    },
    allow_playlist: |url: &Url| -> bool {
        url.path().starts_with("/playlist")
            || (url.path() == "/" && url.query_pairs().any(|(k, v)| k == "list" && !v.is_empty()))
    },
    args: &[],
};
