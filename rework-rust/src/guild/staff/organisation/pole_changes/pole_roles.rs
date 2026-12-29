//! The Discord role everyone in a pole has: its creation, and who gets it or loses it
//! when the pole changes.
// Bot: staffManagementService.ts, `createPoleDiscordRole`, `syncHierarchyPoleRoles` and
// `releaseDeletedPoleRole`.
use runique::prelude::*;

use crate::refused;
use base_discord::{
    DiscordError,
    members::roles,
    rights::{
        permissions::{ADMINISTRATOR, MANAGE_ROLES},
        reach::BotReach,
    },
    server_content::{
        role_changes::{self, RoleSettings},
        server::{self, Server},
    },
};
use base_web::response::Failure;
use base_writing::{format::is_hex_color, sent_values::cut_text};
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_member_hierarchy_grade as pole_grade,
};
use guild_staff_file::Team;

const REASON: &str = "Rôle de pôle staff";
/// The changes of members' roles come without a reason, as the bot's.
const NO_REASON: &str = "";
const LONGEST_NAME: usize = 100;

/// Makes the role of the pole `name`, without any permission.
pub(super) async fn create(
    guild_id: &str,
    name: &str,
    color: Option<&str>,
) -> Result<String, Failure> {
    let bad_request = |why: &str| refused(StatusCode::BAD_REQUEST, why);
    let reach = match BotReach::on(guild_id).await {
        Ok(reach) => reach,
        Err(DiscordError::Refused(404)) => {
            return Err(bad_request("api.staff_pole_server_not_found"));
        }
        Err(error) => return Err(error.into()),
    };
    if !reach.has(MANAGE_ROLES) {
        return Err(bad_request("api.staff_pole_role_not_allowed"));
    }
    let color = color
        .filter(|color| is_hex_color(color))
        .and_then(|color| u32::from_str_radix(color.trim_start_matches('#'), 16).ok());
    let settings = RoleSettings {
        name: Some(cut_text(name, LONGEST_NAME).to_string()),
        permissions: Some(0),
        color,
        hoist: Some(false),
        mentionable: Some(false),
        ..RoleSettings::default()
    };
    Ok(role_changes::create(guild_id, &settings, REASON).await?)
}

/// Removes a role made for a pole that couldn't be written.
pub(super) async fn undo(guild_id: &str, role_id: &str) {
    if let Err(error) = role_changes::remove(guild_id, role_id, REASON).await {
        tracing::warn!(%error, role_id, "rôle de pôle créé en trop");
    }
}

/// Whether an automatic gift may give the role `role_id`: never the administrators',
/// nor the one everybody has.
pub(super) fn is_harmless(server: &Server, role_id: &str) -> bool {
    server
        .roles
        .iter()
        .any(|role| role.id == role_id && !server.is_everyone(role) && !role.grants(ADMINISTRATOR))
}

/// A member of a pole: their line, their account and since when they are suspended.
type Holder = (String, String, Option<NaiveDateTime>);

/// Gives the members of the pole its role after a change, and takes back the one it had
/// `before`, without making who asked wait.
pub(super) fn follow_change_aside(team: &Team, changed: &pole::Model, before: Option<String>) {
    let team = team.clone();
    let (pole_id, is_on, role) = (
        changed.id.clone(),
        changed.enabled,
        changed.pole_role_id.clone(),
    );
    tokio::spawn(async move {
        let pole = ChangedPole {
            id: pole_id,
            is_on,
            role,
            role_before: before,
        };
        if let Err(error) = follow_change(&team, &pole).await {
            log(error);
        }
    });
}

struct ChangedPole {
    id: String,
    is_on: bool,
    role: Option<String>,
    role_before: Option<String>,
}

fn log(error: Failure) {
    match error {
        Failure::Db(error) => tracing::error!(%error, "rôles de pôle non mis à jour"),
        Failure::Discord(error) => tracing::error!(%error, "rôles de pôle non mis à jour"),
        Failure::Refused(status, _) => tracing::error!(%status, "rôles de pôle non mis à jour"),
    }
}

/// The poles each line of the staff is in.
type PolesOfLine = HashMap<String, Vec<String>>;

