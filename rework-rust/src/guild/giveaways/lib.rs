//! `/api/dashboard/guilds/{guild_id}/giveaways`: the draws of a server.
//!
//! The settings, the configurations saved under a name, the items a draw may give, the
//! templates, and the draws themselves. `discord_giveaways` answers the command and the
//! buttons of the announcements, and ends the draws whose time has come.
mod appearance;
pub mod draws;
mod entry_conditions;
pub mod formulaires;
pub mod listing;
pub mod prize_items;
pub mod public_page;
mod routes;
pub mod saved_settings;
pub mod settings;
pub mod settings_changes;
pub mod templates;
pub mod templates_by_name;

pub use entry_conditions::EntryCondition;
pub use routes::routes;
use runique::{prelude::*, translation::t};

use base_database::db::read_column;
use base_discord::{rights::permissions::MANAGE_MESSAGES, server_content::server};
use base_web::response::Failure;
use entities_community_life::giveaway_config;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

/// The module, and its section.
const GIVEAWAYS: &str = "giveaways";

enum Doing {
    Reading,
    /// Changing a saved configuration: for administrators and the roles
    /// given "Configure" on the section.
    ChangingSettings,
    /// Writing what draws are run from: also for those who manage the draws on
    /// Discord.
    ChangingTemplate,
    /// Starting a draw, ending it, drawing again or keeping a member out: for
    /// administrators, the roles given "Configure" on the section and those who manage
    /// the draws on Discord.
    RunningDraws,
    /// Removing a draw or one of its entrants, or letting a member back in: the same with
    /// "Delete" instead of "Configure".
    RemovingFromDraws,
    /// Removing a saved configuration: for administrators and the roles
    /// given "Delete" on the section.
    RemovingSettings,
    /// Removing what draws are run from: also for those who manage the
    /// draws on Discord.
    RemovingTemplate,
}

/// Refuses a server where the draws are off and what the member may not do
/// there. Gives the server whose data this one uses.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<String, Failure> {
    let rights = Sections::of(db, member, GIVEAWAYS).await?.rights(GIVEAWAYS);
    let is_admin = member.access.can_manage_settings();
    let may = match doing {
        Doing::Reading if is_admin || rights.can_view => true,
        Doing::Reading => return Err(sections::closed(GIVEAWAYS)),
        Doing::ChangingSettings => is_admin || rights.can_configure,
        Doing::RemovingSettings => is_admin || rights.can_delete,
        Doing::ChangingTemplate | Doing::RunningDraws => {
            is_admin || rights.can_configure || manages_draws(db, member).await?
        }
        Doing::RemovingTemplate | Doing::RemovingFromDraws => {
            is_admin || rights.can_delete || manages_draws(db, member).await?
        }
    };
    if may {
        Ok(data_server(db, &member.guild_id).await)
    } else {
        let why = match doing {
            Doing::ChangingTemplate
            | Doing::RemovingTemplate
            | Doing::RunningDraws
            | Doing::RemovingFromDraws => t("api.giveaways_managers_only"),
            _ => t("api.admins_only"),
        };
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

async fn manages_draws(db: &ADb, member: &InGuild) -> Result<bool, Failure> {
    runs_draws(db, &member.guild_id, &member.session.user_id).await
}

/// Whether the member runs the draws on Discord: they may manage messages
/// there, or hold one of the roles the server named. Those roles are set on
/// the server itself, even inside a network.
pub async fn runs_draws(db: &ADb, guild_id: &str, user_id: &str) -> Result<bool, Failure> {
    let (known_server, known_member) =
        tokio::try_join!(server::server(guild_id), server::member(guild_id, user_id))?;
    let (Some(known_server), Some(known_member)) = (&*known_server, &*known_member) else {
        return Ok(false);
    };
    if known_server.is_admin(known_member) || known_server.grants(known_member, MANAGE_MESSAGES) {
        return Ok(true);
    }
    let manager_roles = giveaway_config::Entity::find_by_id(guild_id.to_string())
        .select_only()
        .column(giveaway_config::Column::ManagerRoleIds)
        .into_tuple::<Option<Vec<String>>>()
        .one(db)
        .await?
        .flatten()
        .unwrap_or_default();
    Ok(manager_roles.iter().any(|role| known_member.has_role(role)))
}

/// Whether one of `role_ids` is the role of the moderators of the server: they accept the
/// winners too.
pub async fn is_moderator(db: &ADb, guild_id: &str, role_ids: &[String]) -> Result<bool, DbErr> {
    let moderators = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::ModeratorRoleId,
        (guild::Column::Id, guild_id),
    );
    let moderators = moderators.await?.flatten();
    Ok(moderators.is_some_and(|role_id| role_ids.contains(&role_id)))
}

/// Writes in the journal what was just done to what draws are run from.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Giveaways",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
