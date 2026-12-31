//! The sign-ups whose date is past: a bet that found its opponents starts, the others give
//! the stakes back. What a failure left locked starts again from here too.
use runique::{
    prelude::*,
    sea_orm::{Condition, TransactionTrait},
};

use super::{
    LOCKED, PENDING,
    entries::{reopen_held, start_held},
    refunds::{Closing, abandoned, give_all_back, is_open, tell},
    shown,
    whole_bet::WholeBet,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::{now, read_column};
use entities_games::clan_bet as bet;
use entities_servers::guild;

/// At most this many each time: the next one takes the others.
const MOST_AT_ONCE: u64 = 100;

/// Goes over the bets of the servers `is_served` keeps.
pub async fn expire_stale(db: &ADb, is_served: fn(&str) -> bool) -> Result<(), DbErr> {
    let late = Condition::all()
        .add(bet::Column::Status.eq(PENDING))
        .add(bet::Column::ExpiresAt.lt(now()));
    let stale: Vec<(String, String)> = search!(bet::Entity => asc ExpiresAt)
        .filter(Condition::any().add(late).add(abandoned()))
        .limit(MOST_AT_ONCE)
        .into_select()
        .select_only()
        .columns([bet::Column::Id, bet::Column::GuildId])
        .into_tuple()
        .all(db)
        .await?;
    let mut seasons: HashMap<String, Option<i32>> = HashMap::new();
    for (bet_id, guild_id) in stale {
        if !is_served(&guild_id) {
            continue;
        }
        let season = if let Some(known) = seasons.get(&guild_id) {
            *known
        } else {
            let owner = (guild::Column::Id, guild_id.as_str());
            let column = guild::Column::CurrentClanSeason;
            let season = read_column::<guild::Entity, i32>(db, column, owner).await?;
            seasons.insert(guild_id.clone(), season);
            season
        };
        if let Err(error) = expire(db, &guild_id, &bet_id, season).await {
            tracing::error!(%error, guild_id, bet_id, "échéance d'un pari non traitée");
        }
    }
    Ok(())
}

async fn expire(db: &ADb, guild_id: &str, bet_id: &str, season: Option<i32>) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let whole = WholeBet::held(&transaction, guild_id, guild_id, bet_id).await?;
    let was_settled = |whole: &WholeBet| whole.bet.status == super::ACTIVE || !is_open(&whole.bet);
    let Some(mut whole) = whole.filter(|whole| !was_settled(whole)) else {
        return Ok(());
    };
    // Its stakes come from a closed ranking: the end of the season missed it.
    let is_of_past_season = season.is_some_and(|season| season != whole.bet.season);
    let is_late = whole.bet.expires_at <= now();
    if !is_of_past_season {
        if whole.bet.status == LOCKED && !is_late {
            reopen_held(&transaction, &mut whole).await?;
            transaction.commit().await?;
            tracing::warn!(
                bet_id,
                "verrou orphelin levé sur un pari, inscriptions rouvertes"
            );
            tell_pages(guild_id, live_updates::CLAN_BETS);
            shown::refresh(db, &whole).await;
            return Ok(());
        }
        if !is_late {
            return Ok(());
        }
        if whole.has_opposition() {
            start_held(&transaction, &mut whole).await?;
            transaction.commit().await?;
            tell_pages(guild_id, live_updates::CLAN_BETS);
            shown::refresh(db, &whole).await;
            return Ok(());
        }
    }
    let (closing, verdict) = if is_of_past_season {
        (Closing::BY_ITSELF, "thread_closed_season")
    } else {
        let expired = Closing {
            status: "EXPIRED",
            by: None,
        };
        (expired, "thread_nobody")
    };
    let returned = give_all_back(&transaction, &mut whole, closing).await?;
    transaction.commit().await?;
    tell(db, &whole, &returned);
    shown::show_closed(db, &whole, verdict).await;
    Ok(())
}
