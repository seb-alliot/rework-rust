//! `/api/dashboard/guilds/{guild_id}/timezone`: the time zone of the server's
//! dates and hours.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::translation::t;

use super::access::InGuild;
pub use base::common::scheduling::time_zones::{current, known, time_zone_choices};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::{create_or_change, read_column},
        scheduling::time_zones::DEFAULT,
        web::{
            request::JsonBody,
            response::{Failure, json_error},
        },
    },
};
use entities_servers::guild;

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
    Ok(timezone_answer(saved.as_deref().map_or(DEFAULT, current)))
}

pub async fn save_timezone(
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
    Ok(timezone_answer(&timezone))
}

fn timezone_answer(timezone: &str) -> Response {
    Json(json!({
        "timezone": timezone,
        "default": DEFAULT,
        "available": time_zone_choices(timezone),
    }))
    .into_response()
}
