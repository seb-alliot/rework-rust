//! The sanctions given from Discord itself, without the bot: its audit log tells them, and
//! they go in the record too. What the bot does is written by who asked it, whichever of
//! the two bots or the dashboard did: all three are the same account.
// Bot: moderation.module.ts.
use runique::{
    chrono::{DateTime, TimeDelta},
    prelude::*,
    translation::Lang,
};
use twilight_model::{
    gateway::event::Event,
    guild::audit_log::{AuditLogChange, AuditLogEntry, AuditLogEventType},
    util::Timestamp,
};

use base_database::db::now;
use base_discord::{Refusal, server_content::server};
use discord_shared::{checks::failures::Failed, module::Heard, turns::wait_for_turn};
use guild_core::language;
use guild_moderation::{
    applied_sanctions::{
        Person,
        by_hand::{Done, keep},
    },
    bot_texts::said,
};

/// A silence that ends sooner is one being lifted.
const SHORTEST_SILENCE: TimeDelta = TimeDelta::seconds(1);

struct ByHand {
    guild_id: String,
    target_id: String,
    moderator_id: String,
    /// Empty when none was given.
    reason: String,
    done: Done,
}

pub async fn on_entry(heard: &Heard) -> Result<(), Failed> {
    let Event::GuildAuditLogEntryCreate(entry) = &heard.event else {
        return Ok(());
    };
    let (Some(done), Some(guild), Some(by), Some(target)) = (
        done_in(entry),
        entry.guild_id,
        entry.user_id,
        entry.target_id,
    ) else {
        return Ok(());
    };
    if by.get() == target.get() {
        return Ok(());
    }
    let reason = entry.reason.as_deref().unwrap_or_default();
    let told = ByHand {
        guild_id: guild.to_string(),
        target_id: target.to_string(),
        moderator_id: by.to_string(),
        reason: reason.trim().to_string(),
        done,
    };
    // Discord is asked for names: not in the place of the next events.
    let db = heard.engine.db.clone();
    tokio::spawn(async move {
        if let Err(error) = told.follow(&db).await {
            let (guild_id, target_id) = (&told.guild_id, &told.target_id);
            tracing::error!(%error, guild_id, target_id, "sanction manuelle non enregistrée");
        }
    });
    Ok(())
}

/// `None` for what is no sanction: a nickname, a role.
fn done_in(entry: &AuditLogEntry) -> Option<Done> {
    match entry.action_type {
        AuditLogEventType::MemberKick => Some(Done::Kicked),
        AuditLogEventType::MemberBanAdd => Some(Done::Banned),
        AuditLogEventType::MemberUpdate => entry.changes.iter().find_map(|change| match change {
            AuditLogChange::CommunicationDisabledUntil { new, .. } => Some(silenced(*new)),
            _ => None,
        }),
        _ => None,
    }
}

fn silenced(until: Option<Timestamp>) -> Done {
    let until = until.and_then(|until| DateTime::from_timestamp_micros(until.as_micros()));
    match until.map(|until| until.naive_utc()) {
        Some(until) if until > now() + SHORTEST_SILENCE => Done::SilencedUntil(until),
        _ => Done::Unsilenced,
    }
}

impl ByHand {
    async fn follow(&self, db: &ADb) -> Result<(), Failed> {
        let (guild_id, target_id) = (self.guild_id.as_str(), self.target_id.as_str());
        let bot_id = server::bot_id().await.map_err(Refusal::from)?;
        if bot_id == self.moderator_id {
            return Ok(());
        }
        // A silence given then lifted is written in that order.
        let _turn = wait_for_turn(format!("by_hand:{guild_id}:{target_id}")).await;
        let (target, moderator, lang) = tokio::join!(
            named(target_id),
            named(&self.moderator_id),
            language::spoken_on(db, guild_id),
        );
        let usual;
        let reason: &str = match self.reason.as_str() {
            "" => {
                usual = usual_reason(self.done, lang);
                &usual
            }
            given => given,
        };
        keep(db, guild_id, (&target, &moderator), reason, self.done).await?;
        Ok(())
    }
}

fn usual_reason(done: Done, lang: Lang) -> String {
    let key = match done {
        Done::Kicked => "x2_moderation_module_manual_kick",
        Done::Banned => "x2_moderation_module_manual_ban",
        Done::SilencedUntil(_) => "x2_moderation_module_manual_timeout",
        Done::Unsilenced => "x2_moderation_module_timeout_removed",
    };
    said(lang, key, &[])
}

/// Who was just kicked or banned isn't on the server any more: the account is asked for.
async fn named(user_id: &str) -> Person {
    let tag = match server::ask_user(user_id).await {
        Ok(account) => account.map(|account| account.tag()),
        Err(error) => {
            tracing::warn!(%error, user_id, "compte illisible pour une sanction manuelle");
            None
        }
    };
    let tag = tag.unwrap_or_else(|| format!("Utilisateur {user_id}"));
    Person::new(user_id, tag)
}
