//! `/api/branding`: the name and the colours the dashboard wears. A server
//! that opens it on its own domain shows its own bot's.
use runique::prelude::serde_json::json;
use runique::{axum::http::HeaderMap, prelude::*};

use base_settings::DEFAULT_INSTANCE;
use base_web::response::Failure;
use guild_custom_domains::{self as custom_domains, Owner};

const NAME: &str = "Kotbo";
const COLOR: &str = "#5865F2";

/// The other white-label instances answer on their own port: the bot serves
/// them.
pub async fn branding(
    Extension(engine): Extension<AEngine>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let owner = custom_domains::owner_visited(&engine.db, &headers).await?;
    let is_white_label = owner.is_some();
    let Owner {
        guild_id,
        bot_name,
        bot_avatar_url,
    } = owner.unwrap_or_default();
    Ok(Json(json!({
        "instanceId": DEFAULT_INSTANCE,
        "slug": "default",
        "name": bot_name.filter(|name| !name.is_empty()).as_deref().unwrap_or(NAME),
        "color": COLOR,
        "logoUrl": bot_avatar_url,
        "faviconUrl": bot_avatar_url,
        "footerText": null,
        "isWhiteLabel": is_white_label,
        "guildId": guild_id,
    }))
    .into_response())
}
