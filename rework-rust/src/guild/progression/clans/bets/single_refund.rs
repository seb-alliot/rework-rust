//! One bet called off outside the end of a season: what it was about won't be played.
use runique::prelude::*;

use super::{
    LOCKED,
    refunds::{Closing, call_off},
    shown,
};
use base_database::{data_server::data_server, db::read_column};
use base_scheduling::background::run_in_background;
use entities_games::clan_bet as bet;

/// Calls off the bet `bet_id` alone, gives the stakes back and says it on Discord. One
/// already over stays as it is; `false` while someone else is settling it.
pub async fn refund_bet(db: &ADb, guild_id: &str, bet_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let closed = call_off(db, guild_id, &data_id, bet_id, Closing::BY_ITSELF).await?;
    let Some(whole) = closed else {
        let status =
            read_column::<bet::Entity, String>(db, bet::Column::Status, (bet::Column::Id, bet_id));
        return Ok(status.await?.is_none_or(|status| status != LOCKED));
    };
    let db = db.clone();
    run_in_background("pari remboursé", async move {
        shown::show_settled(&db, &whole, Some("refunded")).await;
        Ok::<_, DbErr>(())
    });
    Ok(true)
}
