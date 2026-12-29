//! Telling a member how to contest the sanction they got.
use runique::urlencoding::encode;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    member_messages::{About, Sender},
    server_rules::ServerRules,
    wording::kind_label,
};
use crate::bot_texts::said;
use base_settings::SETTINGS;
use base_writing::sent_values::cut_text;
use entities_sanctions::sanction;

const LONGEST_REASON: usize = 500;

/// Once the sanction is in the record, for one that leaves the member on the server.
pub(crate) async fn tell(db: &ADb, guild_id: &str, given: &sanction::Model) {
    let rules = match ServerRules::of(db, guild_id).await {
        Ok(rules) => rules,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réglages des appels non lus");
            return;
        }
    };
    let is_told = rules
        .0
        .as_ref()
        .is_some_and(|saved| saved.enabled && saved.notify_on_sanction_dm);
    let kind = given.kind.db_value();
    if !is_told || !rules.contestable().contains(&kind) {
        return;
    }
    let sender = Sender::of(db, guild_id).await;
    let lang = sender.lang;
    let link = format!("{}?sanction={}", page_of(guild_id), encode(&given.id));
    let reason = cut_text(&given.reason, LONGEST_REASON);
    let label = kind_label(kind, lang);
    let message = [
        said(lang, "y6_appeal_intro_default", &[("server", &sender.name)]),
        said(lang, "y6_appeal_sanction_type", &[("type", &label)]),
        said(lang, "y6_appeal_sanction_reason", &[("reason", reason)]),
        String::new(),
        said(lang, "y6_appeal_sanction_contest", &[("link", &link)]),
    ];
    let message = message.join("\n");
    sender
        .write(db, &given.target_user_id, About::Sanction, &message)
        .await;
}

/// Before the ban: once banned, the member may share no server with the bot and be out
/// of its reach.
pub async fn tell_before_ban(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let rules = ServerRules::of(db, guild_id).await?;
    let is_told = rules
        .0
        .is_some_and(|saved| saved.enabled && saved.notify_on_ban_dm);
    if !is_told {
        return Ok(());
    }
    let sender = Sender::of(db, guild_id).await;
    let about = [
        ("server", sender.name.as_str()),
        ("link", &page_of(guild_id)),
    ];
    let message = said(sender.lang, "y6_appeal_ban_dm", &about);
    sender.write(db, user_id, About::Sanction, &message).await;
    Ok(())
}

/// Where the members of the server appeal.
pub(super) fn page_of(guild_id: &str) -> String {
    format!("{}/appeal/{guild_id}", SETTINGS.dashboard_url)
}
