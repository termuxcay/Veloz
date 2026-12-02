use url::Url;

use super::Platform;
use crate::core::model::ContentType;

pub static PINTEREST: Platform = Platform {
    id: "pinterest",
    name: "Pinterest",
    color: "#E60023",
    hosts: &["pinterest.com", "pin.it", "pinterest.pt", "pinterest.co.uk"],
    path_hint: |url: &Url| -> Option<ContentType> {
        let p = url.path();
        if p.starts_with("/pin/") || p.starts_with("/idea/") {
            return Some(ContentType::Image);
        }
        if p.starts_with("/board/") || p.starts_with("/username/") {
            return Some(ContentType::Album);
        }
        None
    },
    allow_playlist: |url: &Url| -> bool {
        url.path().starts_with("/pin/")
            || url.path().starts_with("/idea/")
            || url.path().starts_with("/board/")
            || url.path().ends_with("/pins/")
    },
    args: &[],
};
