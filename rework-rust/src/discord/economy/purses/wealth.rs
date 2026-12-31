//! `/coins` and `/richest`: who has what.
use runique::prelude::*;
use twilight_model::user::User;

use super::{
    answers::{Answered, AtServer, Card, Said},
    typed::MEMBER,
};
use base_discord::requests::messages::{Embed, Message, components::Component};
use base_discord_people::identities::{IMAGES, image_format, usual_avatar};
use discord_game_screens::{GameIcons, Seat};
use discord_shared::{calls::CommandCall, panels::PRIMARY};
use entities_games::rpg_profile::{Column, Entity};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

const LISTED: u64 = 10;

/// The picture of the account, whatever they chose for the server.
fn picture_of(user: &User) -> String {
    let id = user.id.to_string();
    match user.avatar.map(|hash| hash.to_string()) {
        Some(hash) => {
            let kind = image_format(&hash);
            format!("{IMAGES}/avatars/{id}/{hash}.{kind}?size=128")
        }
        None => usual_avatar(&id),
    }
}

pub struct Coins;

impl Answered for Coins {
    const FAILURE: (&'static str, &'static str) = ("b3_error_title", "b3_coins_error_desc");
    const IN_PANEL: bool = true;

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let user = call.member(MEMBER).map_or(&call.user, |chosen| chosen.user);
        if user.bot {
            return Err(Refusal::of("b3_coins_bot_error", &[]).into());
        }
        let user_id = user.id.to_string();
        let player = seat.member(&user_id).player().await?;
        let settings = seat.settings();
        let title: [(&str, &str); 2] = [
            ("coins", &seat.emojis.icon("coins")),
            ("name", user.global_name.as_ref().unwrap_or(&user.name)),
        ];
        let balance: [(&str, &str); 4] = [
            ("userId", &user_id),
            ("balance", &player.balance.to_string()),
            ("currencyEmoji", &settings.currency_emoji),
            ("currencyName", &settings.currency_name),
        ];
        let card = Card {
            color: PRIMARY,
            title: seat.said_with("b3_coins_title", &title),
            picture: Some(picture_of(user)),
            parts: vec![Component::text(
                seat.said_with("b3_coins_balance", &balance),
            )],
            footer: None,
        };
        Ok(Said::ToAll(card.into()))
    }
}

pub struct Richest;

impl Answered for Richest {
    const FAILURE: (&'static str, &'static str) = ("b5_err_title", "b5_richest_error");

    async fn answer(_call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let richest: Vec<(String, i32, i32)> =
            search!(Entity => GuildId eq seat.data_id(), desc Balance)
                .into_select()
                .select_only()
                .columns([Column::UserId, Column::Balance, Column::Level])
                .limit(LISTED)
                .into_tuple()
                .all(seat.db())
                .await?;
        if richest.is_empty() {
            return Ok(Said::ToOne(Message::text(seat.said("b5_richest_none"))));
        }
        let currency = &seat.settings().currency_emoji;
        let lines = richest
            .iter()
            .enumerate()
            .map(|(at, (user_id, balance, level))| {
                let medal = match at {
                    0 => "🥇".to_string(),
                    1 => "🥈".to_string(),
                    2 => "🥉".to_string(),
                    _ => format!("`#{}`", at + 1),
                };
                let level = seat.said_with("b5_richest_level", &[("level", &level.to_string())]);
                format!("{medal} <@{user_id}> - **{balance}** {currency} ({level})")
            });
        let lines: Vec<String> = lines.collect();
        let name = seat.server_name().await;
        let title = seat.said_with("b5_richest_title", &[("guild", &name)]);
        Ok(Said::ToAll(Message::embed(Embed {
            title: format!("{} {title}", seat.emojis.icon("coins")),
            description: Some(lines.join("\n")),
            color: PRIMARY,
            ..Embed::default()
        })))
    }
}
