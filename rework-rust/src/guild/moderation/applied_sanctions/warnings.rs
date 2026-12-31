//! What the warnings of a member add up to.
// Bot: sanctionService.ts, `countWarns` and `getWarnScore`.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{Condition, DerivePartialModel};
use sea_query::{Asterisk, Expr, Func};

use base_database::db::now;
use entities_sanctions::sanction::{Column, Entity, SanctionType};
use entities_servers::guild;

/// A warning of this weight is a reminder: it is kept, and counts nowhere.
pub const REMINDER: i32 = 0;

/// How the server counts them.
#[derive(Clone, Copy, Default, DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Rules {
    pub warn_weighting_enabled: bool,
    pub warn_decay_days: Option<i32>,
    pub count_archived_in_warn_score: bool,
}

impl Rules {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let rules = guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await?;
        Ok(rules.unwrap_or_default())
    }
}

pub struct Warnings {
    pub count: i64,
    /// What they weigh; as many as they are when the server doesn't weigh them.
    pub score: i64,
}

/// The warnings of all the `accounts` together.
pub async fn of_accounts(
    db: &ADb,
    data_id: &str,
    accounts: &[String],
    rules: Rules,
) -> Result<Warnings, DbErr> {
    let mut warnings = search!(Entity =>
        GuildId eq data_id, TargetUserId in (accounts), Kind eq SanctionType::Warn);
    if !rules.count_archived_in_warn_score {
        warnings = warnings.filter(Column::ArchivedAt.is_null());
    }
    let real = Condition::all().add(Column::Weight.gt(REMINDER));
    let mut alive = Condition::all().add(Column::Weight.is_not_null());
    if let Some(days) = rules.warn_decay_days.filter(|days| *days != 0) {
        alive = alive.add(Column::CreatedAt.gte(now() - TimeDelta::days(days.into())));
    }
    let found = warnings
        .into_select()
        .select_only()
        .expr_as(Func::count(Expr::col(Asterisk)).filter(real), "count")
        .expr_as(Func::sum(Expr::col(Column::Weight)).filter(alive), "weight")
        .into_tuple::<(i64, Option<i64>)>()
        .one(db)
        .await?;
    let (count, weight) = found.unwrap_or_default();
    let score = if rules.warn_weighting_enabled {
        weight.unwrap_or(0)
    } else {
        count
    };
    Ok(Warnings { count, score })
}
