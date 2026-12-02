use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Video,
    Short,
    Reel,
    Image,
    Album,
    Audio,
    Post,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedLink {
    pub url: String,
    pub platform: PlatformInfo,
    pub content_type: ContentType,
    pub supported: bool,
    pub host: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatKind {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatOption {
    /// id sintetico: video:720, audio:mp3:320, image:original ...
    pub id: String,
    pub kind: FormatKind,
    pub label: String,
    pub ext: String,
    pub height: Option<u64>,
    pub fps: Option<u64>,
    pub bitrate_kbps: Option<u64>,
    pub filesize: Option<u64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub url: String,
    pub platform: PlatformInfo,
    pub content_type: ContentType,
    pub supported: bool,
    pub id: String,
    pub title: String,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub uploader: Option<String>,
    pub webpage_url: Option<String>,
    pub formats: Vec<FormatOption>,
    pub is_album: bool,
    pub entry_count: Option<usize>,
    pub source: String,
}
