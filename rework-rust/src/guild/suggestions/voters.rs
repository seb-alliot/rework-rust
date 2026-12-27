//! `GET /suggestions/{suggestion_id}/voters`: who voted for a suggestion and
//! who against, where the server lets its administrators see it, and its
//! moderators too if it says so.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t};

use super::{PICTURE, SUGGESTIONS};
use base_discord_people::identities;
use base_web::response::Failure;
use entities_community_life::{
    suggestion::{Column, Entity},
    suggestion_config as config,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

type Voters = (Option<Vec<String>>, Option<Vec<String>>);

#[derive(Deserialize)]
pub struct SuggestionInPath {
    suggestion_id: String,
}

fn is_suggestion_id(id: &str) -> bool {
    (20..=40).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[derive(Serialize)]
struct VotersAnswer<'a> {
    up: Vec<Voter<'a>>,
    down: Vec<Voter<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Voter<'a> {
    user_id: &'a str,
    name: Option<&'a str>,
    avatar_url: Option<&'a str>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SuggestionInPath { suggestion_id }): Path<SuggestionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let rights = Sections::to_see(db, &member, SUGGESTIONS)
        .await?
        .rights(SUGGESTIONS);
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    if !is_suggestion_id(&suggestion_id) {
        let why = "api.suggestion_identifier_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    // Without this setting, the votes are anonymous for everybody. It is the
    // server's own, even inside a network.
    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let (are_shown, to_moderators) = saved.map_or((false, false), |saved| {
        (saved.show_voters, saved.voters_for_moderators)
    });
    if !are_shown {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.suggestion_voters_hidden",
        ));
    }
    let is_admin = member.access.can_manage_settings();
    if !is_admin && !(to_moderators && rights.can_moderate) {
        let why = "api.suggestion_voters_admins_only";
        return Err(refused(StatusCode::FORBIDDEN, why));
    }

    let voters: Option<Voters> = Entity::find_by_id(suggestion_id)
        .select_only()
        .columns([Column::Upvoters, Column::Downvoters])
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .into_tuple()
        .one(db)
        .await?;
    let Some((up, down)) = voters else {
        return Err(refused(StatusCode::NOT_FOUND, "api.suggestion_not_found"));
    };
    let (up, down) = (up.unwrap_or_default(), down.unwrap_or_default());
    let user_ids = identities::once_each(up.iter().chain(&down).map(String::as_str));
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await?;
    let shown = |user_id| {
        let (name, avatar_url) = identities::name_and_picture(&known, user_id);
        Voter {
            user_id,
            name,
            avatar_url,
        }
    };
    Ok(Json(VotersAnswer {
        up: up.iter().map(|id| shown(id.as_str())).collect(),
        down: down.iter().map(|id| shown(id.as_str())).collect(),
    })
    .into_response())
}
