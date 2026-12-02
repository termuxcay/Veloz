use url::Url;

use super::Platform;
use crate::core::model::ContentType;

pub static FACEBOOK: Platform = Platform {
    id: "facebook",
    name: "Facebook",
    color: "#1877F2",
    hosts: &["facebook.com", "fb.watch", "fb.com", "m.facebook.com"],
    path_hint: |url: &Url| -> Option<ContentType> {
        let p = url.path();
        if p.starts_with("/reel/") || p.starts_with("/reels/") {
            return Some(ContentType::Reel);
        }
        if p.starts_with("/watch/") || p.starts_with("/videos/") || p.starts_with("/video.php") {
            return Some(ContentType::Video);
        }
        if p.starts_with("/photo") || p.starts_with("/permalink.php") {
            return Some(ContentType::Image);
        }
        None
    },
    allow_playlist: |url: &Url| -> bool {
        url.path().starts_with("/photo") || url.path().starts_with("/permalink.php")
    },
    args: &[],
};
