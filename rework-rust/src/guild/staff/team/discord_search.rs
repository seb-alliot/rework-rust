//! `GET /staff/discord-members`: the members of the Discord server to choose from,
//! whether they are in the staff or not.
use runique::prelude::*;

use crate::{enter, refused};
use base_discord::server_content::server::{self, Member};
use base_discord_people::identities::avatar_of;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_team::staff_member;
use guild_core::{access::InGuild, network::data_server_of};

const USUAL_LIMIT: u64 = 12;
const HIGHEST_LIMIT: f64 = 25.0;
const AVATAR_SIZE: u16 = 256;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    q: Option<String>,
    query: Option<String>,
    staff_only: String,
    limit: Option<String>,
}

#[derive(Serialize)]
struct FoundAnswer {
    members: Vec<FoundMember>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FoundMember {
    id: String,
    username: String,
    display_name: String,
    user_tag: String,
    avatar_url: Option<String>,
    role_ids: Vec<String>,
}

impl FoundMember {
    fn of(guild_id: &str, member: &Member) -> Self {
        Self {
            id: member.id().to_string(),
            username: member.user.username.clone(),
            display_name: member.shown_name().to_string(),
            user_tag: member.user.tag(),
            avatar_url: avatar_of(guild_id, member, AVATAR_SIZE),
            role_ids: member.role_ids().map(str::to_string).collect(),
        }
    }
}

/// The account a mention or a bare identifier names.
fn account_named(asked: &str) -> Option<&str> {
    let mentioned = asked.split_once("<@").and_then(|(_, after)| {
        let (id, _) = after.split_once('>')?;
        Some(id.strip_prefix('!').unwrap_or(id))
    });
    [mentioned, Some(asked)]
        .into_iter()
        .flatten()
        .find(|id| is_discord_id(id))
}

/// `?q=&staffOnly=&limit=`, by name, bots left out.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let limit = asked.limit.as_deref().map(str::trim);
    let limit = limit.and_then(|limit| limit.parse::<f64>().ok());
    let limit = limit.filter(|limit| limit.is_finite());
    let limit = limit.map_or(USUAL_LIMIT, |limit| limit.clamp(1.0, HIGHEST_LIMIT) as u64);
    let is_known = server::server(guild_id)
        .await
        .is_ok_and(|server| server.is_some());
    if !is_known {
        let why = "api.staff_discord_server_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    }

    let words = asked.q.or(asked.query).unwrap_or_default();
    let words = words.trim();
    // Discord out of reach finds nobody, as in the bot.
    let found: Vec<Member> = if let Some(user_id) = account_named(words) {
        let found = server::ask_member(guild_id, user_id).await;
        found.ok().flatten().into_iter().collect()
    } else {
        match words.trim_start_matches('@').trim() {
            "" => Vec::new(),
            words => {
                let found = server::search_members(guild_id, words, limit).await;
                found.unwrap_or_else(|error| {
                    tracing::warn!(%error, "membres Discord non cherchés");
                    Vec::new()
                })
            }
        }
    };
    let mut members: Vec<FoundMember> = found
        .iter()
        .filter(|found| !found.user.bot)
        .map(|found| FoundMember::of(guild_id, found))
        .collect();
    if asked.staff_only == "true" && !members.is_empty() {
        let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
        let ids: Vec<&str> = members.iter().map(|found| found.id.as_str()).collect();
        let staff: HashSet<String> = search!(staff_member::Entity =>
            GuildId eq data_id, UserId in (ids))
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
        members.retain(|found| staff.contains(&found.id));
    }
    members.sort_by_cached_key(|found| found.display_name.to_lowercase());
    members.truncate(limit as usize);
    Ok(Json(FoundAnswer { members }).into_response())
}
