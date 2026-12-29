//! `GET /api/public/stats/icons/{guild_id}`: the icon of a server Kotbo's own
//! website puts forward, fetched from Discord for it: the visitors of that site
//! never ask Discord themselves. Only those servers are served.
use std::time::Duration;

use runique::{
    axum::{body::Bytes, http::header},
    prelude::{serde_json::json, *},
};

use base_discord::{
    DiscordError,
    requests::{api::HTTP, recent::Recent},
    server_content::server,
};
use base_discord_people::identities::{IMAGES, still_icon_of};
use base_web::{request::GuildInPath, response::Failure};
use entities_kotbo_admin::featured_guild as featured;

const ICON_SIZE: u16 = 128;
const KEPT: Duration = Duration::from_secs(6 * 3600);
/// An older icon is better than a broken one.
const STILL_SERVED: Duration = Duration::from_secs(7 * 24 * 3600);
const PATIENCE: Duration = Duration::from_secs(5);

struct Icon {
    body: Bytes,
    kind: String,
}

/// By address: an icon changed on Discord has another one.
static ICONS: LazyLock<Recent<Icon>> = LazyLock::new(|| Recent::new(KEPT, STILL_SERVED));

async fn fetched(address: &str) -> Result<Icon, DiscordError> {
    let unavailable = |why: String| DiscordError::Unavailable(why);
    let answer = HTTP.get(address).timeout(PATIENCE).send().await;
    let answer = answer.map_err(|error| unavailable(error.to_string()))?;
    if !answer.status().is_success() {
        return Err(DiscordError::Refused(answer.status().as_u16()));
    }
    let kind = answer
        .headers()
        .get("content-type")
        .and_then(|kind| kind.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if !kind.starts_with("image/") {
        return Err(unavailable(format!("type inattendu : {kind}")));
    }
    let body = answer.bytes().await;
    let body = body.map_err(|error| unavailable(error.to_string()))?;
    Ok(Icon { body, kind })
}

/// 404 and never 502, which Cloudflare replaces with a page of its own.
fn missing(why: &str) -> Response {
    (StatusCode::NOT_FOUND, Json(json!({ "error": why }))).into_response()
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let Some(guild_id) = guild_id else {
        return Ok(missing("Not found"));
    };
    let kept = search!(featured::Entity => GuildId eq guild_id.as_str())
        .first(&engine.db)
        .await?
        .and_then(|server| server.icon_url)
        .filter(|url| !url.is_empty());
    let Some(kept) = kept else {
        return Ok(missing("Not found"));
    };
    // The address kept is as old as the last count of the servers: Discord no
    // longer has an icon changed since.
    let known = server::server(&guild_id).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    let address = known
        .and_then(|server| still_icon_of(server, ICON_SIZE, "webp"))
        .unwrap_or(kept);
    if !address.starts_with(IMAGES) {
        return Ok(missing("Not found"));
    }
    let icon = match ICONS.get(&address, false, fetched(&address)).await {
        Ok(icon) => icon,
        Err(error) => {
            tracing::warn!(%error, guild_id, "icône d'un serveur mis en avant injoignable");
            return Ok(missing("Icon unavailable"));
        }
    };
    let headers = [
        (header::CONTENT_TYPE, icon.kind.as_str()),
        (header::CACHE_CONTROL, "public, max-age=86400"),
        // Shown by kotbo.fr, another origin than this one.
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            "cross-origin",
        ),
    ];
    Ok((headers, icon.body.clone()).into_response())
}
