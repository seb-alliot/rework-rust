//! `/daily` and `/work`: what a member earns by themselves.
use runique::prelude::*;

use super::answers::{Answered, Said};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component},
};
use discord_game_screens::{
    EarningTexts, Seat,
    earnings::{STORIES, Shift},
};
use discord_shared::{
    screens::{embeds, panels::SUCCESS},
    sending::calls::CommandCall,
};
use guild_progression::{
    players::Playing,
    purses::{Daily as Claim, Purse, Work as Day},
    refusals::{Refusal, Stopped},
};
use guild_rpg::chance::SeededRng;

/// Top.gg takes a vote every twelve hours: who claims each day is who may vote. A
/// white-label server never sees it, another bot serves it.
const VOTE: &str = "https://top.gg/bot/1481651387317354598/vote";

pub struct Daily;

impl Answered for Daily {
    const FAILURE: (&'static str, &'static str) = ("b2_err_title", "b2_daily_error");

    async fn answer(_call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let with_vote = |embed: Embed| {
            let vote = Button::link(VOTE, seat.said("b2_daily_vote_button"));
            Message::embed(embed).with_components(vec![Component::buttons(vec![vote])])
        };
        let (reward, streak, balance) = match seat.daily().await? {
            Claim::Claimed {
                reward,
                streak,
                balance,
                ..
            } => (reward, streak, balance),
            Claim::Waiting { hours, minutes } => {
                let left: [(&str, &str); 2] = [
                    ("hours", &hours.to_string()),
                    ("minutes", &minutes.to_string()),
                ];
                let title = seat.said("b2_daily_unavailable_title");
                let told = seat.said_with("b2_daily_unavailable_desc", &left);
                let embed = embeds::failure(seat.call.lang, &title, told).await;
                return Ok(Said::ToOne(with_vote(embed)));
            }
        };
        let settings = seat.settings();
        let gained: [(&str, &str); 3] = [
            ("reward", &reward.to_string()),
            ("emoji", &settings.currency_emoji),
            ("name", &settings.currency_name),
        ];
        Ok(Said::ToAll(with_vote(Embed {
            title: seat.said("b2_daily_reward_title"),
            description: Some(seat.said_with("b2_daily_reward_desc", &gained)),
            color: SUCCESS,
            fields: vec![
                (
                    seat.said("b2_daily_new_balance"),
                    seat.purse(balance),
                    false,
                ),
                (
                    seat.said("rpg_daily_streak_name"),
                    seat.streak_line(streak),
                    false,
                ),
            ],
            ..Embed::default()
        })))
    }
}

pub struct Work;

impl Answered for Work {
    const FAILURE: (&'static str, &'static str) = ("b5_err_title", "b5_work_error");
    const TITLES: &'static [(&'static str, &'static str)] =
        &[("b5_work_cooldown_desc", "b5_work_tired_title")];

    async fn answer(_call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let shift = match seat.work().await? {
            Day::Done {
                salary,
                xp,
                balance,
                level_up,
            } => Shift {
                story: SeededRng::unguessable().between(1, STORIES),
                salary,
                xp,
                balance,
                level_up,
            },
            Day::Waiting(again) => {
                let when = format!("<t:{}:R>", again.and_utc().timestamp());
                return Err(Refusal::of("b5_work_cooldown_desc", &[("when", &when)]).into());
            }
        };
        let (told, fields) = seat.told_shift(&shift);
        Ok(Said::ToAll(Message::embed(Embed {
            title: seat.said("b5_work_done_title"),
            description: Some(told),
            color: SUCCESS,
            fields,
            ..Embed::default()
        })))
    }
}
