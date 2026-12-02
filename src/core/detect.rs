//! Deteccao offline de link: host + path. Sem rede, instantaneo.
use url::Url;

use crate::core::model::{ContentType, DetectedLink};
use crate::core::platforms::{self, Platform};
use crate::error::AppError;

/// normaliza o texto colado em URL valida (adiciona https:// se faltar)
pub fn normalize_url(raw: &str) -> Result<Url, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidUrl);
    }
    if trimmed.contains(char::is_whitespace) {
        return Err(AppError::InvalidUrl);
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        // so aceita parecer dominio: tem ponto e nao comeca com esquema desconhecido
        if !trimmed.contains('.') || trimmed.starts_with("javascript:") || trimmed.starts_with("data:")
        {
            return Err(AppError::InvalidUrl);
        }
        format!("https://{trimmed}")
    };
    let url = Url::parse(&candidate).map_err(|_| AppError::InvalidUrl)?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        _ => Err(AppError::BadScheme),
    }
}

/// detecta plataforma e tipo de conteudo sem tocar na rede
pub fn detect(raw: &str) -> Result<DetectedLink, AppError> {
    let url = normalize_url(raw)?;
    let host = url.host_str().unwrap_or_default().to_string();
    let platform: &Platform = platforms::by_host(&host).unwrap_or_else(platforms::generic);
    let hint = (platform.path_hint)(&url);
    let supported = platform.id != "generic";

    Ok(DetectedLink {
        url: url.to_string(),
        platform: platform.info(),
        content_type: hint.unwrap_or(ContentType::Unknown),
        supported,
        host,
    })
}

/// detecta sem validar formato (retraavel p/ mensagens de erro)
pub fn detect_platform(url: &Url) -> (&'static Platform, ContentType) {
    let host = url.host_str().unwrap_or_default();
    match platforms::by_host(host) {
        Some(p) => {
            let hint = (p.path_hint)(url);
            (p, hint.unwrap_or(ContentType::Unknown))
        }
        None => (platforms::generic(), ContentType::Unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_rejects_bad_urls() {
        assert!(normalize_url("").is_err());
        assert!(normalize_url("   ").is_err());
        assert!(normalize_url("https://a.com/foo bar").is_err());
        assert!(normalize_url("javascript:alert(1)").is_err());
        assert!(normalize_url("ftp://example.com/a").is_err());
        assert_eq!(
            normalize_url("youtu.be/dQw4w9WgXcQ").unwrap().as_str(),
            "https://youtu.be/dQw4w9WgXcQ"
        );
    }

    #[test]
    fn detects_platforms_and_types() {
        let yt = detect("https://www.youtube.com/shorts/abc").unwrap();
        assert_eq!(yt.platform.id, "youtube");
        assert_eq!(yt.content_type, ContentType::Short);
        assert!(yt.supported);

        let ig = detect("https://instagram.com/reel/xyz/").unwrap();
        assert_eq!(ig.platform.id, "instagram");
        assert_eq!(ig.content_type, ContentType::Reel);

        let gen = detect("https://vimeo.com/12345").unwrap();
        assert_eq!(gen.platform.id, "generic");
        assert!(!gen.supported);
    }
}
