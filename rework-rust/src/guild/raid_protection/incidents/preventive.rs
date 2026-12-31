//! The silence a trusted member gave while waiting for the staff: it becomes the sanction
//! of who accepts the report, or is lifted.
// Bot: reportService.ts, `settlePreventive`.
use runique::{prelude::*, translation::Lang};

use super::decision::Settled;
use crate::public_journal;
use base_database::db::now;
use base_discord::{members::sanctions, server_content::server};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_sanctions::sanction::{ActiveModel, Entity, Model, SanctionStatus};
use guild_moderation::bot_texts::said;

/// What the bot starts the reason of such a silence with.
pub const PREFIX: &str = "[Signalement]";
const LONGEST_REASON: usize = 1000;

pub(super) async fn settle(db: &ADb, settled: &Settled, lang: Lang) -> Result<(), Failure> {
    let Some(id) = settled.incident.preventive_sanction_id.as_deref() else {
        return Ok(());
    };
    let given = search!(Entity => Id eq id, GuildId eq settled.incident.guild_id.as_str())
        .first(db)
        .await?;
    match given {
        Some(given) if settled.is_accepted => confirm(db, settled, given, lang).await,
        Some(given) => lift(db, settled, given, lang).await,
        None => Ok(()),
    }
}

/// It joins the public journal, which it had skipped.
async fn confirm(db: &ADb, settled: &Settled, given: Model, lang: Lang) -> Result<(), Failure> {
    let confirmed = said(lang, "rpi_preventive_confirmed", &[]);
    let reason = given.reason.replacen(PREFIX, &confirmed, 1);
    let confirmed = ActiveModel {
        moderator_user_id: Set(settled.moderator.id.clone()),
        moderator_tag: Set(Some(settled.moderator.tag.clone())),
        reason: Set(cut_text(&reason, LONGEST_REASON).to_string()),
        ..given.into()
    };
    let confirmed = confirmed.update(db).await?;
    public_journal::publish_silence(db, &settled.guild_id, &confirmed, lang).await
}

async fn lift(db: &ADb, settled: &Settled, given: Model, lang: Lang) -> Result<(), Failure> {
    let why = said(lang, "rpi_preventive_lifted", &[]);
    let guild_id = settled.guild_id.as_str();
    let user_id = settled.incident.target_id.as_str();
    let lifted = async {
        let target = server::ask_member(guild_id, user_id).await?;
        if target.is_some_and(|target| target.is_silenced()) {
            sanctions::time_out(guild_id, user_id, None, &why).await?;
        }
        Ok::<_, base_discord::DiscordError>(())
    };
    if let Err(error) = lifted.await {
        tracing::warn!(%error, guild_id, user_id, "silence préventif non levé sur Discord");
    }
    let lifted = ActiveModel {
        status: Set(SanctionStatus::Resolved),
        resolved_at: Set(Some(now())),
        next_action_at: Set(None),
        resolution_note: Set(Some(why.clone())),
        archived_at: Set(Some(now())),
        archived_by_user_id: Set(Some(settled.moderator.id.clone())),
        archive_reason: Set(Some(why)),
        ..given.into()
    };
    lifted.update(db).await?;
    Ok(())
}
