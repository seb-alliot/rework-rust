//! `/api/dashboard/guilds/{guild_id}/timezone`: the time zone of the server's
//! dates and hours.
use chrono_tz::{TZ_VARIANTS, Tz};
use runique::prelude::*;
use serde_json::{Value, json};

use super::{access::InGuild, not_found, save};
use crate::{
    common::{
        db::read_column,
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
    let Some(saved) = saved else {
        return Ok(not_found());
    };
    Ok(shown(if exists(&saved) { &saved } else { DEFAULT }))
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
            "Fuseau horaire invalide : utilisez un identifiant IANA (ex. Europe/Paris)",
        ));
    };
    let changes = guild::ActiveModel {
        timezone: Set(timezone.clone()),
        ..Default::default()
    };
    if !save(&engine.db, &member.guild_id, changes).await? {
        return Ok(not_found());
    }
    Ok(shown(&timezone))
}

/// The time zone's name, nothing for one that doesn't exist.
pub fn known(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|name| exists(name))
        .map(str::to_string)
}

fn exists(name: &str) -> bool {
    name.parse::<Tz>().is_ok()
}

fn shown(timezone: &str) -> Response {
    let mut available = OFFERED.clone();
    // A list without the current one would look as if none was chosen.
    if let Err(place) = available.binary_search(&timezone) {
        available.insert(place, timezone);
    }
    Json(json!({
        "timezone": timezone,
        "default": DEFAULT,
        "available": available,
    }))
    .into_response()
}
