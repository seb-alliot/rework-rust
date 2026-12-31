//! The invitation that lets a member back on the server they were banned from.
use runique::prelude::*;

use crate::{
    bot_invitations::{open_for_one, source_of},
    bot_texts::said,
};
use guild_core::language;

/// Its address, in the channel the server chose or in the first one that allows it;
/// `None` when no channel does.
pub async fn open(db: &ADb, guild_id: &str, chosen: Option<&str>) -> Option<String> {
    let lang = language::spoken_on(db, guild_id).await;
    let reason = said(lang, "y6_appeal_invite_reason", &[]);
    open_for_one(db, guild_id, chosen, &reason, source_of("Appel", "Ban")).await
}
