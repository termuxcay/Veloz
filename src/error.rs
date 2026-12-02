use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("url invalida - cole um link completo, tipo https://...")]
    InvalidUrl,

    #[error("esse link nao e http/https")]
    BadScheme,

    #[error("o motor de extracao (yt-dlp) nao esta instalado ou nao esta no PATH - instale com: winget install yt-dlp")]
    EngineMissing,

    #[error("nao consegui processar esse link: {0}")]
    Extract(String),

    #[error("o processamento passou do tempo limite e foi interrompido")]
    Timeout,

    #[error("muitas requisicoes de uma vez - aguarde alguns segundos e tente de novo")]
    RateLimited,

    #[error("esse formato nao existe para essa midia")]
    BadFormat,

    #[error("job nao encontrado ou expirado")]
    JobNotFound,

    #[error("falha interna: {0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidUrl => "INVALID_URL",
            AppError::BadScheme => "BAD_SCHEME",
            AppError::EngineMissing => "ENGINE_MISSING",
            AppError::Extract(_) => "EXTRACT_FAILED",
            AppError::Timeout => "TIMEOUT",
            AppError::RateLimited => "RATE_LIMITED",
            AppError::BadFormat => "BAD_FORMAT",
            AppError::JobNotFound => "JOB_NOT_FOUND",
            AppError::Internal(_) => "INTERNAL",
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            AppError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            AppError::InvalidUrl | AppError::BadScheme | AppError::BadFormat => {
                StatusCode::BAD_REQUEST
            }
            AppError::EngineMissing => StatusCode::SERVICE_UNAVAILABLE,
            AppError::JobNotFound => StatusCode::NOT_FOUND,
            AppError::Extract(_) | AppError::Timeout => StatusCode::UNPROCESSABLE_ENTITY,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        tracing::warn!(code = self.code(), error = %self, "api error");
        let body = json!({ "error": { "code": self.code(), "message": self.to_string() } });
        (status, Json(body)).into_response()
    }
}

pub type ApiResult<T> = Result<T, AppError>;
