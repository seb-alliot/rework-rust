//! Reading and changing the database.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue, TryGetableMany};

/// One column of the row `owner` names, instead of the whole row; `None`
/// without such a row.
pub async fn read_column<E: EntityTrait, T: TryGetableMany>(
    db: &ADb,
    value: E::Column,
    owner: (E::Column, &str),
) -> Result<Option<T>, DbErr> {
    let (key, id) = owner;
    E::find()
        .select_only()
        .column(value)
        .filter(key.eq(id))
        .into_tuple::<T>()
        .one(db)
        .await
}

/// A field to change when there is a value, to leave as it is otherwise.
pub fn set_if_present<T: Into<sea_orm::Value>>(value: Option<T>) -> ActiveValue<T> {
    value.map_or(NotSet, Set)
}

/// The current time as the database keeps it: in UTC, without a time zone.
///
/// Bulk inserts skip `before_save`, and `updatedAt` has no default in the
/// database: they set it with this.
pub fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}
