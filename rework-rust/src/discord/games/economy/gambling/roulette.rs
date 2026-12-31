//! `/roulette`: one chance in six to lose the stake, and some health with it.
use runique::{prelude::*, sea_orm::DatabaseTransaction};

use super::Wager;
use crate::purses::answers::{Answered, Said};
use base_database::db::now;
use base_discord::requests::messages::{Embed, Message};
use discord_game_screens::{GameIcons, Seat};
use discord_shared::{
    screens::panels::{DANGER, SUCCESS},
    sending::calls::CommandCall,
};
use entities_games::rpg_profile::{Column, Entity, Model as Player};
use guild_progression::{
    players::Playing,
    purses::bets::{Played, StakedGame},
    refusals::{Refusal, Stopped},
};
use guild_rpg::chance::SeededRng;

const DAMAGE: i32 = 50;
const LOADED: i32 = 1;

pub struct Roulette {
    /// The emoji of the coins, for the refusal.
    coins: String,
}

impl StakedGame for Roulette {
    /// The chamber that was tried.
    type Outcome = i32;

    fn play(&self, luck: &mut SeededRng) -> i32 {
        luck.between(1, 6)
    }

    fn payout(&self, chamber: &i32, stake: i32) -> i64 {
        if *chamber == LOADED {
            0
        } else {
            i64::from(stake) * 12 / 10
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

    fn refusal(&self, player: &Player) -> Option<Refusal> {
        (player.health <= 0).then(|| Refusal::of("b3_roulette_no_health_desc", &[]))
    }

    /// The player is held: nobody drinks a potion between the reading and this.
    async fn settle(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
        chamber: &i32,
    ) -> Result<(), DbErr> {
        if *chamber != LOADED {
            return Ok(());
        }
        let left = Ord::max(0, player.health - DAMAGE);
        Entity::update_many()
            .col_expr(Column::Health, Expr::value(left))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::Id.eq(player.id.as_str()))
            .exec(transaction)
            .await?;
        Ok(())
    }
}

impl Answered for Roulette {
    const FAILURE: (&'static str, &'static str) = ("b3_error_title", "b3_roulette_error");
    const TITLES: &'static [(&'static str, &'static str)] = &[
        (Self::CLOSED, "b3_module_disabled_title"),
        ("b3_dice_insufficient_desc", "b3_dice_insufficient_title"),
        ("b3_roulette_no_health_desc", "b3_roulette_no_health_title"),
    ];

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let coins = seat.emojis.icon("coins");
        Self { coins }.wager(call, seat).await
    }
}

impl Wager for Roulette {
    async fn told(
        &self,
        seat: &Seat<'_>,
        stake: i32,
        played: Played<i32>,
    ) -> Result<Message, DbErr> {
        let player = seat.player().await?;
        let icon = |name: &str| seat.emojis.icon(name);
        let is_shot = played.outcome == LOADED;
        let result = if is_shot {
            let values: [(&str, &str); 2] =
                [("icon", &icon("fire")), ("damage", &DAMAGE.to_string())];
            seat.said_with("b3_roulette_shot", &values)
        } else {
            seat.said_with("b3_roulette_click", &[("icon", &icon("rpgFight"))])
        };
        let values: [(&str, &str); 9] = [
            ("bet", &stake.to_string()),
            ("currency", &seat.settings().currency_emoji),
            ("chamber", &played.outcome.to_string()),
            ("result", &result),
            ("gain", &format!("{:+}", played.net_gain)),
            ("balance", &played.balance.to_string()),
            ("hp", &player.health.to_string()),
            ("maxHp", &player.max_health.to_string()),
            ("hpIcon", &icon("rpgHp")),
        ];
        let mut fields = Vec::new();
        if is_shot && player.health <= 0 {
            fields.push((
                seat.said_with("b3_roulette_ko_name", &[("icon", &icon("error"))]),
                seat.said("b3_roulette_ko_value"),
                false,
            ));
        }
        Ok(Message::embed(Embed {
            title: seat.said_with("b3_roulette_title", &[("icon", &icon("rpgFight"))]),
            description: Some(seat.said_with("b3_roulette_desc", &values)),
            color: if is_shot { DANGER } else { SUCCESS },
            fields,
            ..Embed::default()
        }))
    }
}
