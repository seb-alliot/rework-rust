//! Writing on several rows at once.
use runique::prelude::*;
use runique::sea_orm::{ActiveValue, Condition, UpdateMany};
use sea_query::{CaseStatement, ExprTrait, SimpleExpr};

use crate::people::player_changes::SLOTS;
use base_database::db::now;
use entities_games::rpg_profile as player;

/// A database takes so many values in a statement and no more.
const ROWS_AT_ONCE: usize = 1_000;

/// Writes on each of the `rows` the `columns` it sets, in one query instead of one
/// for each row. For the tables without a date of change: `before_save` is skipped.
/// As when written one by one, a row that is gone is an error.
pub(crate) async fn update_each<A: ActiveModelTrait>(
    db: &impl ConnectionTrait,
    id: <A::Entity as EntityTrait>::Column,
    columns: &[<A::Entity as EntityTrait>::Column],
    rows: &[A],
) -> Result<(), DbErr> {
    for some in rows.chunks(ROWS_AT_ONCE) {
        let ids = || some.iter().filter_map(|row| row.get(id).into_value());
        let mut write = <A::Entity as EntityTrait>::update_many().filter(id.is_in(ids()));
        for column in columns {
            let mut sent = some
                .iter()
                .filter_map(|row| match (row.get(id).into_value(), row.get(*column)) {
                    (Some(row_id), ActiveValue::Set(value)) => Some((row_id, value)),
                    _ => None,
                })
                .peekable();
            if sent.peek().is_none() {
                continue;
            }
            let values = sent.fold(CaseStatement::new(), |values, (row_id, value)| {
                values.case(id.eq(row_id), Expr::value(value))
            });
            let values = values.finally(kept(*column));
            write = write.col_expr(*column, values.into());
        }
        let written = write.exec(db).await?.rows_affected;
        if written < some.len() as u64 {
            return Err(DbErr::RecordNotUpdated);
        }
    }
    Ok(())
}

/// What a row keeps in `column`. A JSON value is sent as `jsonb`, and PostgreSQL
/// refuses a `CASE` mixing it with a column stored as `json`.
fn kept(column: impl ColumnTrait) -> SimpleExpr {
    let stored = Expr::col(column);
    match column.def().get_column_type() {
        ColumnType::Json | ColumnType::JsonBinary => stored.cast_as("jsonb"),
        _ => stored,
    }
}

/// The write that takes off the players, from every slot at once, the items
/// `is_taken` tells of.
pub(crate) fn unequipped(
    is_taken: impl Fn(player::Column) -> SimpleExpr,
) -> UpdateMany<player::Entity> {
    let write = player::Entity::update_many()
        .col_expr(player::Column::UpdatedAt, Expr::value(now()))
        .filter(
            SLOTS
                .iter()
                .fold(Condition::any(), |any, slot| any.add(is_taken(*slot))),
        );
    SLOTS.iter().fold(write, |write, slot| {
        let kept = CaseStatement::new()
            .case(is_taken(*slot), Expr::value(None::<String>))
            .finally(Expr::col(*slot));
        write.col_expr(*slot, kept.into())
    })
}
