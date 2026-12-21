//! The routes closed to visitors.
use runique::translation::t;
use runique::{axum::http, prelude::*};

use super::session::{Session, session_of};
use crate::common::response::json_error;

/// The signed-in member, for the routes closed to the others. Without a
/// session, the route isn't run and answers 401.
pub struct SignedIn(pub Session);

impl<S: Send + Sync> FromRequestParts<S> for SignedIn {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        _: &S,
    ) -> std::result::Result<Self, Response> {
        session_of(parts.extensions.get::<AEngine>(), &parts.headers)
            .await
            .map_err(IntoResponse::into_response)?
            .map(Self)
            .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, &t("api.unauthenticated")))
    }
}
