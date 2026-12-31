//! What Discord's own AutoMod did, written for the dashboard, and the warn a server may ask
//! for besides.
// Bot: autoModService.ts, `recordDiscordAutoModEvent`.
use runique::prelude::*;
use twilight_model::{
    gateway::payload::incoming::AutoModerationActionExecution as Execution,
    guild::auto_moderation::AutoModerationActionType as Did,
};

use super::{
    marks::{self, Mark},
    rules::Rule,
};
use base_discord::server_content::server;
use base_writing::sent_values::cut_text;
use entities_protection::{auto_mod_config::Model as Filters, discord_auto_mod_event};
use guild_moderation::applied_sanctions::{
    Person, Source,
    by_filter::{Chosen, give},
};

const LONGEST_NAME: usize = 200;
const LONGEST_CONTENT: usize = 500;
const LONGEST_PASSAGE: usize = 80;
const WARN: &str = "WARN";

/// Writes it once: a rule that blocks and alerts makes two events for one message, and only
/// what it does first counts.
pub async fn record(
    engine: &AEngine,
    guild_id: &str,
    execution: &Execution,
    rule: &Rule,
    filters: &Filters,
) {
    let did = execution.action.kind;
    let is_repeated = if rule.blocks() {
        did != Did::BlockMessage
    } else {
        did == Did::SendAlertMessage && rule.does_several()
    };
    if is_repeated {
        return;
    }
    let is_managed = rule.is_of_kotbo();
    let is_warned = !is_managed && filters.discord_rules_warn;
    let action = match did {
        Did::BlockMessage => "BLOCK",
        Did::Timeout => "TIMEOUT",
        _ => "ALERT",
    };
    let user_id = execution.user_id.to_string();
    let channel_id = execution.channel_id.map(|id| ToString::to_string(&id));
    if action != "ALERT" {
        let message_id = execution.message_id.map(|id| ToString::to_string(&id));
        let is_blocked = did == Did::BlockMessage;
        let mark = Mark {
            action: match did {
                Did::Timeout => "TIMEOUT",
                _ if is_warned => WARN,
                _ => "DELETE",
            },
            is_blocked,
            channel_id: channel_id.as_deref(),
            message_id: message_id.as_deref(),
        };
        marks::add(engine, guild_id, &user_id, mark).await;
    }

    let cut = |text: &str, longest: usize| cut_text(text, longest).to_string();
    let keyword = execution.matched_keyword.as_deref();
    let content = Some(execution.content.as_str()).filter(|content| !content.is_empty());
    let event = discord_auto_mod_event::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        rule_id: Set(ToString::to_string(&execution.rule_id)),
        rule_name: Set(cut(&rule.name, LONGEST_NAME)),
        trigger_type: Set(u8::from(execution.rule_trigger_type).into()),
        action: Set(action.to_string()),
        user_id: Set(user_id.clone()),
        channel_id: Set(channel_id),
        keyword: Set(keyword.map(|keyword| cut(keyword, LONGEST_NAME))),
        content: Set(content.map(|content| cut(content, LONGEST_CONTENT))),
        managed: Set(is_managed),
        ..<discord_auto_mod_event::ActiveModel as Default>::default()
    };
    if let Err(error) = event.insert(&engine.db).await {
        tracing::warn!(%error, guild_id, "passage de l'AutoMod Discord non journalisé");
    }
    if is_warned {
        warn(&engine.db, guild_id, &user_id, execution, rule).await;
    }
}

async fn warn(db: &ADb, guild_id: &str, user_id: &str, execution: &Execution, rule: &Rule) {
    let member = server::member(guild_id, user_id).await;
    let member = member
        .inspect_err(|error| tracing::warn!(%error, guild_id, "membre à avertir inconnu"))
        .ok();
    let member = member.as_deref().and_then(Option::as_ref);
    let target = member.map_or_else(|| Person::new(user_id, user_id), Person::from);
    let chosen = Chosen {
        action: WARN,
        duration_min: None,
        source: Source::Manual,
    };
    let matched = execution.matched_content.as_deref();
    let matched = matched.or(execution.matched_keyword.as_deref());
    let reason = reason_of(&rule.name, matched.unwrap_or_default());
    if let Err(failure) = give(db, guild_id, (&target, member), chosen, &reason).await {
        tracing::warn!(
            ?failure,
            guild_id,
            "avertissement de l'AutoMod Discord non posé"
        );
    }
}

/// The rule, and the passage it stopped.
fn reason_of(rule_name: &str, matched: &str) -> String {
    let words: Vec<&str> = matched.split_whitespace().collect();
    let words = words.join(" ");
    match cut_text(&words, LONGEST_PASSAGE) {
        "" => format!("[AutoMod Discord] {rule_name}"),
        passage => format!("[AutoMod Discord] {rule_name} : « {passage} »"),
    }
}
