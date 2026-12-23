//! `/api/dashboard/guilds/{guild_id}/timezone`: the time zone of the server's
//! dates and hours.
use chrono_tz::{TZ_VARIANTS, Tz};
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::translation::t;

use super::access::InGuild;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, read_column},
        request::JsonBody,
        response::{Failure, json_error},
    },
    entities::guild,
};

const DEFAULT: &str = "Europe/Paris";

/// The other names are old ones, such as `US/Pacific`: still accepted, they
/// aren't offered.
const REGIONS: [&str; 11] = [
    "Africa/",
    "America/",
    "Antarctica/",
    "Arctic/",
    "Asia/",
    "Atlantic/",
    "Australia/",
    "Etc/GMT",
    "Europe/",
    "Indian/",
    "Pacific/",
];

static OFFERED: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut names: Vec<&str> = TZ_VARIANTS
        .iter()
        .map(|zone| zone.name())
        .filter(|name| *name == "UTC" || REGIONS.iter().any(|region| name.starts_with(region)))
        .collect();
    names.sort_unstable();
    names
});

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let saved = read_column::<guild::Entity, String>(
        &engine.db,
        guild::Column::Timezone,
        (guild::Column::Id, &member.guild_id),
    )
    .await?;
    // A server the database doesn't know yet follows the default one.
    Ok(shown(saved.as_deref().map_or(DEFAULT, current)))
}

pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    // Never the default instead: a wrong request would move the server to Paris.
    let Some(timezone) = body.get("timezone").and_then(known) else {
        return Ok(json_error(
            StatusCode::BAD_REQUEST,
            &t("api.timezone_invalid"),
        ));
    };
    let row = guild::ActiveModel {
        id: Set(member.guild_id.clone()),
        timezone: Set(timezone.clone()),
        ..Default::default()
    };
    create_or_change(&engine.db, row, &[guild::Column::Id]).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(shown(&timezone))
}

/// The time zone's name, nothing for one that doesn't exist.
pub fn known(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|name| exists(name))
        .map(str::to_string)
}

/// The time zone `saved`, the default one when it no longer exists.
pub fn current(saved: &str) -> &str {
    if exists(saved) { saved } else { DEFAULT }
}

/// The time zones to pick from. A list without the `current` one would look as
/// if none was chosen.
pub fn offered(current: &str) -> Vec<&str> {
    let mut available = OFFERED.clone();
    if let Err(place) = available.binary_search(&current) {
        available.insert(place, current);
    }
    available
}

fn exists(name: &str) -> bool {
    name.parse::<Tz>().is_ok()
}

fn shown(timezone: &str) -> Response {
    Json(json!({
        "timezone": timezone,
        "default": DEFAULT,
        "available": offered(timezone),
    }))
    .into_response()
}
