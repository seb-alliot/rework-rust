//! Asking for the rows whose list holds a value.
use runique::prelude::*;
use sea_query::{ExprTrait, extension::postgres::PgFunc};

pub trait ListColumn: ColumnTrait {
    /// Whether the list the column keeps holds `value`.
    fn holds(self, value: &str) -> Expr {
        Expr::val(value).eq(PgFunc::any(Expr::col(self.as_column_ref())))
    }
}

impl<C: ColumnTrait> ListColumn for C {}
