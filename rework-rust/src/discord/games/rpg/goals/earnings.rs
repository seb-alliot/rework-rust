//! The coins of the day and a day of work, from the buttons of the game (`handleDailyClaim`
//! and `handleWork` of `rpgPanelService.ts`).
use crate::fights::CountedDown;
use base_discord::requests::messages::Embed;
use discord_game_screens::{
    EarningTexts, Panel, Rpg, Seat,
    earnings::{STORIES, Shift},
};
use discord_shared::{checks::failures::Failed, screens::embeds};
use guild_progression::{
    objectives::Objectives,
    players::Playing,
    purses::{Daily, Purse, Work},
    quests::Objective,
};
use guild_rpg::chance::SeededRng;

pub(super) async fn claim(seat: &Seat<'_>) -> Result<(), Failed> {
    let (reward, streak, balance) = match seat.daily().await {
        Ok(Daily::Claimed {
            reward,
            streak,
            balance,
            ..
        }) => (reward, streak, balance),
        Ok(Daily::Waiting { hours, minutes }) => {
            let (hours, minutes) = (hours.to_string(), minutes.to_string());
            let left = [("hours", hours.as_str()), ("minutes", minutes.as_str())];
            let left = seat.said_with("rpg_daily_unavailable_desc", &left);
            return seat.tell_failure("rpg_daily_unavailable_title", left).await;
        }
        Err(why) => return seat.refuse(why).await,
    };
    seat.count(Objective::DailyClaims, 1).await;

    let settings = seat.settings();
    let reward = reward.to_string();
    let gained = [
        ("reward", reward.as_str()),
        ("emoji", settings.currency_emoji.as_str()),
        ("currency", settings.currency_name.as_str()),
    ];
    let told = seat.said_with("rpg_daily_desc", &gained);
    let title = seat.said("rpg_daily_title");
    let embed = Embed {
        fields: vec![
            (
                seat.said("rpg_daily_new_balance"),
                seat.purse(balance),
                false,
            ),
            (
                seat.said("rpg_daily_streak_name"),
                seat.streak_line(streak),
                false,
            ),
        ],
        ..embeds::success(seat.call.lang, &title, told).await
    };
    seat.show(Rpg::alone(seat, embed)).await
}

pub(super) async fn work(seat: &Seat<'_>) -> Result<(), Failed> {
    let shift = match seat.work().await {
        Ok(Work::Done {
            salary,
            xp,
            balance,
            level_up,
        }) => Shift {
            story: SeededRng::unguessable().between(1, STORIES),
            salary,
            xp,
            balance,
            level_up,
        },
        Ok(Work::Waiting(again)) => {
            let when = again.counted_down();
            let tired = seat.said_with("b5_work_cooldown_desc", &[("when", &when)]);
            return seat.tell_error(tired).await;
        }
        Err(why) => return seat.refuse(why).await,
    };
    let (told, fields) = seat.told_shift(&shift);
    let title = seat.said("b5_work_done_title");
    let embed = Embed {
        fields,
        ..embeds::success(seat.call.lang, &title, told).await
    };
    seat.show(Rpg::alone(seat, embed)).await
}
