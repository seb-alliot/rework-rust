//! `/api/branding`: the name and the colours the dashboard wears. A server
//! that opens it on its own domain shows its own bot's.
use runique::prelude::{serde_json::json, *};

use base_settings::DEFAULT_INSTANCE;
use base_web::custom_domain::visited;

const NAME: &str = "Kotbo";
const COLOR: &str = "#5865F2";

/// The other white-label instances answer on their own port: the bot serves
/// them.
pub async fn branding() -> Response {
    let domain = visited();
    let domain = domain.as_deref();
    let bot_name = domain.and_then(|domain| domain.bot_name.as_deref());
    let picture = domain.and_then(|domain| domain.bot_avatar_url.as_deref());
    Json(json!({
        "instanceId": DEFAULT_INSTANCE,
        "slug": "default",
        "name": bot_name.filter(|name| !name.is_empty()).unwrap_or(NAME),
        "color": COLOR,
        "logoUrl": picture,
        "faviconUrl": picture,
        "footerText": null,
        "isWhiteLabel": domain.is_some(),
        "guildId": domain.map(|domain| &domain.guild_id),
    }))
    .into_response()
}
