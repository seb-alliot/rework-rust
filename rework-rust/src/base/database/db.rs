//! Reading and changing the database.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::{
        ActiveValue, IdenStatic, IntoActiveModel, Iterable, PrimaryKeyToColumn, TryGetableMany,
    },
};
use sea_query::OnConflict;

use base_web::response::Failure;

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
pub fn set_if_present<T: Into<runique::sea_orm::Value>>(value: Option<T>) -> ActiveValue<T> {
    value.map_or(NotSet, Set)
}

/// The field `name` of what is sent as `read` takes it, to leave as it is when
/// it isn't sent.
pub fn set_if_sent<T: Into<runique::sea_orm::Value>>(
    sent: &Value,
    name: &str,
    read: impl FnOnce(&Value) -> Result<T, Failure>,
) -> Result<ActiveValue<T>, Failure> {
    sent.get(name).map(read).transpose().map(set_if_present)
}

/// Creates the row or, when one already has the same `key`, writes on it only
/// the columns `row` sets. A single statement: two first writes at once both
/// succeed, where reading before writing refuses the second one.
pub async fn create_or_change<A, C>(
    db: &C,
    row: A,
    key: &[<A::Entity as EntityTrait>::Column],
) -> Result<<A::Entity as EntityTrait>::Model, DbErr>
where
    A: ActiveModelBehavior + Send,
    C: ConnectionTrait,
    <A::Entity as EntityTrait>::Model: IntoActiveModel<A>,
{
    // Stamped as a change first: the identifier and the creation date an
    // insert adds stay out of what is written on a row already there. An
    // identifier chosen by `row` is for a new row only.
    let row = row.before_save(db, false).await?;
    let mut written: Vec<_> = <A::Entity as EntityTrait>::Column::iter()
        .filter(|column| key.iter().all(|part| part.as_str() != column.as_str()))
        .filter(|column| {
            <<A::Entity as EntityTrait>::PrimaryKey as Iterable>::iter()
                .all(|part| part.into_column().as_str() != column.as_str())
        })
        .filter(|column| row.get(*column).is_set())
        .collect();
    if written.is_empty() {
        // Without a column to write, the row already there wouldn't come back.
        written.extend(key.iter().copied());
    }
    let row = row.before_save(db, true).await?;
    <A::Entity as EntityTrait>::insert(row)
        .on_conflict(
            OnConflict::columns(key.iter().copied())
                .update_columns(written)
                .to_owned(),
        )
        .exec_with_returning(db)
        .await
}

/// An identifier for a row whose address or button the bot reads: it takes 20
/// to 32 letters and digits, and refuses the dashes of the usual ones.
pub fn short_id() -> String {
    Uuid::now_v7().simple().to_string()
}

/// The current time as the database keeps it: in UTC, without a time zone.
///
/// Bulk inserts skip `before_save`, and `updatedAt` has no default in the
/// database: they set it with this.
pub fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}

/// Whether a line was turned down because its server is gone.
pub fn is_of_a_server_gone(error: &DbErr) -> bool {
    matches!(
        error.sql_err(),
        Some(SqlErr::ForeignKeyConstraintViolation(_))
    )
}
