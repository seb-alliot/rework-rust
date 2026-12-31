//! The sanctions of a group, followed as its accounts come, write, and are pardoned.
// Bot: linkedAccounts.module.ts.
use runique::prelude::*;
use twilight_model::{
    gateway::event::Event,
    guild::audit_log::{AuditLogChange, AuditLogEventType},
};

use base_discord::server_content::server::Member;
use discord_shared::{
    checks::failures::Failed, messages::described::AsDescribed, module::Heard,
    server::recent_bans::RecentBans,
};
use entities_sanctions::sanction::SanctionType;
use guild_moderation::applied_sanctions::linked_accounts::{self, lift_group_of};

static RECENT: LazyLock<RecentBans> = LazyLock::new(RecentBans::default);

pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberAdd(add) = &heard.event else {
        return Ok(());
    };
    let Some(member) = add.member.as_described::<Member>() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    let guild_id = add.guild_id.to_string();
    Ok(linked_accounts::on_arrival(&heard.engine.db, &guild_id, &member).await?)
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    let user_id = message.author.id.to_string();
    Ok(linked_accounts::on_message(&heard.engine.db, guild_id, &user_id).await?)
}

pub async fn on_ban(heard: &Heard) -> Result<(), Failed> {
    let Some(ban) = RECENT.lifted(&heard.event) else {
        return Ok(());
    };
    let (guild_id, user_id) = (ban.guild_id.to_string(), ban.user.id.to_string());
    let kinds = [SanctionType::Ban, SanctionType::TempBan];
    Ok(lift_group_of(&heard.engine.db, &guild_id, &user_id, &kinds).await?)
}

/// A silence lifted before its end; one that ends by itself is told by nothing.
pub async fn on_audit_entry(heard: &Heard) -> Result<(), Failed> {
    let (Event::GuildAuditLogEntryCreate(entry), Some(guild_id)) = (&heard.event, &heard.guild_id)
    else {
        return Ok(());
    };
    let is_lifted = |change: &AuditLogChange| match change {
        AuditLogChange::CommunicationDisabledUntil {
            new: None,
            old: Some(old),
        } => old.as_secs() > Utc::now().timestamp(),
        _ => false,
    };
    let is_member = matches!(entry.action_type, AuditLogEventType::MemberUpdate);
    let (true, Some(user_id)) = (
        is_member && entry.changes.iter().any(is_lifted),
        entry.target_id,
    ) else {
        return Ok(());
    };
    let kinds = [SanctionType::Timeout];
    Ok(lift_group_of(&heard.engine.db, guild_id, &user_id.to_string(), &kinds).await?)
}
