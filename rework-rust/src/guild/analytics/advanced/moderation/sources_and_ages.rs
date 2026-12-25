//! Where the sanctioned come from, and how old their account is.
use runique::prelude::Serialize;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::{Condition, ExprTrait};

use super::READ_DAYS;
use crate::{
    advanced::{Reading, days_ago, percent},
    reading::periods::days_long,
};
use entities_measures::member_invite as invite;
use entities_sanctions::sanction;
use entities_servers::member_profile as profile;
use sea_query::{Asterisk, Func, JoinType, Order, Query as Statement};

const MOST_SOURCES: u64 = 10;

/// Below this many members, an invitation says nothing.
const FEWEST_INVITED: i64 = 3;

/// The sanctions by the age the member's account had.
pub(super) async fn account_ages(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let given_at = || Expr::col((sanction::Entity, sanction::Column::CreatedAt));
    let count = || Func::count(Expr::col(Asterisk));
    let younger_than = |days: i64| {
        let young = Expr::col((profile::Entity, profile::Column::AccountCreatedAt))
            .gt(given_at().sub(days_long(days)));
        count().filter(Condition::all().add(young))
    };
    // Each count holds the younger ones: the difference is the bracket.
    let asked = Statement::select()
        .expr_as(younger_than(30), "a_month")
        .expr_as(younger_than(180), "six_months")
        .expr_as(younger_than(365), "a_year")
        .expr_as(count(), "given")
        .from(sanction::Entity)
        .join(
            JoinType::InnerJoin,
            profile::Entity,
            Condition::all()
                .add(
                    Expr::col((profile::Entity, profile::Column::GuildId))
                        .equals((sanction::Entity, sanction::Column::GuildId)),
                )
                .add(
                    Expr::col((profile::Entity, profile::Column::UserId))
                        .equals((sanction::Entity, sanction::Column::TargetUserId)),
                ),
        )
        .and_where(sanction::Column::GuildId.eq(reading.data_id))
        .and_where(sanction::Column::CreatedAt.gte(days_ago(READ_DAYS)))
        .and_where(profile::Column::AccountCreatedAt.is_not_null())
        .to_owned();
    let counts: (i64, i64, i64, i64) = match reading.db.query_one(&asked).await? {
        Some(row) => row.try_get_many_by_index()?,
        None => Default::default(),
    };
    let (a_month, six_months, a_year, all) = counts;
    Ok(json!({
        "<30j": a_month,
        "30-180j": six_months - a_month,
        "180j-1an": a_year - six_months,
        "1an+": all - a_year,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedToxicSource {
    pub invite_code: String,
    pub invited: i64,
    pub sanctioned: i64,
    pub rate_pct: i64,
}

/// The invitations whose members get sanctioned the most.
pub(super) async fn toxic_sources(reading: &Reading<'_>) -> Result<Vec<ListedToxicSource>, DbErr> {
    let of_invite = |column: invite::Column| Expr::col((invite::Entity, column));
    let of_sanction = |column: sanction::Column| Expr::col((sanction::Entity, column));
    let invited = || Func::count_distinct(of_invite(invite::Column::UserId));
    let sanctioned = || Func::count_distinct(of_sanction(sanction::Column::TargetUserId));
    let asked = Statement::select()
        .column((invite::Entity, invite::Column::InviteCode))
        .expr_as(invited(), "invited")
        .expr_as(sanctioned(), "sanctioned")
        .from(invite::Entity)
        .join(
            JoinType::LeftJoin,
            sanction::Entity,
            Condition::all()
                .add(of_sanction(sanction::Column::GuildId).eq(reading.data_id))
                .add(
                    of_sanction(sanction::Column::TargetUserId)
                        .equals((invite::Entity, invite::Column::UserId)),
                )
                .add(
                    of_sanction(sanction::Column::CreatedAt)
                        .gte(of_invite(invite::Column::JoinedAt)),
                ),
        )
        .and_where(invite::Column::GuildId.eq(reading.guild_id))
        .and_where(invite::Column::JoinedAt.gte(days_ago(READ_DAYS)))
        .group_by_col((invite::Entity, invite::Column::InviteCode))
        .and_having(Expr::expr(invited()).gte(FEWEST_INVITED))
        .order_by_expr(
            Expr::expr(sanctioned())
                .cast_as("double precision")
                .div(invited()),
            Order::Desc,
        )
        .order_by_expr(of_invite(invite::Column::InviteCode), Order::Asc)
        .limit(MOST_SOURCES)
        .to_owned();
    reading
        .db
        .query_all(&asked)
        .await?
        .iter()
        .map(|row| {
            let (code, invited, sanctioned): (Option<String>, i64, i64) =
                row.try_get_many_by_index()?;
            Ok(ListedToxicSource {
                invite_code: code.as_deref().unwrap_or("inconnu").to_string(),
                invited,
                sanctioned,
                rate_pct: percent(sanctioned, invited),
            })
        })
        .collect()
}
