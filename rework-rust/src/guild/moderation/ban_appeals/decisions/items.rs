//! The verdict on one contested sanction, done as from the page of the sanctions.
use runique::{prelude::*, utils::aliases::ADb};

use super::{is_by, refused};
use crate::{
    applied_sanctions::Person,
    ban_appeals::{server_rules::ServerRules, staff_message::refresh},
    bot_texts::said,
    given_sanctions::sanction_changes::{Change, change_sanctions, delete},
};
use base_database::db::now;
use base_discord::{
    members::{bans, sanctions},
    server_content::server,
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_sanctions::{
    ban_appeal::{self as appeal, Model as Appeal},
    ban_appeal_sanction::{
        ActiveModel, AppealItemOutcome, Entity, Model as Contested, SanctionType,
    },
    sanction::{self, SanctionStatus},
};
use guild_core::{language, network::data_server};

const LONGEST_NOTE: usize = 500;

/// Judges the contested sanction `item_id` alone; the appeal stays open.
pub async fn judge_one(
    db: &ADb,
    guild_id: &str,
    (appeal_id, item_id): (&str, &str),
    outcome: AppealItemOutcome,
    by: &Person,
    note: Option<&str>,
) -> Result<Contested, Failure> {
    let data_id = data_server(db, guild_id).await;
    let item = search!(Entity =>
        Id eq item_id, AppealId eq appeal_id, GuildId eq data_id.as_str())
    .first(db)
    .await?;
    let Some(item) = item else {
        let why = runique::translation::t("api.appeal_item_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let rules = ServerRules::of(db, guild_id).await?;
    if rules.excludes_who_sanctioned() && is_by(&item, by) {
        let why = runique::translation::t("api.appeal_own_sanction");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let found = search!(appeal::Entity => Id eq appeal_id, GuildId eq data_id)
        .first(db)
        .await?;
    let found = found.ok_or_else(|| refused("y6_appeal_not_found"))?;
    let judged = apply(db, guild_id, &found, &item, outcome, by, note).await?;
    refresh(db, guild_id, &found).await;
    Ok(judged)
}

/// Does what the verdict asks to the sanction, then writes the verdict.
pub(super) async fn apply(
    db: &ADb,
    guild_id: &str,
    appeal: &Appeal,
    item: &Contested,
    outcome: AppealItemOutcome,
    by: &Person,
    note: Option<&str>,
) -> Result<Contested, Failure> {
    let note = note
        .map(|note| cut_text(note.trim(), LONGEST_NOTE))
        .filter(|note| !note.is_empty());
    if let Some(sanction_id) = item.sanction_id.as_deref() {
        let data_id = appeal.guild_id.as_str();
        let ids = [sanction_id];
        let user_id = appeal.user_id.as_str();
        match outcome {
            AppealItemOutcome::Archived => {
                let why = Some(note.unwrap_or("Appel accepté"));
                change_sanctions(db, by, data_id, Change::Archive, &ids, why).await?;
                end(db, data_id, sanction_id, by).await?;
                lift(db, guild_id, user_id, &item.sanction_type, by).await;
            }
            AppealItemOutcome::Deleted => {
                lift(db, guild_id, user_id, &item.sanction_type, by).await;
                delete(db, by, data_id, &ids).await?;
            }
            AppealItemOutcome::Locked => {
                let why = Some(note.unwrap_or("Appel refusé définitivement"));
                change_sanctions(db, by, data_id, Change::Lock, &ids, why).await?;
            }
            AppealItemOutcome::Upheld | AppealItemOutcome::Pending => {}
        }
    }

    let is_judged = outcome != AppealItemOutcome::Pending;
    let judged = ActiveModel {
        id: Set(item.id.clone()),
        outcome: Set(outcome),
        outcome_note: Set(note.map(str::to_string)),
        decided_at: Set(is_judged.then(now)),
        decided_by_user_id: Set(is_judged.then(|| by.id.clone())),
        decided_by_tag: Set(is_judged.then(|| by.tag.clone())),
        ..Default::default()
    };
    Ok(judged.update(db).await?)
}

/// A cancelled sanction has nothing left to end by itself later.
async fn end(db: &ADb, data_id: &str, sanction_id: &str, by: &Person) -> Result<(), DbErr> {
    let ended = sanction::ActiveModel {
        status: Set(SanctionStatus::Resolved),
        resolved_at: Set(Some(now())),
        resolution_note: Set(Some(format!("Contestation acceptée par {}", by.tag))),
        updated_at: Set(now()),
        ..Default::default()
    };
    sanction::Entity::update_many()
        .set(ended)
        .filter(sanction::Column::Id.eq(sanction_id))
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .exec(db)
        .await?;
    Ok(())
}

/// Ends on Discord what the sanction still does: a ban or a silence. The verdict holds
/// even when Discord refuses.
async fn lift(db: &ADb, guild_id: &str, user_id: &str, kind: &SanctionType, by: &Person) {
    let lang = language::spoken_on(db, guild_id).await;
    let reason = said(lang, "y6_appeal_accepted_by", &[("staff", &by.tag)]);
    let lifted = async {
        match kind {
            SanctionType::Ban | SanctionType::TempBan => {
                if bans::of(guild_id, user_id).await?.is_some() {
                    sanctions::unban(guild_id, user_id, &reason).await?;
                }
            }
            SanctionType::Timeout => {
                let member = server::ask_member(guild_id, user_id).await?;
                if member.is_some_and(|member| member.is_silenced()) {
                    sanctions::time_out(guild_id, user_id, None, &reason).await?;
                }
            }
            _ => {}
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = lifted.await {
        tracing::warn!(
            ?error,
            guild_id,
            user_id,
            "effet d'une sanction annulée non levé"
        );
    }
}
