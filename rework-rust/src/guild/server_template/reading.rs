//! `GET /server-template`: the plan, and what the server already has of it.
use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::{serde_json::json, *},
    translation::tf,
    utils::aliases::ADb,
};

use crate::{
    check_admin, discord_server_not_found, known_ids,
    matches::{existing, kind_of, made_by_discord},
    missing_permissions,
    plan::{Kind, PLAN, needed_permissions, takeover_selection, usual_selection},
};
use base_discord::{
    rights::{
        permissions::{ADMINISTRATOR, MANAGE_CHANNELS},
        reach::{BotReach, top_role},
    },
    server_content::server::{self, Server, kind},
};
use base_web::response::Failure;
use base_writing::format::{created_at_of_id, iso_date};
use entities_servers::guild;
use guild_core::{access::InGuild, language::spoken_on};

/// Past these, the menus of the page are of no use.
const MOST_CHANNELS: usize = 500;
const MOST_ROLES: usize = 250;

/// Past one of these, somebody lives there: what they use must not be made twice.
const OLD_DAYS: i64 = 30;
const MANY_MEMBERS: i64 = 50;
const MANY_CHANNELS: usize = 15;
const MANY_ROLES: usize = 8;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct LaidOut {
    server_template_applied_at: Option<NaiveDateTime>,
    server_template_applied_by: Option<String>,
    server_template_sections: Option<Vec<String>>,
    server_template_refs: Option<serde_json::Value>,
    log_channel_id: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let answer = plan_for(&engine.db, &member).await?;
    Ok(Json(answer).into_response())
}

/// The answer of [`read`], for the page.
pub async fn plan_for(db: &ADb, member: &InGuild) -> Result<serde_json::Value, Failure> {
    check_admin(member)?;
    let guild_id = member.guild_id.as_str();
    let kept = server::server(guild_id).await?;
    let server = (*kept).as_ref().ok_or_else(discord_server_not_found)?;
    let saved: Option<LaidOut> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let saved = saved.as_ref();
    // The names are those that will really be written on Discord.
    let lang = spoken_on(db, guild_id).await;

    let known = known_ids::read(saved.and_then(|saved| saved.server_template_refs.as_ref()));
    let mut matches = existing(server, lang, &known);
    let defaults = made_by_discord(server, &matches);
    for (key, found) in &defaults {
        matches.entry(*key).or_insert_with(|| found.clone());
    }
    let is_default = |id: &str| defaults.values().any(|found| found.id == id);
    let is_matched = |id: &str| matches.values().any(|found| found.id == id);
    // A server just made only has the channels of Discord: they don't make it lived in.
    let unknown = server.channels.iter().filter(|channel| {
        channel.kind != kind::CATEGORY && !is_matched(&channel.id) && !is_default(&channel.id)
    });
    let is_structured = matches.values().any(|found| !is_default(&found.id)) || unknown.count() > 3;

    let reach = BotReach::on(guild_id).await?;
    let bot = server::member(guild_id, &server::bot_id().await?).await?;
    let bot_height = (*bot)
        .as_ref()
        .and_then(|bot| top_role(server, bot))
        .map_or(0, |role| role.position);
    let reasons = signs_of_life(server);
    let is_lived_in = !reasons.is_empty();
    let usual = usual_selection();
    let applied = saved.and_then(|saved| {
        let at = saved.server_template_applied_at.as_ref()?;
        Some(json!({
            "at": iso_date(at),
            "by": saved.server_template_applied_by,
            "selection": saved.server_template_sections,
        }))
    });
    let present = PLAN.iter().map(|item| item.key);
    let present: Vec<&str> = present.filter(|key| matches.contains_key(key)).collect();
    let plan: Vec<_> = PLAN.iter().map(|item| item.shown(lang)).collect();
    Ok(json!({
        "locale": lang.code(),
        "plan": plan,
        "present": present,
        "matches": matches,
        "inventory": inventory(server, bot_height),
        "defaults": defaults,
        "structured": is_structured,
        "defaultSelection": if is_lived_in { takeover_selection() } else { usual.clone() },
        "missingPermissions": missing_permissions(&reach, &needed_permissions(&usual)),
        "canCreateChannels": reach.has(MANAGE_CHANNELS),
        "hasLogChannel": saved
            .and_then(|saved| saved.log_channel_id.as_ref())
            .is_some_and(|id| !id.is_empty()),
        "isAdministrator": reach.has(ADMINISTRATOR),
        "maturity": {
            "maturity": if is_lived_in { "established" } else { "fresh" },
            "ageDays": age_in_days(server),
            "reasons": reasons,
        },
        "fullSelection": usual,
        "applied": applied,
    }))
}

/// The real channels and roles, to say which does what.
fn inventory(server: &Server, bot_height: i64) -> serde_json::Value {
    let mut channels: Vec<_> = server
        .channels
        .iter()
        .filter_map(|channel| Some((channel, kind_of(channel)?)))
        .take(MOST_CHANNELS)
        .collect();
    channels.sort_by(|(a, _), (b, _)| (a.position, &a.name).cmp(&(b.position, &b.name)));
    let channels: Vec<_> = channels
        .into_iter()
        .map(|(channel, kind): (_, Kind)| {
            json!({
                "id": channel.id,
                "name": channel.name,
                "kind": kind,
                "parentId": channel.parent_id(),
                "position": channel.position,
            })
        })
        .collect();
    let roles = server.roles.iter().filter(|role| !server.is_everyone(role));
    let mut roles: Vec<_> = roles.take(MOST_ROLES).collect();
    roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    let roles: Vec<_> = roles
        .into_iter()
        .map(|role| {
            json!({
                "id": role.id,
                "name": role.name,
                "color": format!("#{:06x}", role.color),
                "position": role.position,
                // Shown even so: the page tells why it can't be picked.
                "assignable": !role.managed && role.position < bot_height,
                "managed": role.managed,
            })
        })
        .collect();
    json!({ "channels": channels, "roles": roles })
}

fn age_in_days(server: &Server) -> i64 {
    created_at_of_id(server.id()).map_or(0, |made| {
        let age = Utc::now().naive_utc().signed_duration_since(made);
        age.num_days().max(0)
    })
}

/// What tells that people live there, for the page to say it: it may be wrong.
fn signs_of_life(server: &Server) -> Vec<String> {
    let mut signs = Vec::new();
    let age = age_in_days(server);
    if age >= OLD_DAYS {
        signs.push(tf("api.server_template_sign_age", &[age]));
    }
    let members = server.member_count.unwrap_or(0);
    if members >= MANY_MEMBERS {
        signs.push(tf("api.server_template_sign_members", &[members]));
    }
    if server.channels.len() > MANY_CHANNELS {
        let count = server.channels.len();
        signs.push(tf("api.server_template_sign_channels", &[count]));
    }
    let roles = server.roles.len().saturating_sub(1);
    if roles > MANY_ROLES {
        signs.push(tf("api.server_template_sign_roles", &[roles]));
    }
    signs
}
