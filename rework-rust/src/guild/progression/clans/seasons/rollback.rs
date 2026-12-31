//! `POST /clans/rollback-season`: the last end is called off. What was earned
//! since goes away, and the debts are again what they were.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
    translation::t,
};

use super::{
    leaders::{self, Results},
    season_answer, unknown_server,
};
use crate::{bets::refunds::refund_open_bets, enter, record_write};
use base_database::{db::now, server_part::ServerPart};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_community_life::{
    clan_contribution_event as event, clan_member_contribution as contribution,
};
use entities_games::{clan_bet as bet, clan_bet_season_award as award};
use entities_servers::guild;
use guild_core::{access::Own, language::spoken_on};
use guild_progression::clans::debts;

/// Removes what belongs to the season `dropped`, and brings back the debts of the
/// one before.
async fn drop_season(
    transaction: &DatabaseTransaction,
    data_id: &str,
    dropped: i32,
) -> Result<(), DbErr> {
    let back = dropped - 1;
    // Kept, the next season of this number would count them.
    bet::Entity::delete_many()
        .filter(bet::Column::GuildId.eq(data_id))
        .filter(bet::Column::Season.eq(dropped))
        .exec(transaction)
        .await?;
    debts::give_back_of_season(transaction, data_id, back).await?;
    debts::forget_after_season(transaction, data_id, back).await?;
    // Its end never took place: ended again, it rewards again.
    award::Entity::delete_many()
        .filter(award::Column::GuildId.eq(data_id))
        .filter(award::Column::Season.gte(back))
        .exec(transaction)
        .await?;
    contribution::Entity::delete_many()
        .filter(contribution::Column::GuildId.eq(data_id))
        .filter(contribution::Column::Season.eq(dropped))
        .exec(transaction)
        .await?;
    event::Entity::delete_many()
        .filter(event::Column::GuildId.eq(data_id))
        .filter(event::Column::Season.eq(dropped))
        .exec(transaction)
        .await?;
    Ok(())
}

/// The season under way, held, and whether the leaders have a role.
async fn held(
    transaction: &DatabaseTransaction,
    guild_id: &str,
) -> Result<Option<(i32, bool)>, DbErr> {
    guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::CurrentClanSeason,
            guild::Column::ClanRewardLeaderRole,
        ])
        .lock_exclusive()
        .into_tuple()
        .one(transaction)
        .await
}

/// The role of the leaders, given back to those who had it.
async fn crown_again(guild_id: &str, results: &Results, season: i32, gives: bool) {
    leaders::take_back(guild_id, &results.clans, "Annulation clôture saison").await;
    if !gives {
        return;
    }
    let reason = format!("Rétablissement chef saison {season}");
    for clan in &results.clans {
        let first = results.leaders.get(&clan.id);
        if let (Some(role_id), Some(first)) = (&clan.leader_role_id, first) {
            leaders::give(guild_id, role_id, &first.user_ids, &reason).await;
        }
    }
}

/// `POST /clans/rollback-season`.
pub async fn roll_back(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.clone();
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let first_season = || {
        let why = t("api.clan_first_season");
        Failure::wrong_saying(&why)
    };
    let state = super::SeasonState::of_server(db, &guild_id).await?;
    let asked = state.ok_or_else(unknown_server)?.current_clan_season;
    if asked <= 1 {
        return Err(first_season());
    }
    // While the lines that hold the stakes still exist.
    let refunded = refund_open_bets(db, &guild_id, &data_id).await?;

    // Who won the season before the one that is back: its bonuses are again theirs.
    let results = Results::read(db, &data_id, asked - 2).await?;
    let winners: Vec<&str> = results
        .winners()
        .iter()
        .map(|clan| clan.id.as_str())
        .collect();
    let winners = (!winners.is_empty()).then(|| winners.join(","));

    let transaction = db.begin().await?;
    let server = held(&transaction, &guild_id).await?;
    let (dropped, has_role) = server.ok_or_else(unknown_server)?;
    if dropped != asked {
        // Someone else just did it: a second season would go away with this one.
        return Ok(season_answer(dropped));
    }
    let back = dropped - 1;
    drop_season(&transaction, &data_id, dropped).await?;
    guild::Entity::update_many()
        .set(guild::ActiveModel {
            current_clan_season: Set(back),
            last_winning_clan_id: Set(winners),
            clan_season_starts_at: Set(None),
            clan_season_ends_at: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(guild::Column::Id.eq(guild_id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    debts::tell_changed(&guild_id);

    let db = engine.db.clone();
    let task = async move {
        let lang = spoken_on(&db, &guild_id).await;
        refunded.show(&db, &lang).await;
        crown_again(&guild_id, &results, back - 1, has_role).await;
        Ok::<_, DbErr>(())
    };
    run_in_background("retour à la saison précédente des clans", task);

    let details = format!(
        "Retour à la saison {back} depuis la saison {dropped}. \
         Données de la saison {dropped} supprimées."
    );
    record_write(&engine, &member, "Annulation Clôture de Saison", &details).await;
    Ok(season_answer(back))
}
