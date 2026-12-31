//! The variables of a server, shared by its automations. `subject` is a member, or empty for
//! the whole server; `data_id` the server whose data it uses.
use runique::{aliases::ADb, prelude::*};
use sea_query::{ExprTrait, OnConflict, SimpleExpr};

use base_database::db::now;
use entities_automations::workflow_variable::{ActiveModel, Column, Entity};

/// Zero for one never written.
pub async fn read(db: &ADb, data_id: &str, name: &str, subject: &str) -> Result<f64, DbErr> {
    let kept = search!(Entity => GuildId eq data_id, Name eq name, SubjectKey eq subject)
        .into_select()
        .select_only()
        .column(Column::Value)
        .into_tuple::<f64>()
        .one(db)
        .await?;
    Ok(kept.unwrap_or_default())
}

/// Adds `amount`, and gives the total.
pub async fn add(
    db: &ADb,
    data_id: &str,
    name: &str,
    subject: &str,
    amount: f64,
) -> Result<f64, DbErr> {
    let total = Expr::col((Entity, Column::Value)).add(amount);
    write(db, data_id, name, subject, amount, total).await
}

/// Replaces what it was worth.
pub async fn set(
    db: &ADb,
    data_id: &str,
    name: &str,
    subject: &str,
    amount: f64,
) -> Result<f64, DbErr> {
    write(db, data_id, name, subject, amount, Expr::value(amount)).await
}

/// `first` for a variable never written, `then` for the others.
async fn write(
    db: &ADb,
    data_id: &str,
    name: &str,
    subject: &str,
    first: f64,
    then: SimpleExpr,
) -> Result<f64, DbErr> {
    let written = Entity::insert(ActiveModel {
        guild_id: Set(data_id.to_string()),
        name: Set(name.to_string()),
        subject_key: Set(subject.to_string()),
        value: Set(first),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::GuildId, Column::Name, Column::SubjectKey])
            .value(Column::Value, then)
            .update_column(Column::UpdatedAt)
            .to_owned(),
    )
    .exec_with_returning(db)
    .await?;
    Ok(written.value)
}
