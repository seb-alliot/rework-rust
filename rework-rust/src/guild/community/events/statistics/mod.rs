//! `GET /events/{event_id}/stats`: who solved each challenge of a flag hunt,
//! or how the answers to a quiz question are spread.
mod flag_hunt;
pub mod quiz;

use runique::prelude::{serde_json::json, *};

use super::{EventInPath, kind_of};
use base_web::response::Failure;
use entities_community_life::event::EventType;
use flag_hunt::{FlagHunt, of_flag_hunt};
use guild_core::access::InGuild;
use quiz::{Quiz, of_quiz};

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let kind = kind_of(db, &member, &event_id).await?;

    let stats = if kind == EventType::Ctf {
        Some(Stats::FlagHunt(of_flag_hunt(db, &event_id).await?))
    } else {
        of_quiz(db, &event_id).await?.map(Stats::Quiz)
    };
    Ok(Json(json!({ "stats": stats })).into_response())
}

/// The name of a participant: the first one known, an empty one counting as none.
fn name_of<'a>(user_id: &'a str, tag: Option<&'a str>, username: Option<&'a str>) -> &'a str {
    [username, tag]
        .into_iter()
        .flatten()
        .find(|name| !name.is_empty())
        .unwrap_or(user_id)
}

#[derive(Serialize)]
#[serde(untagged)]
enum Stats {
    FlagHunt(FlagHunt),
    Quiz(Quiz),
}
