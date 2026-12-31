//! The sanction of a form once it is sent.
// Bot: interactionHandler.ts, `sanction_modal:`.
use runique::prelude::*;

use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server,
};
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    sending::calls::FormCall,
};
use entities_sanctions::sanction::{self, SanctionType};
use guild_core::network::data_server_of;
use guild_moderation::applied_sanctions::{Deed, Person};

use super::{DURATION, Kind, REASON, REMOVES_INVITATIONS, SENT};
use crate::{
    giving::{self, Asked},
    stopped::Stopped,
};

const NOBODY: &str = "Utilisateur inconnu";
const IMPOSSIBLE: &str = "b1_action_impossible";

pub async fn receive(call: &FormCall) -> Result<(), Failed> {
    let sent = call.custom_id.strip_prefix(SENT).unwrap_or_default();
    let Some((kind, user_id)) = sent.split_once(':') else {
        return Ok(());
    };
    let (Some(kind), Some(guild_id)) = (Kind::named(kind), call.guild_id.as_deref()) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let embed = match give(call, guild_id, user_id, kind).await {
        Ok(embed) => embed,
        Err(stopped) => {
            stopped
                .shown(call.lang, "b1_error", "b1_unknown_error")
                .await
        }
    };
    call.edit_answer(&Message::embed(embed)).await
}

async fn give(
    call: &FormCall,
    guild_id: &str,
    user_id: &str,
    kind: Kind,
) -> Result<Embed, Stopped> {
    let lang = call.lang;
    if !may_moderate(call, guild_id).await? {
        return Err(Stopped::refused(lang, IMPOSSIBLE, "sfm_no_permission"));
    }
    let account = server::ask_user(user_id).await.ok().flatten();
    let tag = account.map_or_else(|| NOBODY.to_string(), |account| account.tag());
    let target = Person::new(user_id, tag);
    let reason = call.text(REASON).unwrap_or_default();
    let removes_invitations = kind.sends_away() && call.is_checked(REMOVES_INVITATIONS);
    let asked = Asked::of(call, guild_id, target, reason, removes_invitations).await?;
    // The same limits as the command: the button of a case doesn't lift them.
    if asked.is_oneself() {
        return Err(asked.refused(IMPOSSIBLE, "b1_cannot_sanction_self"));
    }
    if asked.is_out_of_reach().await? {
        return Err(asked.refused(IMPOSSIBLE, "b1_cannot_sanction_higher"));
    }
    match kind {
        Kind::Warn => warn(&asked).await,
        Kind::TimeOut => time_out(&asked, call.text(DURATION).unwrap_or_default()).await,
        Kind::Kick => {
            asked.must_be_kickable().await?;
            asked.tell_before(SanctionType::Kick).await;
            let embed = asked
                .success("sfm_kick_done_title", "sfm_kick_done_desc", &[])
                .await;
            let done = giving::kick(&asked, &on_discord(&asked), embed).await?;
            Ok(done.embed)
        }
        Kind::Ban => {
            asked.must_be_bannable("b1_cannot_ban_member").await?;
            asked.tell_before(SanctionType::Ban).await;
            let embed = asked
                .success("sfm_ban_done_title", "sfm_ban_done_desc", &[])
                .await;
            let done = giving::ban(&asked, None, &on_discord(&asked), embed).await?;
            Ok(done.embed)
        }
    }
}

async fn warn(asked: &Asked<'_>) -> Result<Embed, Stopped> {
    asked.give(Deed::Warn { weight: None }, None).await?;
    let (db, guild_id) = (&asked.call.engine.db, asked.guild_id);
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let count = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId eq asked.target.id.as_str(),
        Kind eq SanctionType::Warn)
    .count(db)
    .await?;
    let count = count.to_string();
    let about = [("count", count.as_str())];
    let embed = asked.success("sfm_warn_done_title", "sfm_warn_done_desc", &about);
    Ok(embed.await)
}

async fn time_out(asked: &Asked<'_>, written: &str) -> Result<Embed, Stopped> {
    let lasts = asked.duration(written)?;
    if asked.member.is_none() {
        let absent = "b1_member_must_be_present_timeout";
        return Err(asked.refused("b1_member_not_found", absent));
    }
    let given = asked.give(Deed::TimeOut { lasts }, None).await?;
    let about = [("duration", written)];
    let mut embed = asked
        .success("sfm_timeout_done_title", "sfm_timeout_done_desc", &about)
        .await;
    if given.is_none() {
        asked.add_not_recorded(&mut embed);
    }
    Ok(embed)
}

/// What the journal of Discord keeps.
fn on_discord(asked: &Asked<'_>) -> String {
    let about = [
        ("reason", asked.reason.as_str()),
        ("tag", asked.moderator.tag.as_str()),
    ];
    asked.said("x2_ih_sanction_audit_reason", &about)
}
