//! The bets open on the matches of a tournament. The stakes go back when a match won't be
//! played; the bot settles the others once their result is there.
use runique::{prelude::*, utils::aliases::ADb};

use super::board::Board;
use base_database::db::now;
use entities_community_life::tournament_bet::{ActiveModel, Column, Entity, Model};
use guild_clans::bets::single_refund::refund_bet;

/// Gives back what was staked on every match of the tournament. A failure is only
/// logged: the bets that are left end by themselves.
pub async fn refund_all(db: &ADb, guild_id: &str, tournament_id: &str) {
    refund(db, guild_id, tournament_id, |_| true).await;
}

/// The same for the matches settled by a forfeit: nobody played them.
pub async fn refund_forfeits(db: &ADb, guild_id: &str, tournament_id: &str, board: &Board) {
    refund(db, guild_id, tournament_id, |bet| {
        let found = board.find(bet.phase, &bet.stage, bet.round, bet.position);
        found.is_some_and(|found| found.forfeit)
    })
    .await;
}

async fn refund(db: &ADb, guild_id: &str, tournament_id: &str, is_off: impl Fn(&Model) -> bool) {
    let refunded = async {
        let open = search!(Entity => TournamentId eq tournament_id, ClosedAt isnull)
            .all(db)
            .await?;
        for bet in open.iter().filter(|bet| is_off(bet)) {
            if !refund_bet(db, guild_id, &bet.bet_id).await? {
                let bet_id = &bet.bet_id;
                tracing::warn!(tournament_id, bet_id, "pronostics occupés, non remboursés");
                continue;
            }
            Entity::update_many()
                .set(ActiveModel {
                    closed_at: Set(Some(now())),
                    ..Default::default()
                })
                .filter(Column::Id.eq(&bet.id))
                .exec(db)
                .await?;
        }
        Ok::<(), DbErr>(())
    };
    if let Err(error) = refunded.await {
        tracing::error!(%error, tournament_id, "pronostics d'un tournoi non remboursés");
    }
}
