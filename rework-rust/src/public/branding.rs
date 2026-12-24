//! `/api/branding`: the name and the colours the dashboard wears. A server
//! that opens it on its own domain shows its own bot's.
use runique::prelude::serde_json::json;
use runique::{
    axum::http::{HeaderMap, header},
    prelude::*,
};

use base::{
    common::web::response::Failure,
    settings::{DEFAULT_INSTANCE, SETTINGS},
};
use guild_custom_domains::{self as custom_domains, Owner};

const NAME: &str = "Kotbo";
const COLOR: &str = "#5865F2";

/// The host a visitor asked, without its port.
fn asked_host(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    Some(without_port(host.trim()).to_lowercase())
}

fn without_port(host: &str) -> &str {
    host.rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(host, |(host, _)| host)
}

/// The other white-label instances answer on their own port: the bot serves
/// them.
pub async fn branding(
    Extension(engine): Extension<AEngine>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    // Kotbo's own address, the usual one, asks the database nothing.
    let host = asked_host(&headers).filter(|host| host != without_port(SETTINGS.dashboard_host()));
    let owner = match host {
        Some(host) => custom_domains::owner_of(&engine.db, &host).await?,
        None => None,
    };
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
