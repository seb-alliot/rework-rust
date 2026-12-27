//! The plan a staff's server takes from the community's server it is linked
//! to: nobody pays twice for the same team.
use runique::prelude::*;

use sea_orm::{Condition, QueryTrait, TransactionTrait};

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

const ACCESS: [guild::Column; 4] = [
    guild::Column::ActivatedAt,
    guild::Column::ActivatedViaStaffLink,
    guild::Column::ActivationCode,
    guild::Column::Plan,
];

async fn access_of<C: ConnectionTrait>(db: &C, guild_id: &str) -> Result<Option<Access>, DbErr> {
    guild::Entity::find_by_id(guild_id.to_string())
        .select_only()
        .columns(ACCESS)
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

/// Makes every server of the staff follow the community's it is linked to, and
/// counts what it did to each: `None` for one that couldn't.
pub async fn follow_every(engine: &AEngine) -> Result<Vec<Option<Followed>>, DbErr> {
    let db = &engine.db;
    let links = || link::Entity::find().filter(link::Column::Enabled.eq(true));
    let linked = links()
        .select_only()
        .columns([link::Column::StaffGuildId, link::Column::MainGuildId])
        .order_by_asc(link::Column::CreatedAt)
        .order_by_asc(link::Column::Id)
        .into_tuple::<(String, String)>()
        .all(db);
    let concerned = |column| links().select_only().column(column).into_query();
    let accesses = guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .columns(ACCESS)
        .filter(
            Condition::any()
                .add(guild::Column::Id.in_subquery(concerned(link::Column::StaffGuildId)))
                .add(guild::Column::Id.in_subquery(concerned(link::Column::MainGuildId))),
        )
        .into_tuple::<(String, Option<NaiveDateTime>, bool, Option<String>, String)>()
        .all(db);
    let (linked, accesses) = tokio::join!(linked, accesses);

    // The oldest link decides when there are several.
    let mut known = HashSet::new();
    let mut servers = linked?;
    servers.retain(|(staff, _)| known.insert(staff.clone()));
    let mut accesses: Option<HashMap<String, Access>> = match accesses {
        Ok(accesses) => Some(
            accesses
                .into_iter()
                .map(|(id, joined_at, inherits, code, plan)| {
                    (id, (joined_at, inherits, code, plan))
                })
                .collect(),
        ),
        Err(error) => {
            // Each server is then read on its own.
            tracing::warn!(%error, "offres des serveurs staff illisibles d'un coup");
            None
        }
    };

    let mut done = Vec::with_capacity(servers.len());
    for (staff, main) in &servers {
        if let Some(accesses) = &accesses {
            let change = accesses
                .get(staff)
                .and_then(|access| changed_by(access, accesses.get(main)));
            if change.is_none() {
                done.push(Some(Followed::Unchanged));
                continue;
            }
        }
        // Read again: what is about to be written must rest on what is there now.
        let followed = follow(engine, staff).await;
        if !matches!(followed, Ok(Followed::Unchanged)) {
            // The staff's server may itself be the community's of another one.
            match access_of(db, staff).await {
                Ok(Some(access)) => {
                    if let Some(accesses) = &mut accesses {
                        accesses.insert(staff.clone(), access);
                    }
                }
                Ok(None) => {}
                Err(_) => accesses = None,
            }
        }
        done.push(match followed {
            Ok(followed) => Some(followed),
            // One that can't doesn't keep the others from it.
            Err(error) => {
                tracing::error!(%error, guild_id = %staff, "serveur staff non réconcilié");
                None
            }
        });
    }
    Ok(done)
}

/// What the plan of the community's server, if there is one, changes to the staff's.
fn changed_by(staff: &Access, main: Option<&Access>) -> Option<(guild::ActiveModel, Followed)> {
    let (_, inherits, code, plan) = staff;
    if let Some((_, _, main_code, main_plan)) = main {
        let has_its_own =
            !inherits && (plan != FREE || code.as_ref().is_some_and(|code| !code.is_empty()));
        if has_its_own || *inherits && plan == main_plan {
            return None;
        }
        let changes = guild::ActiveModel {
            plan: Set(main_plan.clone()),
            activation_code: Set(main_code.clone()),
            activated_via_staff_link: Set(true),
            ..Default::default()
        };
        return Some((changes, Followed::Inherited));
    }
    inherits.then(|| {
        let changes = guild::ActiveModel {
            plan: Set(FREE.to_string()),
            activation_code: Set(None),
            activated_via_staff_link: Set(false),
            ..Default::default()
        };
        (changes, Followed::Released)
    })
}

/// Gives the staff's server the plan of the community's it is linked to, or
/// takes it back once no link is left. A server with a plan or a code of its
/// own keeps it.
pub async fn follow(engine: &AEngine, staff_guild_id: &str) -> Result<Followed, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, staff_guild_id).await;
    let transaction = db.begin().await?;
    let followed = follow_in(&transaction, staff_guild_id, data_id).await?;
    transaction.commit().await?;
    tell_followed(engine, staff_guild_id, followed).await;
    Ok(followed)
}

/// Once the plan of the staff's server is kept: it decides which modules run, the bot
/// works both out again.
pub(super) async fn tell_followed(engine: &AEngine, staff_guild_id: &str, followed: Followed) {
    if followed != Followed::Unchanged {
        forget_server_at_once(engine, staff_guild_id).await;
        tell_bot(staff_guild_id, PLAN);
    }
}

/// The writes of `follow`, within the action that calls for them; `tell_followed` comes
/// after it. `data_id` is the server whose data the staff's one uses.
pub(super) async fn follow_in<C: ConnectionTrait>(
    db: &C,
    staff_guild_id: &str,
    data_id: String,
) -> Result<Followed, DbErr> {
    // The oldest link decides when there are several.
    let main = link::Entity::find()
        .select_only()
        .column(link::Column::MainGuildId)
        .filter(link::Column::StaffGuildId.eq(staff_guild_id))
        .filter(link::Column::Enabled.eq(true))
        .order_by_asc(link::Column::CreatedAt)
        .order_by_asc(link::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
    // A link needs both its servers in the database.
    let Some(access) = access_of(db, staff_guild_id).await? else {
        return Ok(Followed::Unchanged);
    };
    let main = match main {
        Some(main) => access_of(db, &main).await?,
        None => None,
    };

    let is_new = access.0.is_none() && main.is_some();
    let Some((changes, followed)) = changed_by(&access, main.as_ref()) else {
        return Ok(Followed::Unchanged);
    };
    save(db, staff_guild_id, changes).await?;
    if is_new {
        turn_off_games(db, staff_guild_id, data_id).await?;
    }
    Ok(followed)
}

/// A staff's server the bot had never seen starts without the economy nor the
/// levels. Its administrators may turn them on later.
async fn turn_off_games<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    data_id: String,
) -> Result<(), DbErr> {
    let economy = economy_config::ActiveModel {
        guild_id: Set(data_id),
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