async fn holders_of(team: &Team, pole_id: &str) -> Result<(Vec<Holder>, PolesOfLine), DbErr> {
    let db = team.db();
    let holders: Vec<Holder> = pole_grade::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::UserId,
            staff_member::Column::SuspendedAt,
        ])
        .inner_join(staff_member::Entity)
        .filter(pole_grade::Column::HierarchyId.eq(pole_id))
        .into_tuple()
        .all(db)
        .await?;
    let lines: Vec<&str> = holders.iter().map(|(line, ..)| line.as_str()).collect();
    let places: Vec<(String, String)> = search!(pole_grade::Entity => StaffMemberId in (lines))
        .into_select()
        .select_only()
        .columns([
            pole_grade::Column::StaffMemberId,
            pole_grade::Column::HierarchyId,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let mut poles = PolesOfLine::new();
    for (line, pole_id) in places {
        poles.entry(line).or_default().push(pole_id);
    }
    Ok((holders, poles))
}

/// The role of each pole that is on and has one.
async fn role_of_poles(team: &Team) -> Result<HashMap<String, String>, DbErr> {
    let poles: Vec<(String, Option<String>)> = search!(pole::Entity =>
        GuildId eq team.data_id.as_str(), Enabled eq true, PoleRoleId not_null)
    .into_select()
    .select_only()
    .columns([pole::Column::Id, pole::Column::PoleRoleId])
    .into_tuple()
    .all(team.db())
    .await?;
    Ok(poles
        .into_iter()
        .filter_map(|(id, role)| Some((id, role?)))
        .collect())
}

async fn follow_change(team: &Team, changed: &ChangedPole) -> Result<(), Failure> {
    let (holders, poles) = holders_of(team, &changed.id).await?;
    if holders.is_empty() {
        return Ok(());
    }
    let role_of = role_of_poles(team).await?;
    let server = server::ask_server(&team.guild_id).await?;
    let Some(server) = server else {
        return Ok(());
    };
    let own_role = changed
        .role
        .as_deref()
        .filter(|role| changed.is_on && !role.is_empty() && is_harmless(&server, role));
    let candidates: Vec<&str> = [changed.role_before.as_deref(), changed.role.as_deref()]
        .into_iter()
        .flatten()
        .filter(|role| !role.is_empty())
        .collect();
    for (line, user_id, suspended_at) in &holders {
        // A suspended member keeps none of them.
        let wanted: HashSet<&str> = match suspended_at {
            Some(_) => HashSet::new(),
            None => poles
                .get(line)
                .into_iter()
                .flatten()
                .filter_map(|pole_id| role_of.get(pole_id).map(String::as_str))
                .collect(),
        };
        let given: Vec<&str> = own_role
            .into_iter()
            .filter(|role| wanted.contains(role))
            .collect();
        let taken: Vec<&str> = candidates
            .iter()
            .copied()
            .filter(|role| !wanted.contains(role))
            .collect();
        change_roles(&team.guild_id, user_id, &given, &taken).await;
    }
    Ok(())
}

/// Nothing is asked for who already has the right roles; a refusal about one member
/// doesn't stop the others.
async fn change_roles(guild_id: &str, user_id: &str, given: &[&str], taken: &[&str]) {
    let changed = async {
        let Some(member) = server::ask_member(guild_id, user_id).await? else {
            return Ok(());
        };
        let given: Vec<&str> = given
            .iter()
            .copied()
            .filter(|role| !member.has_role(role))
            .collect();
        let taken: Vec<&str> = taken
            .iter()
            .copied()
            .filter(|role| member.has_role(role))
            .collect();
        if given.is_empty() && taken.is_empty() {
            return Ok(());
        }
        roles::give_and_take(guild_id, user_id, &given, &taken, NO_REASON).await
    };
    let changed: Result<(), DiscordError> = changed.await;
    if let Err(error) = changed {
        tracing::warn!(%error, user_id, "rôle de pôle non mis à jour");
    }
}

/// Takes the role `role_id` of a pole just removed from those who were in it, unless
/// another of their poles gives it too, without making who asked wait.
pub(super) fn release_aside(team: &Team, role_id: String, user_ids: Vec<String>) {
    let team = team.clone();
    tokio::spawn(async move {
        let still_theirs = pole_grade::Entity::find()
            .select_only()
            .column(staff_member::Column::UserId)
            .inner_join(staff_member::Entity)
            .inner_join(pole::Entity)
            .filter(staff_member::Column::UserId.is_in(user_ids.iter().map(String::as_str)))
            .filter(staff_member::Column::GuildId.eq(team.data_id.as_str()))
            .filter(staff_member::Column::SuspendedAt.is_null())
            .filter(pole::Column::Enabled.eq(true))
            .filter(pole::Column::PoleRoleId.eq(role_id.as_str()))
            .into_tuple::<String>()
            .all(team.db())
            .await;
        let still_theirs: HashSet<String> = match still_theirs {
            Ok(user_ids) => user_ids.into_iter().collect(),
            Err(error) => return log(error.into()),
        };
        for user_id in &user_ids {
            if !still_theirs.contains(user_id) {
                change_roles(&team.guild_id, user_id, &[], &[role_id.as_str()]).await;
            }
        }
    });
}

/// Gives the role of a pole to those of `user_ids` who don't have it, without making
/// who asked wait.
pub(super) fn give_aside(team: &Team, role_id: String, user_ids: Vec<String>) {
    let guild_id = team.guild_id.clone();
    tokio::spawn(async move {
        for user_id in &user_ids {
            change_roles(&guild_id, user_id, &[role_id.as_str()], &[]).await;
        }
    });
}
