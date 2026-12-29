//! The band of experience of each level, for a query that finds the level of
//! every member at once.
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::{ExprTrait, Func};

use entities_progression::member_level::{Column, Entity};
use guild_progression::levels::Curve;

/// The bands a curve makes, up to the level of who has the most experience.
pub struct Bands {
    /// Where each level starts. The last one has no end: at the ceiling,
    /// experience keeps growing.
    starts: Vec<i64>,
}

impl Bands {
    /// `None` for a server where nobody has experience yet.
    pub async fn read<C: ConnectionTrait>(
        db: &C,
        data_id: &str,
        curve: &Curve,
    ) -> Result<Option<Self>, DbErr> {
        let top = search!(Entity => GuildId eq data_id, desc Xp)
            .into_select()
            .select_only()
            .column(Column::Xp)
            .into_tuple::<i32>()
            .one(db)
            .await?;
        let highest = top.map_or(0, |top| curve.level_of(i64::from(top)));
        let starts: Vec<i64> = (0..highest).map(|level| curve.xp_for(level)).collect();
        Ok(Some(Self { starts }).filter(|bands| !bands.starts.is_empty()))
    }

    /// The level of a member: the number of starts up to their experience.
    pub fn level(&self) -> Expr {
        let xp = Expr::col(Column::Xp).cast_as("bigint");
        let starts = Expr::val(self.starts.clone());
        Func::cust("width_bucket").args([xp, starts]).into()
    }

    /// The members the bands hold.
    pub fn members(&self, data_id: &str) -> Condition {
        let first = self.starts.first().copied().unwrap_or(0);
        Condition::all()
            .add(Column::GuildId.eq(data_id))
            .add(Column::Xp.gte(first))
    }

    /// Those whose level written down isn't theirs.
    pub fn misplaced(&self, data_id: &str) -> Condition {
        self.members(data_id)
            .add(Expr::col(Column::Level).ne(self.level()))
    }
}
