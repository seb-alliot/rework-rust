//! `POST /api/auth/discord/token-exchange`: where the dashboard used to send
//! the token Discord gave the browser. That way of signing in is closed.
use runique::{prelude::*, translation::t};

use base::common::web::response::json_error;

/// Always 410: the page that still calls is told to sign in again.
pub async fn refuse() -> Response {
    json_error(StatusCode::GONE, &t("api.implicit_sign_in_closed"))
}
