//! `POST /staff/hierarchies/separators/apply`: the role that separates each
//! pole from the others, put just above its highest grade.
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::Lang};

use crate::enter;
use base_discord::{
    DiscordError,
    requests::changes::create_role,
    rights::permissions::MANAGE_ROLES,
    server_content::{roles, server},
};
use base_redis::server_language;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_team::{
    staff_hierarchy as pole,
    staff_hierarchy::{Column, Entity},
    staff_role,
};
use guild_core::{access::InGuild, language, network::data_server_of};

/// The longest part of a pole's name a separator shows.
const LONGEST_NAME: usize = 60;

/// What kept a separator from being applied.
enum Stopped {
    Db(DbErr),
    Discord(DiscordError),
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Db(error)
    }
}

impl From<DiscordError> for Stopped {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

#[derive(Serialize)]
struct SeparatorsAnswer {
    separators: Vec<ShownSeparator>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownSeparator {
    hierarchy_id: String,
    name: String,
    status: &'static str,
    /// Why nothing was done, if so.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

/// `POST /staff/hierarchies/separators/apply`. For administrators. It can be
/// asked again: Discord is only told a name or a place that differs.
pub async fn apply(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let separators = apply_on(&engine, &member.guild_id).await?;
    if !separators.is_empty() {
        forget_server_at_once(&engine, &member.guild_id).await;
    }
    Ok(Json(SeparatorsAnswer { separators }).into_response())
}

/// Puts the separators of a server in their place; none when no pole asks for one or
/// when Discord doesn't answer. Refused when the bot can't manage the roles.
// Bot: staffSeparatorService.ts, `applyStaffSeparators`.
pub(super) async fn apply_on(
    engine: &AEngine,
    guild_id: &str,
) -> Result<Vec<ShownSeparator>, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, Entity).await;
    let separated = Condition::any()
        .add(Column::SeparatorStyle.is_not_null())
        .add(Column::SeparatorRoleId.is_not_null());
    let poles = search!(Entity => GuildId eq data_id, Enabled eq true, asc SortOrder)
        .filter(separated)
        .all(db)
        .await?;
    if poles.is_empty() {
        return Ok(Vec::new());
    }
    let pole_ids = poles.iter().map(|pole| pole.id.as_str());
    let grades: Vec<(Option<String>, Option<String>)> = staff_role::Entity::find()
        .select_only()
        .columns([
            staff_role::Column::HierarchyId,
            staff_role::Column::DiscordRoleId,
        ])
        .filter(staff_role::Column::HierarchyId.is_in(pole_ids))
        .filter(staff_role::Column::Enabled.eq(true))
        .filter(staff_role::Column::DiscordRoleId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;

    let server = server::server(guild_id).await.ok();
    let Some(server) = server.as_deref().and_then(Option::as_ref) else {
        return Ok(Vec::new());
    };
    let bot = match server::bot_id().await {
        Ok(bot_id) => server::member(guild_id, &bot_id).await.ok(),
        Err(_) => None,
    };
    let bot = bot.as_deref().and_then(Option::as_ref);
    if !bot.is_some_and(|bot| server.grants(bot, MANAGE_ROLES)) {
        // The dashboard reads this one in French, as the bot wrote it.
        let why = Lang::from("fr").get("bot.x9_staffsep_err_perm");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let chosen = server_language::chosen(engine, guild_id).await;
    let lang = language::spoken(guild_id, chosen.as_deref()).await;
    let reason = lang.get("bot.x9_staffsep_reason");
    let mut separators = Vec::with_capacity(poles.len());
    for pole in &poles {
        let of_pole =
            |grade: &&(Option<String>, Option<String>)| grade.0.as_ref() == Some(&pole.id);
        let grade_roles = grades
            .iter()
            .filter(of_pole)
            .filter_map(|grade| grade.1.as_deref());
        let (status, why) = match separate(db, guild_id, pole, grade_roles, &reason).await {
            Ok(result) => result,
            Err(stopped) => {
                // Most often a grade of the pole is above the bot's own role.
                match stopped {
                    Stopped::Db(error) => tracing::warn!(%error, "séparateur non appliqué"),
                    Stopped::Discord(error) => tracing::warn!(%error, "séparateur non appliqué"),
                }
                ("failed", Some("discord_error"))
            }
        };
        separators.push(ShownSeparator {
            hierarchy_id: pole.id.clone(),
            name: pole.name.clone(),
            status,
            reason: why,
        });
    }
    Ok(separators)
}

/// Creates, renames and places the separator of one pole; what was done, and
/// why nothing was.
async fn separate<'a>(
    db: &ADb,
    guild_id: &str,
    pole: &'a pole::Model,
    grade_roles: impl Iterator<Item = &'a str>,
    reason: &str,
) -> Result<(&'static str, Option<&'static str>), Stopped> {
    // Read again for each pole: a role created or moved shifts all the others.
    let mut placed = roles::in_order(guild_id).await?;
    let wanted = pole
        .separator_style
        .as_deref()
        .and_then(|style| named(style, &pole.name));
    let known = pole.separator_role_id.as_deref();
    let known = known.and_then(|id| placed.iter().position(|role| role.id == id));
    let mut status = "ok";

    let at = match (known, &wanted) {
        (Some(at), Some(wanted)) if placed[at].name != *wanted => {
            roles::rename(guild_id, &placed[at].id, wanted, reason).await?;
            status = "updated";
            at
        }
        (Some(at), _) => at,
        (None, Some(wanted)) => {
            let role_id = create_role(guild_id, wanted, reason).await?;
            remember(db, &pole.id, Some(role_id.clone())).await?;
            status = "created";
            placed = roles::in_order(guild_id).await?;
            let created = placed.iter().position(|role| role.id == role_id);
            created.ok_or(DiscordError::Unavailable("rôle créé introuvable".into()))?
        }
        (None, None) => {
            // A chosen role deleted on Discord: forgotten rather than kept broken.
            remember(db, &pole.id, None).await?;
            return Ok(("skipped", Some("role_missing")));
        }
    };

    let separator = placed[at].id.as_str();
    let own = [
        pole.discord_role_id.as_deref(),
        pole.pole_role_id.as_deref(),
    ];
    let highest = own
        .into_iter()
        .flatten()
        .chain(grade_roles)
        .filter(|id| !id.is_empty() && *id != separator)
        .filter_map(|id| placed.iter().position(|role| role.id == id))
        .max();
    let Some(highest) = highest else {
        return Ok(if status == "ok" {
            ("skipped", Some("no_grade_role"))
        } else {
            (status, None)
        });
    };
    if at != highest + 1 {
        roles::move_role(guild_id, &placed, at, highest + 1, reason).await?;
        if status == "ok" {
            status = "moved";
        }
    }
    Ok((status, None))
}

// Bot: staffSeparatorService.ts, `prisma.staffHierarchy.update` of `separatorRoleId`.
async fn remember(db: &ADb, pole_id: &str, role_id: Option<String>) -> Result<(), DbErr> {
    let changed = pole::ActiveModel {
        id: Set(pole_id.to_string()),
        separator_role_id: Set(role_id),
        ..Default::default()
    };
    changed.update(db).await?;
    Ok(())
}

/// The name of the separator of the pole `name` in a `style`; `None` for a
/// style the bot doesn't know.
// Bot: packages/shared/src/staffSeparator.ts, `staffSeparatorName`.
fn named(style: &str, name: &str) -> Option<String> {
    let shown: String = name
        .trim()
        .to_uppercase()
        .chars()
        .take(LONGEST_NAME)
        .collect();
    Some(match style {
        "line" => format!("──── {shown} ────"),
        "heavy" => format!("━━━ {shown} ━━━"),
        "double" => format!("══ {shown} ══"),
        "brackets" => format!("【 {shown} 】"),
        "stars" => format!("✦ {shown} ✦"),
        "arrows" => format!("» {shown} «"),
        "rule" => "────────────────".to_string(),
        _ => return None,
    })
}
