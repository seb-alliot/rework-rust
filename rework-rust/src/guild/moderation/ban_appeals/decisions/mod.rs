//! Judging an appeal: the verdict on each sanction it contests, then the decision the
//! member is told of.
// Bot: banAppealService.ts, `decideAppeal`.
pub mod items;
mod told_member;
pub mod way_back;

use runique::{prelude::*, utils::aliases::ADb};

use super::{
    member_messages::Sender,
    server_rules::ServerRules,
    staff_message::{is_open, items_of, refresh},
};
use crate::{applied_sanctions::Person, bot_texts::said};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::{create_or_change, now};
use base_web::response::Failure;
use entities_sanctions::{
    ban_appeal::{ActiveModel, BanAppealStatus, Column, Entity, Model},
    ban_appeal_blacklist as blacklist,
    ban_appeal_sanction::{AppealItemOutcome, Model as Contested},
};
use guild_core::network::data_server;
use items::apply;

#[derive(Clone, Copy, PartialEq)]
pub enum Decision {
    Accepted,
    Denied,
    DeniedForGood,
}

impl Decision {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "ACCEPTED" => Self::Accepted,
            "DENIED" => Self::Denied,
            "DENIED_PERMANENT" => Self::DeniedForGood,
            _ => return None,
        })
    }

    fn status(self) -> BanAppealStatus {
        match self {
            Self::Accepted => BanAppealStatus::Accepted,
            Self::Denied => BanAppealStatus::Denied,
            Self::DeniedForGood => BanAppealStatus::DeniedPermanent,
        }
    }

    /// The verdict on a sanction nobody judged on its own.
    fn usual_outcome(self) -> AppealItemOutcome {
        match self {
            Self::Accepted => AppealItemOutcome::Archived,
            Self::Denied => AppealItemOutcome::Upheld,
            Self::DeniedForGood => AppealItemOutcome::Locked,
        }
    }
}

/// What the staff decided, and why.
pub struct Judgement<'a> {
    pub appeal_id: &'a str,
    pub decision: Decision,
    pub by: &'a Person,
    pub reason: Option<&'a str>,
    /// By contested sanction; the others follow the decision.
    pub outcomes: HashMap<String, AppealItemOutcome>,
}

/// Closes the appeal. The caller has checked that who asks may.
pub async fn decide(db: &ADb, guild_id: &str, judgement: Judgement<'_>) -> Result<Model, Failure> {
    let data_id = data_server(db, guild_id).await;
    let appeal = open_appeal(db, &data_id, judgement.appeal_id).await?;
    let rules = ServerRules::of(db, guild_id).await?;
    let items = items_of(db, &appeal.id).await?;
    // Refused before anything is done, not halfway.
    if rules.excludes_who_sanctioned() && items.iter().any(|item| is_by(item, judgement.by)) {
        return Err(refused("y6_appeal_conflict"));
    }
    close(db, &data_id, &judgement).await?;

    for item in &items {
        let chosen = judgement.outcomes.get(&item.id).cloned();
        let outcome = chosen.unwrap_or_else(|| judgement.decision.usual_outcome());
        if outcome == AppealItemOutcome::Pending {
            continue;
        }
        let judged = apply(
            db,
            guild_id,
            &appeal,
            item,
            outcome,
            judgement.by,
            judgement.reason,
        );
        if let Err(error) = judged.await {
            let item_id = &item.id;
            tracing::warn!(?error, item_id, "verdict sur une sanction non appliqué");
        }
    }
    if judgement.decision == Decision::DeniedForGood {
        bar(db, &data_id, &appeal.user_id, &judgement).await?;
    }

    let sender = Sender::of(db, guild_id).await;
    let told = told_member::Verdict {
        db,
        sender: &sender,
        rules: &rules,
        appeal: &appeal,
        judgement: &judgement,
    };
    let is_told = told.tell(&data_id, items.is_empty()).await?;
    let decided = ActiveModel {
        id: Set(appeal.id.clone()),
        dm_delivered: Set(is_told),
        ..Default::default()
    }
    .update(db)
    .await?;
    refresh(db, guild_id, &decided).await;
    announce(
        guild_id,
        &BusinessEvent::BanAppealDecided {
            appeal_id: decided.id.clone(),
            user_id: decided.user_id.clone(),
            user_tag: decided
                .user_tag
                .clone()
                .unwrap_or_else(|| decided.user_id.clone()),
            staff_id: judgement.by.id.clone(),
            decision: decided.status.db_value(),
            reason: judgement.reason.unwrap_or_default().to_string(),
        },
    );
    Ok(decided)
}

/// The appeal, still to be decided.
pub(super) async fn open_appeal(
    db: &ADb,
    data_id: &str,
    appeal_id: &str,
) -> Result<Model, Failure> {
    let appeal = search!(Entity => Id eq appeal_id, GuildId eq data_id)
        .first(db)
        .await?;
    let appeal = appeal.ok_or_else(|| refused("y6_appeal_not_found"))?;
    if is_open(&appeal.status) {
        Ok(appeal)
    } else {
        Err(refused("y6_appeal_already_decided"))
    }
}

/// Writes the decision before what follows from it: of two people deciding at once,
/// only one lifts the ban and writes to the member.
async fn close(db: &ADb, data_id: &str, judgement: &Judgement<'_>) -> Result<(), Failure> {
    let decided = ActiveModel {
        status: Set(judgement.decision.status()),
        decided_by_user_id: Set(Some(judgement.by.id.clone())),
        decided_by_tag: Set(Some(judgement.by.tag.clone())),
        decision_reason: Set(judgement.reason.map(str::to_string)),
        decided_at: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    let decided = Entity::update_many()
        .set(decided)
        .filter(Column::Id.eq(judgement.appeal_id))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.is_in([BanAppealStatus::Pending, BanAppealStatus::NeedsInfo]))
        .exec(db)
        .await?;
    if decided.rows_affected == 0 {
        return Err(refused("y6_appeal_already_decided"));
    }
    Ok(())
}

/// Takes no other appeal from the member.
async fn bar(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    judgement: &Judgement<'_>,
) -> Result<(), DbErr> {
    let reason = judgement.reason.unwrap_or("Refus définitif de l'appel");
    let barred = blacklist::ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        reason: Set(Some(reason.to_string())),
        added_by_user_id: Set(Some(judgement.by.id.clone())),
        added_by_tag: Set(Some(judgement.by.tag.clone())),
        ..Default::default()
    };
    let key = [blacklist::Column::GuildId, blacklist::Column::UserId];
    create_or_change(db, barred, &key).await?;
    Ok(())
}

pub(super) fn is_by(item: &Contested, staff: &Person) -> bool {
    item.moderator_user_id.as_deref() == Some(staff.id.as_str())
}

/// A refusal in the words of the bot.
pub(super) fn refused(key: &str) -> Failure {
    let why = said(runique::translation::current_lang(), key, &[]);
    Failure::refused(StatusCode::CONFLICT, &why)
}
