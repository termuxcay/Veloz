pub mod handlers;

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::core::ratelimit::class_for_path;
use crate::error::AppError;
use crate::state::SharedState;

/// rate limit por IP (token bucket), aplicado a todas as rotas
pub async fn rate_limit_mw(
    State(st): State<SharedState>,
    req: Request,
    next: Next,
) -> Response {
    if let Some(ci) = req.extensions().get::<ConnectInfo<SocketAddr>>() {
        let ip = ci.0.ip();
        let class = class_for_path(req.uri().path());
        if st.limiter.check(ip, class).is_err() {
            return AppError::RateLimited.into_response();
        }
    }
    next.run(req).await
}
