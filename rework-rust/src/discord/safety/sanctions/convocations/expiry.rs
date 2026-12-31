//! What happens to who gave no sign before the deadline.
// Bot: convocationService.ts, `processExpiredConvocations`.
use runique::{chrono::TimeDelta, prelude::*};

use super::{EXPIRED, PENDING, shown, text};
use base_database::db::now;
use base_discord::{
    requests::messages::{Mentions, Message, post},
    server_content::{channels, server},
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use discord_shared::{checks::failures::Failed, server::servers::is_still_served};
use entities_team::convocation::{ActiveModel, Column, Entity, Model};
use guild_core::language;
use guild_moderation::applied_sanctions::{Deed, Order, Person, Reach, apply};

/// The most of them at once: the others wait for the next minute.
const AT_ONCE: usize = 50;
const SILENCED_FOR: TimeDelta = TimeDelta::hours(24);
const LONGEST_REASON: usize = 500;

/// Every minute.
pub async fn look(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let due = search!(Entity => Status eq PENDING, Deadline lte now(), asc Deadline)
        .all(db)
        .await?;
    let mut done = 0;
    for summoned in due {
        if done == AT_ONCE {
            break;
        }
        let Some(guild_id) = server_of(&summoned).await else {
            continue;
        };
        // The member may have answered since, or the other bot been here first.
        if !claim(db, &summoned.id).await? {
            continue;
        }
        done += 1;
        let summoned = Model {
            status: EXPIRED.to_string(),
            ..summoned
        };
        if let Err(error) = act(db, &guild_id, &summoned).await {
            let convocation = &summoned.id;
            tracing::error!(
                ?error,
                convocation,
                "échéance d'une convocation non appliquée"
            );
        }
    }
    Ok(())
}

/// The server the member was summoned on: in a network, the convocation only names the main
/// one. `None` when the bot doesn't serve it, or can't tell for now.
async fn server_of(summoned: &Model) -> Option<String> {
    if !is_still_served(&summoned.guild_id).await {
        return None;
    }
    let channel = channels::read(&summoned.channel_id).await.ok()?;
    // Its channel gone, only the main one is known.
    let Some(guild_id) = channel.and_then(|channel| channel.guild_id) else {
        return Some(summoned.guild_id.clone());
    };
    is_still_served(&guild_id).await.then_some(guild_id)
}

async fn claim(db: &ADb, id: &str) -> Result<bool, DbErr> {
    let expired = ActiveModel {
        status: Set(EXPIRED.to_string()),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    let done = Entity::update_many()
        .set(expired)
        .filter(Column::Id.eq(id))
        .filter(Column::Status.eq(PENDING))
        .exec(db)
        .await?;
    Ok(done.rows_affected > 0)
}

async fn act(db: &ADb, guild_id: &str, summoned: &Model) -> Result<(), Failure> {
    let (user_id, staff_id) = (summoned.user_id.as_str(), summoned.staff_id.as_str());
    let lang = language::spoken_on(db, guild_id).await;
    let deed = match summoned.expiry_action.as_str() {
        "WARN" => Some(Deed::Warn { weight: None }),
        "TIMEOUT" => Some(Deed::TimeOut {
            lasts: SILENCED_FOR,
        }),
        _ => None,
    };
    let outcome = match deed {
        Some(Deed::TimeOut { .. }) if !is_there(guild_id, user_id).await => "expired_gone",
        Some(deed) => {
            let (target, moderator) = tokio::join!(named(user_id), named(staff_id));
            let reason = text(lang, "sanction_reason", &[("reason", &summoned.reason)]);
            let order = Order {
                guild_id,
                target: &target,
                moderator: &moderator,
                reason: cut_text(&reason, LONGEST_REASON),
                reason_on_discord: None,
                evidence_links: &[],
                reach: Reach::Everywhere,
            };
            apply(db, order, deed).await?;
            match deed {
                Deed::Warn { .. } => "expired_warn",
                _ => "expired_timeout",
            }
        }
        None if summoned.expiry_action == "NONE" => "expired_none",
        None => "expired_alert",
    };
    if let Some(thread_id) = &summoned.thread_id {
        let said = text(lang, outcome, &[("user", user_id), ("staff", staff_id)]);
        let said = Message::text(said).notifying(Mentions::of_member(staff_id));
        if let Err(error) = post(thread_id, &said).await {
            tracing::warn!(%error, thread_id, "échéance non annoncée dans le fil");
        }
    }
    shown::refresh(summoned, lang).await;
    Ok(())
}

async fn is_there(guild_id: &str, user_id: &str) -> bool {
    let member = server::ask_member(guild_id, user_id).await;
    member.is_ok_and(|member| member.is_some())
}

async fn named(user_id: &str) -> Person {
    let account = server::ask_user(user_id).await.ok().flatten();
    let tag = account.map_or_else(|| user_id.to_string(), |account| account.tag());
    Person::new(user_id, tag)
}
