//! `/dice`: two dice against the bank.
use runique::prelude::*;

use super::Wager;
use crate::purses::answers::{Answered, Card, Said};
use base_discord::requests::messages::{Message, components::Component};
use discord_game_screens::{GameIcons, Seat};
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

const FACES: [&str; 6] = ["⚀", "⚁", "⚂", "⚃", "⚄", "⚅"];

/// What the two dice make together.
#[derive(Clone, Copy)]
enum Draw {
    DoubleSix,
    Double(i32),
    High,
    Seven,
    Low,
}

fn draw_of([one, other]: [i32; 2]) -> Draw {
    match one + other {
        12 => Draw::DoubleSix,
        _ if one == other => Draw::Double(one),
        8.. => Draw::High,
        7 => Draw::Seven,
        _ => Draw::Low,
    }
}

pub struct Dice {
    /// The emoji of the coins, for the refusal.
    coins: String,
}

impl StakedGame for Dice {
    type Outcome = [i32; 2];

    fn play(&self, luck: &mut SeededRng) -> [i32; 2] {
        [luck.between(1, 6), luck.between(1, 6)]
    }

    fn payout(&self, dice: &[i32; 2], stake: i32) -> i64 {
        let stake = i64::from(stake);
        match draw_of(*dice) {
            Draw::DoubleSix => stake * 3,
            Draw::Double(_) => stake * 2,
            // Half more would give back 37/36 of the stakes: a sure gain in the long run.
            Draw::High => stake * 14 / 10,
            Draw::Seven => stake,
            Draw::Low => 0,
        }
    }

    fn too_poor(&self, balance: i32, stake: i32) -> Refusal {
        let values: [(&str, &str); 3] = [
            ("bet", &stake.to_string()),
            ("balance", &balance.to_string()),
            ("coins", &self.coins),
        ];
        Refusal::of("b3_dice_insufficient_desc", &values)
    }
}

impl Answered for Dice {
    const FAILURE: (&'static str, &'static str) = ("b3_error_title", "b3_dice_error_desc");
    const TITLES: &'static [(&'static str, &'static str)] = &[
        (Self::CLOSED, "b3_module_disabled_title"),
        ("b3_dice_insufficient_desc", "b3_dice_insufficient_title"),
    ];
    const IN_PANEL: bool = true;

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let coins = seat.emojis.icon("coins");
        Self { coins }.wager(call, seat).await
    }
}

impl Wager for Dice {
    async fn told(
        &self,
        seat: &Seat<'_>,
        stake: i32,
        played: Played<[i32; 2]>,
    ) -> Result<Message, DbErr> {
        let Played {
            outcome: dice,
            net_gain,
            balance,
        } = played;
        let sum = (dice[0] + dice[1]).to_string();
        let icon = |name: &str| seat.emojis.icon(name);
        let (color, result) = match draw_of(dice) {
            Draw::DoubleSix => {
                let values: [(&str, &str); 1] = [("trophy", &icon("trophy"))];
                (SUCCESS, seat.said_with("b3_dice_double_six", &values))
            }
            Draw::Double(value) => {
                let values: [(&str, &str); 2] =
                    [("star", &icon("star")), ("value", &value.to_string())];
                (SUCCESS, seat.said_with("b3_dice_double", &values))
            }
            Draw::High => {
                let values: [(&str, &str); 2] = [("success", &icon("success")), ("sum", &sum)];
                (SUCCESS, seat.said_with("b3_dice_win", &values))
            }
            // The blue of what is only told, which is that of the bot.
            Draw::Seven => {
                let values: [(&str, &str); 1] = [("info", &icon("info"))];
                (PRIMARY, seat.said_with("b3_dice_draw", &values))
            }
            Draw::Low => {
                let values: [(&str, &str); 2] = [("error", &icon("error")), ("sum", &sum)];
                (DANGER, seat.said_with("b3_dice_loss", &values))
            }
        };
        let [one, other] = dice.map(|die| FACES[usize::try_from(die - 1).unwrap_or(0)]);
        let currency = seat.settings().currency_emoji.as_str();
        let body: [(&str, &str); 6] = [
            ("bet", &stake.to_string()),
            ("currency", currency),
            ("emoji1", one),
            ("emoji2", other),
            ("sum", &sum),
            ("result", &result),
        ];
        let gain: [(&str, &str); 4] = [
            ("arrow", &icon("arrow")),
            ("gain", &format!("{net_gain:+}")),
            ("currency", currency),
            ("newBalance", &balance.to_string()),
        ];
        let card = Card {
            color,
            title: seat.said_with("b3_dice_title", &[("coins", &icon("coins"))]),
            picture: None,
            parts: vec![
                Component::text(seat.said_with("b3_dice_result_body", &body)),
                Component::separator(true),
                Component::text(seat.said_with("b3_dice_gain_body", &gain)),
            ],
            footer: None,
        };
        Ok(card.into())
    }
}
