//! Writing the order of several rows at once.
use runique::prelude::*;
use runique::sea_orm::UpdateMany;
use sea_query::CaseStatement;

use super::db::now;

/// The write that gives each row of `places` its number in `place`, in one query
/// instead of one for each row. For a row named twice, the last number counts.
/// Without a row, nothing is written.
///
/// `updated_at`, for the tables that have one, is set here: a write of several rows
/// skips `before_save`.
pub fn numbered<E: EntityTrait>(
    id: E::Column,
    place: E::Column,
    updated_at: Option<E::Column>,
    places: &[(&str, i32)],
) -> UpdateMany<E> {
    let write = E::update_many().filter(id.is_in(places.iter().map(|(row, _)| *row)));
    if places.is_empty() {
        return write;
    }
    // The first case that matches wins, hence from the last to the first.
    let numbers = places
        .iter()
        .rev()
        .fold(CaseStatement::new(), |numbers, (row, number)| {
            numbers.case(id.eq(*row), Expr::value(*number))
        });
    let write = write.col_expr(place, numbers.into());
    match updated_at {
        Some(updated_at) => write.col_expr(updated_at, Expr::value(now())),
        None => write,
    }
}
