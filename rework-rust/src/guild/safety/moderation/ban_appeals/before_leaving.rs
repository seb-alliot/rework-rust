//! Telling a member how to contest a sanction that makes them leave, before it is done:
//! gone, they may share no server with the bot and be out of its reach.
// Bot: banAppealService.ts, `sendPreActionAppealDM`.
use runique::prelude::*;

use super::{
    contest_notice::page_of,
    member_messages::{About, Sender},
    server_rules::ServerRules,
};
use crate::bot_texts::said;
use entities_sanctions::sanction::SanctionType;

/// Nothing here can hold the sanction back.
pub async fn tell(db: &ADb, guild_id: &str, user_id: &str, kind: &SanctionType) {
    let rules = match ServerRules::of(db, guild_id).await {
        Ok(rules) => rules,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réglages des appels non lus");
            return;
        }
    };
    let is_told = rules.0.as_ref().is_some_and(|saved| {
        let is_ban = matches!(kind, SanctionType::Ban);
        saved.enabled && (saved.notify_on_sanction_dm || is_ban && saved.notify_on_ban_dm)
    });
    if !is_told || !rules.contestable().contains(&kind.db_value()) {
        return;
    }
    let intro = match kind {
        SanctionType::Kick => "y6_appeal_intro_kick",
        SanctionType::Ban => "y6_appeal_intro_ban",
        SanctionType::TempBan => "y6_appeal_intro_temp_ban",
        SanctionType::Softban => "y6_appeal_intro_softban",
        _ => "y6_appeal_intro_default",
    };
    let sender = Sender::of(db, guild_id).await;
    let intro = said(sender.lang, intro, &[("server", &sender.name)]);
    let about = [("intro", intro.as_str()), ("link", &page_of(guild_id))];
    let message = said(sender.lang, "y6_appeal_pre_dm", &about);
    sender.write(db, user_id, About::Sanction, &message).await;
}
