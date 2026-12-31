//! What comes back by itself to the tickets under way, every ten minutes: the member is
//! reminded, then the staff, then the objectives, then the tickets left alone are closed.
//! Each ticket follows the settings of the server it was opened on.
// Bot: crons.ts, `ticket-inactivity`. It read the tickets of the main server of a network
// once by server joined to it, each time with other settings.
pub mod close_requests;
mod inactivity;
mod inactivity_closings;
mod sla;
mod staff_reminders;

use runique::{prelude::*, sea_orm::Condition, translation::Lang};

use super::TICKETS;
use base_database::server_part::ServerPart;
use base_discord::server_content::server::bot_id;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    server::servers::{is_still_served, runs},
};
use entities_servers::guild;
use entities_support::ticket::{Column, Entity, Model, TicketStatus};
use guild_tickets::{
    cycle::{Actor, ending::closing, finding::home_of, staff_work::auto_assignment},
    setup::settings::TicketSettings,
};

/// One that fails doesn't keep the next ones from running.
pub async fn pass(engine: &AEngine) -> Result<(), Failed> {
    log_failure(inactivity::remind_members(engine).await, "inactivité");
    log_failure(
        staff_reminders::remind_staff(engine).await,
        "rappel au staff",
    );
    log_failure(sla::warn_staff(engine).await, "objectifs de délai");
    log_failure(
        close_requests::close_unanswered(engine).await,
        "demandes de fermeture",
    );
    log_failure(
        inactivity_closings::close_left_alone(engine).await,
        "fermetures pour inactivité",
    );
    Ok(())
}

fn log_failure(done: Result<(), DbErr>, pass: &str) {
    if let Err(error) = done {
        tracing::error!(%error, pass, "suivi des tickets interrompu");
    }
}

/// A server that asked for the pass, with those of its tickets it is about.
struct Followed {
    guild_id: String,
    settings: TicketSettings,
    tickets: Vec<Model>,
}

/// The tickets under way that are `wanted`, by server they were opened on, for the servers
/// whose settings are as `asked`.
async fn followed(
    engine: &AEngine,
    asked: Condition,
    wanted: Condition,
) -> Result<Vec<Followed>, DbErr> {
    let db = &engine.db;
    let asking: HashSet<String> = guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(asked)
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    if asking.is_empty() {
        return Ok(Vec::new());
    }
    let ids = || asking.iter().map(String::as_str);
    let of_these = Condition::any()
        .add(Column::OriginGuildId.is_in(ids()))
        .add(Column::GuildId.is_in(ids()));
    let tickets = Entity::find()
        .filter(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .filter(of_these)
        .filter(wanted)
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;

    let mut by_server: HashMap<String, Vec<Model>> = HashMap::new();
    for ticket in tickets {
        let home = home_of(&ticket);
        // The main server of a network may ask for it, and not the one of the ticket.
        if asking.contains(home) {
            by_server.entry(home.to_string()).or_default().push(ticket);
        }
    }
    let mut followed = Vec::with_capacity(by_server.len());
    for (guild_id, tickets) in by_server {
        if !is_followed(engine, &guild_id).await? {
            continue;
        }
        if let Some(settings) = TicketSettings::of_server(db, &guild_id).await? {
            followed.push(Followed {
                guild_id,
                settings,
                tickets,
            });
        }
    }
    Ok(followed)
}

/// Whether the bot is on the server, and the tickets on there.
async fn is_followed(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    Ok(is_still_served(guild_id).await && runs(engine, guild_id, TICKETS).await?)
}

/// Who has the ticket.
fn holder(ticket: &Model) -> Option<&str> {
    let holder = ticket.claimed_by_id.as_deref();
    holder.filter(|id| !id.is_empty())
}

/// Those of `holders` who are absent: they are left alone, the role takes over.
async fn absent_among(
    db: &ADb,
    guild_id: &str,
    holders: Vec<&str>,
) -> Result<HashSet<String>, DbErr> {
    if holders.is_empty() {
        return Ok(HashSet::new());
    }
    auto_assignment::absent(db, guild_id, &holders).await
}

/// Closes the ticket in the name of the bot. A failure doesn't stop the others.
async fn close_by_itself(engine: &AEngine, ticket: &Model, lang: Lang) {
    let id = bot_id().await.unwrap_or_else(|_| "system".to_string());
    let name = said(lang, "tkr_autoclose_name");
    let actor = Actor {
        id: &id,
        username: &name,
    };
    if let Err(error) = closing::close(engine, &ticket.id, &actor).await {
        tracing::error!(%error, ticket_id = %ticket.id, "fermeture automatique impossible");
    }
}
