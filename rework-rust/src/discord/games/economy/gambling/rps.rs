//! `/rps`: rock, paper, scissors against the bot.
use runique::prelude::*;

use super::Wager;
use crate::purses::answers::{Answered, Said};
use base_discord::requests::messages::{Embed, Message};
use discord_game_screens::Seat;
use discord_shared::{
    screens::panels::{DANGER, PRIMARY, SUCCESS},
    sending::calls::CommandCall,
};
use guild_progression::{
    players::Playing,
    purses::bets::{Played, StakedGame},
    refusals::{Refusal, Stopped},
};
use guild_rpg::chance::SeededRng;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Rock,
    Paper,
    Scissors,
}

impl Hand {
    /// As the command offers it: Discord takes nothing else.
    fn typed(choice: Option<&str>) -> Self {
        match choice {
            Some("pierre") => Self::Rock,
            Some("feuille") => Self::Paper,
            _ => Self::Scissors,
        }
    }

    const fn beaten(self) -> Self {
        match self {
            Self::Rock => Self::Scissors,
            Self::Paper => Self::Rock,
            Self::Scissors => Self::Paper,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Rock => "b2_rps_rock",
            Self::Paper => "b2_rps_paper",
            Self::Scissors => "b2_rps_scissors",
        }
    }
}

pub struct Rps {
    /// What the member plays.
    hand: Hand,
}

impl StakedGame for Rps {
    /// What the bot plays.
    type Outcome = Hand;

    fn play(&self, luck: &mut SeededRng) -> Hand {
        luck.one_of([Hand::Rock, Hand::Paper, Hand::Scissors])
    }

    fn payout(&self, bot: &Hand, stake: i32) -> i64 {
        let stake = i64::from(stake);
        if self.hand == *bot {
            stake
        } else if self.hand.beaten() == *bot {
            stake * 2
        } else {
            0
        }
    }

    fn too_poor(&self, balance: i32, stake: i32) -> Refusal {
        let values = [("bet", i64::from(stake)), ("balance", i64::from(balance))];
        Refusal::counting("b2_rps_insufficient_desc", &values)
    }
}

impl Answered for Rps {
    const FAILURE: (&'static str, &'static str) = ("b2_err_title", "b2_rps_error");
    const TITLES: &'static [(&'static str, &'static str)] = &[
        (Self::CLOSED, "b2_economy_disabled_title"),
        ("b2_rps_insufficient_desc", "b2_insufficient_balance_title"),
    ];

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let hand = Hand::typed(call.text("choix"));
        Self { hand }.wager(call, seat).await
    }
}

impl Wager for Rps {
    const CLOSED: &'static str = "b2_economy_disabled_desc";

    async fn told(
        &self,
        seat: &Seat<'_>,
        stake: i32,
        played: Played<Hand>,
    ) -> Result<Message, DbErr> {
        let net_gain = played.net_gain;
        let (result, color) = match net_gain {
            1.. => ("b2_rps_win", SUCCESS),
            0 => ("b2_rps_draw", PRIMARY),
            _ => ("b2_rps_lose", DANGER),
        };
        let values: [(&str, &str); 7] = [
            ("bet", &stake.to_string()),
            ("emoji", &seat.settings().currency_emoji),
            ("userChoice", &seat.said(self.hand.label())),
            ("botChoice", &seat.said(played.outcome.label())),
            ("result", &seat.said(result)),
            ("netGain", &format!("{net_gain:+}")),
            ("newBalance", &played.balance.to_string()),
        ];
        Ok(Message::embed(Embed {
            title: seat.said("b2_rps_embed_title"),
            description: Some(seat.said_with("b2_rps_embed_desc", &values)),
            color,
            ..Embed::default()
        }))
    }
}
