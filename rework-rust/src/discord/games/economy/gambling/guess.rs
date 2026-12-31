//! `/guess`: a number to find in seven tries. It costs nothing, but counts as one of the
//! games of the day: found by halves, it would give coins without end.
use runique::{prelude::*, sea_orm::TransactionTrait};

use super::proposals::Proposals;
use crate::purses::answers::{Answered, Said};
use base_database::db::now;
use base_discord::requests::messages::{self, Embed, Message};
use discord_game_screens::Seat;
use discord_shared::{
    checks::failures::Failed,
    screens::panels::{DANGER, PRIMARY, SUCCESS},
    sending::calls::CommandCall,
};
use entities_games::rpg_profile::{Column, Entity};
use guild_progression::{
    coins,
    players::{Character, Playing},
    purses::{Purse, bets::DailyGames},
    refusals::{Refusal, Stopped},
};
use guild_rpg::chance::SeededRng;

const HIGHEST: i32 = 100;
const MOST_TRIES: i64 = 7;
const WARNING: u32 = 0xfee75c;
const CLOSED: &str = "b3_economy_disabled_desc";

const BEST_REWARD: i64 = 200;
const LOST_PER_TRY: i64 = 25;
const LEAST_REWARD: i64 = 20;

/// How a game ends.
enum End {
    Found,
    NoTriesLeft,
    TooLate,
}

pub struct Guess;

impl Answered for Guess {
    const FAILURE: (&'static str, &'static str) = ("b3_error_title", "b3_guess_start_error");
    const TITLES: &'static [(&'static str, &'static str)] = &[(CLOSED, "b3_module_disabled_title")];

    async fn answer(_call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        if !seat.settings().enabled {
            return Err(Refusal::of(CLOSED, &[]).into());
        }
        count_game(seat).await?;
        let tries: [(&str, &str); 1] = [("maxAttempts", &MOST_TRIES.to_string())];
        Ok(Said::ToAll(Message::embed(Embed {
            title: seat.said("b3_guess_title"),
            description: Some(seat.said_with("b3_guess_intro", &tries)),
            color: PRIMARY,
            footer: Some(seat.said("b3_guess_footer")),
            ..Embed::default()
        })))
    }

    async fn follow(seat: &Seat<'_>) -> Result<(), Failed> {
        let Some(channel_id) = seat.call.channel_ids.first() else {
            let told = Message::text(seat.said("b3_guess_no_collector"));
            return seat.call.answer_privately(&told).await;
        };
        let secret = SeededRng::unguessable().between(1, HIGHEST);
        let (end, tries) = play(seat, channel_id, i64::from(secret)).await;
        let ending = ending(seat, end, secret, tries).await?;
        seat.call.answer(&Message::embed(ending)).await
    }
}

/// Counts a game of the day, or refuses it.
async fn count_game(seat: &Seat<'_>) -> Result<(), Stopped> {
    let known = seat.player().await?;
    let transaction = seat.db().begin().await?;
    let player = known.hold(&transaction).await?;
    let game = player.next_game(seat.settings())?;
    Entity::update_many()
        .col_expr(Column::DailyBetCount, Expr::value(game.count))
        .col_expr(Column::DailyBetWindowStart, Expr::value(game.since))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(player.id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

/// Takes the numbers one after the other, each with its own try: how it ends, and after how
/// many of them.
async fn play(seat: &Seat<'_>, channel_id: &str, secret: i64) -> (End, i64) {
    let mut proposals = Proposals::of(channel_id, seat.user_id());
    let mut tries = 0;
    while let Some(proposal) = proposals.next().await {
        tries += 1;
        // The bot may not have the right to: the game goes on.
        if let Err(error) = messages::remove(channel_id, &proposal.message_id, "").await {
            tracing::debug!(%error, channel_id, "proposition non supprimée");
        }
        let number = proposal.number;
        if number == secret {
            return (End::Found, tries);
        }
        if tries >= MOST_TRIES {
            return (End::NoTriesLeft, tries);
        }
        let hint = if number < secret {
            "b3_guess_hint_higher"
        } else {
            "b3_guess_hint_lower"
        };
        let values: [(&str, &str); 5] = [
            ("userId", seat.user_id()),
            ("guess", &number.to_string()),
            ("hint", &seat.said(hint)),
            ("attempts", &tries.to_string()),
            ("maxAttempts", &MOST_TRIES.to_string()),
        ];
        let told = Message::text(seat.said_with("b3_guess_incorrect", &values));
        if let Err(failure) = seat.call.answer(&told).await {
            tracing::warn!(%failure, channel_id, "indice non envoyé");
        }
    }
    (End::TooLate, tries)
}

/// Pays who found the number, and tells how the game ended.
async fn ending(seat: &Seat<'_>, end: End, secret: i32, tries: i64) -> Result<Embed, DbErr> {
    let secret = secret.to_string();
    let (title, text, color) = match end {
        End::Found => {
            let reward = Ord::max(LEAST_REWARD, BEST_REWARD - (tries - 1) * LOST_PER_TRY);
            coins::give(seat.db(), seat.data_id(), seat.user_id(), reward).await?;
            seat.count_coins(reward).await;
            let balance = seat.player().await?.balance;
            let values: [(&str, &str); 5] = [
                ("secret", &secret),
                ("attempts", &tries.to_string()),
                ("reward", &reward.to_string()),
                ("currency", &seat.settings().currency_emoji),
                ("newBalance", &balance.to_string()),
            ];
            let text = seat.said_with("b3_guess_win_desc", &values);
            ("b3_guess_win_title", text, SUCCESS)
        }
        End::NoTriesLeft => {
            let values: [(&str, &str); 2] = [
                ("maxAttempts", &MOST_TRIES.to_string()),
                ("secret", &secret),
            ];
            let text = seat.said_with("b3_guess_loss_desc", &values);
            ("b3_guess_loss_title", text, DANGER)
        }
        End::TooLate => {
            let text = seat.said_with("b3_guess_timeout_desc", &[("secret", &secret)]);
            ("b3_guess_timeout_title", text, WARNING)
        }
    };
    Ok(Embed {
        title: seat.said(title),
        description: Some(text),
        color,
        ..Embed::default()
    })
}
