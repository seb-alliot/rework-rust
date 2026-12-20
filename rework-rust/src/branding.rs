//! `/api/branding`: the name and the colours the dashboard wears.
use runique::prelude::*;

use crate::settings::DEFAULT_INSTANCE;

/// Kotbo's own: the white-label instances and the servers' own domains are
/// still served by the bot.
pub async fn branding() -> Response {
    Json(serde_json::json!({
        "instanceId": DEFAULT_INSTANCE,
        "slug": "default",
        "name": "Kotbo",
        "color": "#5865F2",
        "logoUrl": null,
        "faviconUrl": null,
        "footerText": null,
        "isWhiteLabel": false,
        "guildId": null,
    }))
    .into_response()
}
