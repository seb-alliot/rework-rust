//! A member is in one clan, the same for all their accounts: what gives them it on
//! arrival, and when two accounts are confirmed to be theirs.
mod arrivals;
mod linked_accounts;

pub use arrivals::give_on_arrival;
pub use linked_accounts::align;

use runique::{prelude::*, sea_orm::DerivePartialModel};

use entities_community_life::clan_member_contribution as contribution;
use entities_servers::guild;

/// What the server set about the clan of its members.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Rules {
    clans_enabled: bool,
    clan_auto_assign_on_join: bool,
    current_clan_season: i32,
}

/// What the accounts of a member brought to each clan in the season.
pub(crate) async fn points_in_clans(
    db: &ADb,
    data_id: &str,
    season: i32,
    user_ids: &[&str],
) -> Result<HashMap<String, i64>, DbErr> {
    let sums: Vec<(String, Option<i64>)> = search!(contribution::Entity =>
        GuildId eq data_id, Season eq season, UserId in (user_ids))
    .into_select()
    .select_only()
    .column(contribution::Column::ClanId)
    .column_as(contribution::Column::Xp.sum(), "points")
    .group_by(contribution::Column::ClanId)
    .into_tuple()
    .all(db)
    .await?;
    let sums = sums.into_iter();
    Ok(sums
        .map(|(clan_id, points)| (clan_id, points.unwrap_or(0)))
        .collect())
}
