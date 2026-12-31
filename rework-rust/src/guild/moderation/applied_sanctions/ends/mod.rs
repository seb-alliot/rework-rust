//! What the bot comes back to once its time has come: the silences longer than Discord
//! takes at once, the bans for a time, and the quarantines.
//!
//! The servers of a network share their record, under its main server: a sanction is ended
//! on the server it was given on.
// Bot: sanctionService.ts, `processScheduledSanctions`.
mod quarantines;
mod silences;
mod temporary_bans;

use runique::{
    prelude::*,
    sea_orm::{Condition, Select},
};

use base_database::db::now;
use base_discord::DiscordError;
use base_web::response::Failure;
use entities_sanctions::sanction::{ActiveModel, Column, Entity, Model, SanctionStatus};

/// The most of a kind ended at once: the others wait for the next minute.
const AT_ONCE: u64 = 50;

/// The servers where something is due.
pub async fn servers_waiting(db: &ADb) -> Result<HashSet<String>, DbErr> {
    let (silences, bans, quarantines) = tokio::try_join!(
        servers_of(db, silences::due()),
        servers_of(db, temporary_bans::due()),
        quarantines::due(db),
    )?;
    let held_on = quarantines.into_iter().map(|due| due.guild_id);
    Ok(silences.into_iter().chain(bans).chain(held_on).collect())
}

/// Ends what is due on `servers`. What fails for now stays due.
pub async fn see_to(db: &ADb, servers: &[&str]) -> Result<(), DbErr> {
    silences::renew(db, servers).await?;
    temporary_bans::lift(db, servers).await?;
    quarantines::release_due(db, servers).await
}

async fn servers_of(db: &ADb, due: Select<Entity>) -> Result<Vec<String>, DbErr> {
    let places: Vec<(Option<String>, String)> = due
        .select_only()
        .columns([Column::OriginGuildId, Column::GuildId])
        .distinct()
        .into_tuple()
        .all(db)
        .await?;
    let servers = places.into_iter();
    Ok(servers
        .map(|(origin, guild_id)| origin.unwrap_or(guild_id))
        .collect())
}

/// The sanctions given on `servers`: those from before the networks don't say where.
pub(super) fn given_on<'a>(servers: impl IntoIterator<Item = &'a str>) -> Condition {
    let servers: Vec<&str> = servers.into_iter().collect();
    Condition::any()
        .add(Column::OriginGuildId.is_in(servers.iter().copied()))
        .add(
            Condition::all()
                .add(Column::OriginGuildId.is_null())
                .add(Column::GuildId.is_in(servers)),
        )
}

fn server_of(given: &Model) -> &str {
    given.origin_guild_id.as_deref().unwrap_or(&given.guild_id)
}

/// A sanction the bot has nothing more to do for.
pub(super) fn ended(status: SanctionStatus, note: &str) -> ActiveModel {
    ActiveModel {
        status: Set(status),
        resolved_at: Set(Some(now())),
        next_action_at: Set(None),
        resolution_note: Set(Some(note.to_string())),
        updated_at: Set(now()),
        ..Default::default()
    }
}

/// Writes what became of the sanction. Discord's refusal ends it, as `failed`; anything
/// else is tried again at the next minute.
async fn settle(db: &ADb, given: &Model, became: Result<ActiveModel, Failure>, failed: &str) {
    let sanction = given.id.as_str();
    let change = match became {
        Ok(change) => change,
        Err(Failure::Discord(DiscordError::Refused(status))) => {
            tracing::warn!(sanction, status, failed, "échéance d'une sanction refusée");
            let note = format!("{failed}: {}", why_refused(status));
            ended(SanctionStatus::Failed, &note)
        }
        Err(error) => {
            tracing::warn!(
                ?error,
                sanction,
                failed,
                "nouvel essai à la prochaine passe"
            );
            return;
        }
    };
    // Lifted by somebody meanwhile, it keeps what was said of it then.
    let written = Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(sanction))
        .filter(Column::Status.eq(SanctionStatus::Active))
        .exec(db)
        .await;
    if let Err(error) = written {
        tracing::error!(%error, sanction, "échéance d'une sanction non enregistrée");
    }
}

fn why_refused(status: u16) -> &'static str {
    match status {
        403 => "Le bot n'a pas les permissions Discord necessaires pour cette action.",
        404 => "La ressource Discord visee n'existe plus.",
        _ => "erreur inconnue",
    }
}
