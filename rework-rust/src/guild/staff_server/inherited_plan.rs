//! The plan a staff's server takes from the community's server it is linked
//! to: nobody pays twice for the same team.
use runique::{prelude::*, utils::aliases::ADb};

use base_bot::told::after_write::{PLAN, tell_bot};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use entities_games::economy_config;
use entities_progression::level_config;
use entities_servers::guild;
use entities_team::staff_server_link as link;
use guild_core::{modules::plan::FREE, network::data_server, save};

/// What tells whose plan a server has: when the bot joined it, whether its
/// plan is inherited, its activation code, its plan.
type Access = (Option<NaiveDateTime>, bool, Option<String>, String);

async fn access_of(db: &ADb, guild_id: &str) -> Result<Option<Access>, DbErr> {
    guild::Entity::find_by_id(guild_id.to_string())
        .select_only()
        .columns([
            guild::Column::ActivatedAt,
            guild::Column::ActivatedViaStaffLink,
            guild::Column::ActivationCode,
            guild::Column::Plan,
        ])
        .into_tuple()
        .one(db)
        .await
}

/// What following the community's plan did to a staff's server.
#[derive(Clone, Copy, PartialEq)]
pub enum Followed {
    /// It has the community's plan now.
    Inherited,
    /// It went back to the free one.
    Released,
    Unchanged,
}

/// Makes the servers of the staff of `main_guild_id` follow the plan it just
/// got. One that can't doesn't keep the others from it.
pub async fn follow_all(engine: &AEngine, main_guild_id: &str) -> Result<(), DbErr> {
    let staff: Vec<String> = link::Entity::find()
        .select_only()
        .column(link::Column::StaffGuildId)
        .distinct()
        .filter(link::Column::MainGuildId.eq(main_guild_id))
        .filter(link::Column::Enabled.eq(true))
        .into_tuple()
        .all(&engine.db)
        .await?;
    for staff_guild_id in staff {
        if let Err(error) = follow(engine, &staff_guild_id).await {
            tracing::error!(%error, staff_guild_id, "offre du serveur staff non suivie");
        }
    }
    Ok(())
}

/// Gives the staff's server the plan of the community's it is linked to, or
/// takes it back once no link is left. A server with a plan or a code of its
/// own keeps it.
pub async fn follow(engine: &AEngine, staff_guild_id: &str) -> Result<Followed, DbErr> {
    let db = &engine.db;
    // The oldest link decides when there are several.
    let main: Option<String> = link::Entity::find()
        .select_only()
        .column(link::Column::MainGuildId)
        .filter(link::Column::StaffGuildId.eq(staff_guild_id))
        .filter(link::Column::Enabled.eq(true))
        .order_by_asc(link::Column::CreatedAt)
        .order_by_asc(link::Column::Id)
        .into_tuple()
        .one(db)
        .await?;
    // A link needs both its servers in the database.
    let Some((joined_at, inherits, code, plan)) = access_of(db, staff_guild_id).await? else {
        return Ok(Followed::Unchanged);
    };
    let main = match main {
        Some(main) => access_of(db, &main).await?,
        None => None,
    };

    let is_new = joined_at.is_none() && main.is_some();
    let (changes, followed) = if let Some((_, _, main_code, main_plan)) = main {
        let has_its_own = !inherits && (plan != FREE || code.is_some_and(|code| !code.is_empty()));
        if has_its_own || inherits && plan == main_plan {
            return Ok(Followed::Unchanged);
        }
        let changes = guild::ActiveModel {
            plan: Set(main_plan),
            activation_code: Set(main_code),
            activated_via_staff_link: Set(true),
            ..Default::default()
        };
        (changes, Followed::Inherited)
    } else if inherits {
        let changes = guild::ActiveModel {
            plan: Set(FREE.to_string()),
            activation_code: Set(None),
            activated_via_staff_link: Set(false),
            ..Default::default()
        };
        (changes, Followed::Released)
    } else {
        return Ok(Followed::Unchanged);
    };
    save(db, staff_guild_id, changes).await?;
    if is_new && let Err(error) = turn_off_games(db, staff_guild_id).await {
        tracing::warn!(%error, staff_guild_id, "réglages d'un serveur staff non posés");
    }
    // The plan decides which modules run: the bot works both out again.
    forget_server_at_once(engine, staff_guild_id).await;
    tell_bot(staff_guild_id, PLAN);
    Ok(followed)
}

/// A staff's server the bot had never seen starts without the economy nor the
/// levels. Its administrators may turn them on later.
async fn turn_off_games(db: &ADb, guild_id: &str) -> Result<(), DbErr> {
    let economy = economy_config::ActiveModel {
        guild_id: Set(data_server(db, guild_id).await),
        enabled: Set(false),
        rpg_enabled: Set(false),
        shop_enabled: Set(false),
        guilds_enabled: Set(false),
        ..Default::default()
    };
    create_or_change(db, economy, &[economy_config::Column::GuildId]).await?;
    let levels = level_config::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        enabled: Set(false),
        ..Default::default()
    };
    create_or_change(db, levels, &[level_config::Column::GuildId]).await?;
    Ok(())
}
