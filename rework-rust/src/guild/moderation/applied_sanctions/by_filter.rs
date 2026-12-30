//! The sanction a filter costs, as the server chose it, given by the bot itself.
// Bot: autoSanction.ts, `applyAutoSanction`.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{Deed, Order, Person, Reach, Source, apply, jail};
use base_database::db::read_column;
use base_discord::{rights::reach::BotReach, server_content::server::Member};
use base_web::response::Failure;
use entities_servers::guild;

const USUAL_TIMEOUT_MINUTES: i32 = 60;
/// Just under what Discord takes.
const LONGEST_TIMEOUT_MINUTES: i32 = 28 * 24 * 60 - 1;
const SOFTBAN_ERASES_SECONDS: u32 = 24 * 60 * 60;
const BAN_ERASES_SECONDS: u32 = 60 * 60;
const HEAVIEST_WARN: i32 = 3;

/// What the filter is set to: `WARN`, `TIMEOUT`, `JAIL`, `KICK`, `SOFTBAN` or `BAN`.
#[derive(Clone, Copy)]
pub struct Chosen<'a> {
    pub action: &'a str,
    pub duration_min: Option<i32>,
    /// What a quarantine is written under.
    pub source: Source,
}

/// Gives the sanction and tells which one: a quarantine becomes a timeout on a server
/// without one. `None` when the bot can't sanction the account. `member` is `None` once
/// they left the server: they can still be warned or banned.
pub async fn give(
    db: &ADb,
    guild_id: &str,
    (target, member): (&Person, Option<&Member>),
    chosen: Chosen<'_>,
    reason: &str,
) -> Result<Option<&'static str>, Failure> {
    let reach = BotReach::on(guild_id).await?;
    let minutes = |minutes: i32| TimeDelta::minutes(minutes.into());
    let lasts = chosen.duration_min.filter(|lasts| *lasts > 0).map(minutes);
    let action = match chosen.action {
        // The closest that keeps the member on the server.
        "JAIL" if !jail::is_set_up(db, guild_id).await? => "TIMEOUT",
        action => action,
    };
    let here = |may: fn(&BotReach, &Member) -> bool| member.is_some_and(|one| may(&reach, one));
    let may_ban = member.is_none() || here(BotReach::may_ban);
    let (name, deed, is_allowed) = match action {
        "WARN" => {
            let weight = warn_weight(db, guild_id).await?;
            ("WARN", Deed::Warn { weight }, true)
        }
        "TIMEOUT" => {
            let lasts = chosen.duration_min.unwrap_or(USUAL_TIMEOUT_MINUTES);
            let lasts = minutes(Ord::min(lasts, LONGEST_TIMEOUT_MINUTES));
            let is_allowed = here(BotReach::may_time_out);
            ("TIMEOUT", Deed::TimeOut { lasts }, is_allowed)
        }
        "JAIL" => {
            let source = chosen.source;
            let is_allowed = here(BotReach::is_over);
            ("JAIL", Deed::Jail { lasts, source }, is_allowed)
        }
        "KICK" => ("KICK", Deed::Kick, here(BotReach::may_kick)),
        "SOFTBAN" => {
            let erased_seconds = SOFTBAN_ERASES_SECONDS;
            ("SOFTBAN", Deed::Softban { erased_seconds }, may_ban)
        }
        "BAN" => {
            let erased_seconds = BAN_ERASES_SECONDS;
            let deed = Deed::Ban {
                lasts,
                erased_seconds,
            };
            ("BAN", deed, may_ban)
        }
        _ => return Ok(None),
    };
    if !is_allowed {
        return Ok(None);
    }
    let order = Order {
        guild_id,
        target,
        moderator: &Person::bot().await?,
        reason,
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Everywhere,
    };
    apply(db, order, deed).await?;
    Ok(Some(name))
}

/// What a warn given by the filters weighs on the server.
pub async fn warn_weight(db: &ADb, guild_id: &str) -> Result<Option<i32>, DbErr> {
    let id = (guild::Column::Id, guild_id);
    let weight = guild::Column::AutomodWarnWeight;
    let weight = read_column::<guild::Entity, i32>(db, weight, id).await?;
    Ok(weight.map(|weight| weight.clamp(0, HEAVIEST_WARN)))
}

/// The sanction as the pages and the journals say it.
// Bot: autoSanction.ts, `autoSanctionLabel`.
pub fn label(action: &str, duration_min: Option<i32>) -> String {
    let lasts = match duration_min.filter(|minutes| *minutes != 0) {
        Some(minutes) if minutes % 1440 == 0 => format!(" {} j", minutes / 1440),
        Some(minutes) if minutes % 60 == 0 => format!(" {} h", minutes / 60),
        Some(minutes) => format!(" {minutes} min"),
        None if matches!(action, "BAN" | "JAIL") => " permanent".to_string(),
        None => String::new(),
    };
    match action {
        "DELETE" => "Message supprimé".to_string(),
        "WARN" => "Avertissement".to_string(),
        "KICK" => "Expulsion".to_string(),
        "SOFTBAN" => "Softban".to_string(),
        "BAN" => format!("Bannissement{lasts}"),
        "JAIL" => format!("Quarantaine{lasts}"),
        _ => format!("Timeout{lasts}"),
    }
}
