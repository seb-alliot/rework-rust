//! What the staff decided about a detection. Each detection left a sample of
//! what raised it; the decision labels it, and the bot learns from the labels.
use runique::{prelude::*, utils::aliases::ADb};

use base::{
    bot::told::after_write::{self, tell_bot},
    common::database::db::now,
};
use entities_protection::dc_detection_sample::{Column, Entity};

#[derive(Clone, Copy)]
pub enum Decision {
    /// The accounts were linked: the detection was right.
    Confirmed,
    Dismissed,
}

impl Decision {
    fn label(self) -> &'static str {
        match self {
            Self::Confirmed => "TRUE_POSITIVE",
            Self::Dismissed => "FALSE_POSITIVE",
        }
    }
}

/// The server a decision is about: its own identifier, which the bot knows it
/// by, and the one its data is kept under.
#[derive(Clone, Copy)]
pub struct Server<'a> {
    pub own: &'a str,
    pub data: &'a str,
}

/// Labels the latest sample still waiting of each of `accounts`. A decision
/// that can't be saved only costs the bot a lesson.
pub async fn label_samples(
    db: &ADb,
    server: Server<'_>,
    accounts: &[&str],
    decision: Decision,
    moderator_id: &str,
) {
    match label_latest(db, server.data, accounts, decision, moderator_id).await {
        // Accounts never detected leave nothing to learn from.
        Ok(false) => {}
        Ok(true) => tell_bot(server.own, after_write::DETECTION_DECISIONS),
        Err(error) => tracing::warn!(%error, "décision sur une détection non enregistrée"),
    }
}

/// Takes back the last dismissal of `account`: the staff put the detection
/// back, it must not teach the bot anymore.
pub async fn dismissal_undone(db: &ADb, server: Server<'_>, account: &str) {
    match unlabel_last_dismissal(db, server.data, account).await {
        Ok(false) => {}
        Ok(true) => tell_bot(server.own, after_write::DETECTION_DECISIONS),
        Err(error) => tracing::warn!(%error, "rejet d'une détection non annulé"),
    }
}

/// Whether a sample got the label.
async fn label_latest(
    db: &ADb,
    data_id: &str,
    accounts: &[&str],
    decision: Decision,
    moderator_id: &str,
) -> Result<bool, DbErr> {
    let waiting: Vec<(String, String)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::UserId])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(accounts.iter().copied()))
        .filter(Column::Label.is_null())
        .order_by_desc(Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    let mut seen: Vec<&str> = Vec::new();
    let mut latest: Vec<&str> = Vec::new();
    for (id, account) in &waiting {
        if !seen.contains(&account.as_str()) {
            seen.push(account);
            latest.push(id);
        }
    }
    if latest.is_empty() {
        return Ok(false);
    }
    Entity::update_many()
        .col_expr(Column::Label, Expr::value(decision.label()))
        .col_expr(Column::DecidedByUserId, Expr::value(moderator_id))
        .col_expr(Column::DecidedAt, Expr::value(now()))
        .filter(Column::Id.is_in(latest))
        .exec(db)
        .await?;
    Ok(true)
}

/// Whether the account had a dismissal to take back.
async fn unlabel_last_dismissal(db: &ADb, data_id: &str, account: &str) -> Result<bool, DbErr> {
    let last: Option<String> = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(account))
        .filter(Column::Label.eq(Decision::Dismissed.label()))
        .order_by_desc(Column::DecidedAt)
        .into_tuple()
        .one(db)
        .await?;
    let Some(last) = last else {
        return Ok(false);
    };
    Entity::update_many()
        .col_expr(Column::Label, Expr::value(None::<String>))
        .col_expr(Column::DecidedByUserId, Expr::value(None::<String>))
        .col_expr(Column::DecidedAt, Expr::value(None::<NaiveDateTime>))
        .filter(Column::Id.eq(last))
        .exec(db)
        .await?;
    Ok(true)
}
