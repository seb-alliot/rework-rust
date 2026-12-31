//! The XP a server adds to the members of the clan that won its last season.
use runique::prelude::*;

use super::of_server;
use base_database::data_server::data_server;
use base_discord::server_content::server;
use entities_servers::guild;

/// `amount` with the bonus of the clan that won the last season, for who is in
/// it.
pub(crate) async fn with_clan_bonus(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<i64, DbErr> {
    let chosen: Option<(bool, f64, Option<String>)> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::ClanRewardXpBoost,
            guild::Column::ClanRewardXpBoostRate,
            guild::Column::LastWinningClanId,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((true, rate, Some(winners))) = chosen else {
        return Ok(amount);
    };
    let data_id = data_server(db, guild_id).await;
    let clans = of_server(db, &data_id).await?;
    let winners: Vec<_> = clans
        .iter()
        .filter(|clan| winners.split(',').any(|id| id == clan.id))
        .collect();
    if winners.is_empty() {
        return Ok(amount);
    }
    let member = server::member(guild_id, user_id)
        .await
        .map_err(|error| DbErr::Custom(error.to_string()))?;
    let is_winner = member
        .as_ref()
        .as_ref()
        .is_some_and(|member| winners.iter().any(|clan| member.has_role(&clan.role_id)));
    if !is_winner {
        return Ok(amount);
    }
    Ok((amount as f64 * rate).round() as i64)
}
