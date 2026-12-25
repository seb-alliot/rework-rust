//! `GET /api/public/broadcast-media/{token}`: an image Kotbo's
//! administrators put in an announcement. Discord fetches it without a
//! session: the token in the address is the secret.
use runique::{axum::http::header, prelude::*, translation::t};

use base::common::web::response::Failure;
use entities_kotbo_admin::broadcast_media::{Column, Entity};

/// The address may end with the image's extension, for Discord's preview.
const EXTENSIONS: [&str; 5] = [".png", ".jpg", ".jpeg", ".gif", ".webp"];

#[derive(Deserialize)]
pub struct MediaInPath {
    token: String,
}

/// `GET /api/public/broadcast-media/{token}`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(MediaInPath { token }): Path<MediaInPath>,
) -> Result<Response, Failure> {
    let token = without_extension(&token);
    if !is_token(token) {
        let why = t("api.broadcast_media_token_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let media: Option<(Vec<u8>, String)> = Entity::find()
        .select_only()
        .columns([Column::Data, Column::MimeType])
        .filter(Column::Token.eq(token))
        .into_tuple()
        .one(&engine.db)
        .await?;
    let Some((data, mime_type)) = media else {
        let why = t("api.broadcast_media_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let headers = [
        (header::CONTENT_TYPE, mime_type),
        // What a token names never changes.
        (
            header::CACHE_CONTROL,
            "public, max-age=31536000, immutable".to_string(),
        ),
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_string()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
    ];
    Ok((headers, data).into_response())
}

fn without_extension(token: &str) -> &str {
    let lowered = token.to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|extension| lowered.ends_with(**extension))
        .map_or(token, |extension| &token[..token.len() - extension.len()])
}

fn is_token(token: &str) -> bool {
    (16..=64).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}
