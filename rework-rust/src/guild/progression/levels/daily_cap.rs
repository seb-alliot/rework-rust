//! The most XP a server lets a member gain in a day by being active. The day is the one in
//! UTC, noted on the line of the member beside what they gained in it.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use super::xp::new_line;
use crate::as_column;
use entities_progression::member_level::{ActiveModel, Column, Entity};

/// What is left to give of `amount` today, counted as given. In the transaction of the
/// gain, which holds the line of the member: two gains at once can't both take the rest.
pub(super) async fn allowed(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    amount: i64,
    cap: i64,
) -> Result<i64, DbErr> {
    if cap <= 0 {
        return Ok(amount);
    }
    Entity::insert(new_line(data_id, user_id))
        .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
        .exec_without_returning(transaction)
        .await?;
    let line = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .lock_exclusive()
        .one(transaction)
        .await?;
    let Some(line) = line else {
        return Ok(0);
    };
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let gained = if line.daily_xp_date.as_deref() == Some(today.as_str()) {
        i64::from(line.daily_xp)
    } else {
        0
    };
    let allowed = Ord::min(amount, Ord::max(0, cap - gained));
    if allowed > 0 {
        Entity::update_many()
            .set(ActiveModel {
                daily_xp: Set(as_column(gained + allowed)),
                daily_xp_date: Set(Some(today)),
                ..Default::default()
            })
            .filter(Column::Id.eq(line.id.as_str()))
            .exec(transaction)
            .await?;
    }
    Ok(allowed)
}
