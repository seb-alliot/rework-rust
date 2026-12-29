//! `POST /members/bulk-roles`: a role given to the members picked, or taken from them.
// Bot: bulkMemberRoles.ts, wellbeingRoles.ts.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::MEMBERS;
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    members::roles,
    requests::a_few_at_once,
    rights::{
        permissions::{ADMINISTRATOR, MANAGE_ROLES},
        reach::{BotReach, by_height, top_role},
    },
    server_content::server::{self, Role, Server},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use entities_support::wellbeing_config;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{Sections, admins_only},
    journal,
};

const MOST_MEMBERS: usize = 50;
/// The members changed at the same time.
const AT_ONCE: usize = 4;

/// How many members changed.
#[derive(Default, Serialize)]
pub struct Changed {
    pub done: usize,
    /// Those gone, and those who had it already or didn't have it.
    pub skipped: usize,
    pub failed: usize,
}

enum Outcome {
    Done,
    Skipped,
    Failed,
}

/// The refusal the pages know as `code`.
fn refused(status: StatusCode, code: &str) -> Failure {
    let why = t(&format!("api.bulk_role_{code}"));
    Failure::refused_with(status, &why, Some(code))
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let changed = change(&engine, &member, &sent).await?;
    let answer = json!({
        "ok": true,
        "done": changed.done,
        "skipped": changed.skipped,
        "failed": changed.failed,
    });
    Ok(Json(answer).into_response())
}

/// Does what `sent` asks for: `{ action, roleId, userIds }`.
pub async fn change(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Changed, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    if !member.access.can_manage_settings() {
        let sections = Sections::of_any_module(db, member).await?;
        if !sections.rights(MEMBERS).can_configure {
            return Err(admins_only());
        }
    }
    let wrong = |code: &str| refused(StatusCode::BAD_REQUEST, code);
    let is_given = match sent["action"].as_str() {
        Some("add") => true,
        Some("remove") => false,
        _ => return Err(wrong("invalid_action")),
    };
    let role_id = sent["roleId"].as_str().filter(|id| is_discord_id(id));
    let role_id = role_id.ok_or_else(|| wrong("invalid_role"))?;
    let mut seen = HashSet::new();
    let user_ids = sent["userIds"].as_array().into_iter().flatten();
    let user_ids: Vec<String> = user_ids
        .filter_map(Value::as_str)
        .filter(|id| is_discord_id(id) && seen.insert(*id))
        .map(str::to_string)
        .collect();
    if user_ids.is_empty() {
        return Err(wrong("no_members"));
    }
    if user_ids.len() > MOST_MEMBERS {
        return Err(wrong("too_many_members"));
    }

    let known = server::server(guild_id).await?;
    let missing = |why: &str| Failure::refused(StatusCode::NOT_FOUND, &t(why));
    let known = (*known).as_ref();
    let known = known.ok_or_else(|| missing("api.discord_server_not_found"))?;
    let role = known.roles.iter().find(|role| role.id == role_id);
    let role = role.ok_or_else(|| missing("api.bulk_role_unknown"))?;
    check_role(db, member, known, role, is_given).await?;

    let (verb, who) = (if is_given { "Ajout" } else { "Retrait" }, &member.session);
    let reason = format!("{verb} groupé depuis le dashboard par {}", who.username);
    let asked = user_ids.len();
    let work = user_ids.into_iter().map(|user_id| {
        let (guild_id, role_id) = (guild_id.to_string(), role_id.to_string());
        let reason = reason.clone();
        async move {
            let target = server::ask_member(&guild_id, &user_id).await.ok().flatten();
            if target.is_none_or(|target| target.has_role(&role_id) == is_given) {
                return Outcome::Skipped;
            }
            let changed = if is_given {
                roles::give(&guild_id, &user_id, &role_id, &reason).await
            } else {
                roles::take(&guild_id, &user_id, &role_id, &reason).await
            };
            match changed {
                Ok(()) => Outcome::Done,
                Err(error) => {
                    tracing::warn!(%error, guild_id, user_id, "rôle d'un membre non modifié");
                    Outcome::Failed
                }
            }
        }
    });
    let mut changed = Changed::default();
    for outcome in a_few_at_once(AT_ONCE, work.collect()).await {
        match outcome {
            Outcome::Done => changed.done += 1,
            Outcome::Skipped => changed.skipped += 1,
            Outcome::Failed => changed.failed += 1,
        }
    }

    let details = format!(
        "Rôle {} ({role_id}) : {} modifié(s), {} inchangé(s), {} en échec, sur {asked} \
         membre(s) sélectionné(s).",
        role.name, changed.done, changed.skipped, changed.failed
    );
    let action = format!("{verb} groupé d'un rôle");
    journal::note_by_hand(db, member, "Membres", &action, &details).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(changed)
}

/// The limits Discord sets to who asks, and those of the bot: a role of administrator
/// is given one member at a time, and the cell's by the owner of the server.
async fn check_role(
    db: &ADb,
    member: &InGuild,
    known: &Server,
    role: &Role,
    is_given: bool,
) -> Result<(), Failure> {
    let forbidden = |code: &str| Err(refused(StatusCode::FORBIDDEN, code));
    let user_id = member.session.user_id.as_str();
    let is_owner = known.belongs_to(user_id);
    let actor = server::ask_member(known.id(), user_id).await?;
    let manages = |actor| known.grants(actor, MANAGE_ROLES);
    if !is_owner && !actor.as_ref().is_some_and(manages) {
        return forbidden("no_manage_roles");
    }
    if known.is_everyone(role) {
        return forbidden("everyone");
    }
    if role.managed {
        return forbidden("managed");
    }
    if of_the_cell(db, known.id()).await?.contains(&role.id) {
        return forbidden("cell");
    }
    if is_given && role.grants(ADMINISTRATOR) {
        return forbidden("administrator");
    }
    let highest = actor.as_ref().and_then(|actor| top_role(known, actor));
    if !is_owner && highest.is_none_or(|own| by_height(own, role).is_le()) {
        return forbidden("above_actor");
    }
    if !BotReach::on(known.id()).await?.may_change(&role.id) {
        return forbidden("above_bot");
    }
    Ok(())
}

/// The roles of the cell that follows the members, and of its direction.
async fn of_the_cell(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    let config = search!(wellbeing_config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let Some(config) = config else {
        return Ok(Vec::new());
    };
    let lists = [config.team_role_ids, config.director_role_ids];
    Ok(lists.into_iter().flatten().flatten().collect())
}
