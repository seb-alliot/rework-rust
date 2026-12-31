//! `/quests list`: the quests under way, told apart by how long they last
//! (`apps/bot/src/commands/community/quests.ts`).
use base_discord::requests::messages::components::Component;
use discord_game_screens::{FittedList, Seat};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        panels::{DARK, PRIMARY, Panel},
        progress_bar::progress_bar,
    },
    sending::calls::CommandCall,
};
use entities_games::rpg_quest::RpgQuestScope;
use guild_adventures::goals::{Followed, followed};
use guild_quests::rules::{Reward, read_rewards};

/// A quest that lasts as long isn't one of the day.
const WEEK_HOURS: i32 = 168;
const BAR_SIZE: usize = 8;
/// Discord refuses a message of more than 4000 characters: the lists share this many.
const LONGEST_LISTS: usize = 3400;

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let Some(seat) = Seat::of_command(call).await? else {
        return Ok(());
    };
    let quests = followed(&seat).await?;
    let title = seat.said("c4_quests_title");
    let (color, parts) = if quests.is_empty() {
        let none = seat.said("c4_quests_none");
        let none = seat.emojis.draw(&format!(":info: {none}"));
        (DARK, vec![Component::text(none)])
    } else {
        (PRIMARY, lists(&seat, &quests))
    };
    let panel = Panel {
        color,
        title: format!("{} {title}", seat.emojis.draw(":fire:")),
        picture: None,
        parts,
        footer: title,
    };
    call.edit_answer(&panel.drawn(&seat.emojis)).await
}

fn lists(seat: &Seat<'_>, quests: &[Followed]) -> Vec<Component> {
    let of = |is_listed: fn(&Followed) -> bool| {
        let listed = quests.iter().filter(|quest| is_listed(quest));
        listed.map(|quest| told(seat, quest)).collect::<Vec<_>>()
    };
    let mut lists = vec![
        (
            ":calendar:",
            "c4_quests_daily",
            of(|quest| is_own(quest) && quest.quest.window_hours < WEEK_HOURS),
        ),
        (
            ":calendar:",
            "c4_quests_weekly",
            of(|quest| is_own(quest) && quest.quest.window_hours >= WEEK_HOURS),
        ),
        (":shield:", "c4_quests_rpg_team", of(|quest| !is_own(quest))),
    ];
    lists.retain(|(.., quests)| !quests.is_empty());
    let longest = LONGEST_LISTS / Ord::max(1, lists.len());
    let more = |hidden: usize| {
        let hidden = hidden.to_string();
        seat.said_with("c4_quests_more", &[("count", &hidden)])
    };
    let lists = lists.into_iter().flat_map(|(sign, name, quests)| {
        let heading = format!("**{} {}**", seat.emojis.draw(sign), seat.said(name));
        [
            Component::separator(true),
            Component::text(heading),
            Component::text(quests.fitted("\n\n", longest, more)),
        ]
    });
    lists.collect()
}

fn is_own(followed: &Followed) -> bool {
    followed.quest.scope == RpgQuestScope::Member
}

fn told(seat: &Seat<'_>, followed: &Followed) -> String {
    let quest = &followed.quest;
    let (current, target) = (followed.current, quest.target);
    let sign = if followed.is_locked {
        "🔒"
    } else if followed.is_paid {
        ":success:"
    } else if followed.is_done() {
        ":star:"
    } else {
        ":dot:"
    };
    let team = followed.team.as_ref();
    let team = team.map_or_else(String::new, |team| format!(" - {team}"));
    let bar = progress_bar(
        &seat.emojis,
        (followed.share() * 100.0).min(100.0),
        BAR_SIZE,
    );
    let ends = followed.ends_at.and_utc().timestamp();
    let (sign, rewards) = (seat.emojis.draw(sign), rewards(followed));
    let rewards = seat.emojis.draw(&rewards.join(" + "));
    format!(
        "{sign} {} **{}**{team}\n{}\n{bar} `{current}/{target}` - {rewards} - <t:{ends}:R>",
        quest.emoji, quest.name, quest.description
    )
}

/// The coins, the XP, then how many other things.
fn rewards(followed: &Followed) -> Vec<String> {
    let quest = &followed.quest;
    let others = quest.rewards.as_ref().map(read_rewards).unwrap_or_default();
    let level_xp = others.iter().filter_map(|reward| match reward {
        Reward::LevelXp { amount } => Some(i64::from(*amount)),
        _ => None,
    });
    let level_xp: i64 = level_xp.sum();
    let others = others.iter();
    let others = others.filter(|reward| !matches!(reward, Reward::LevelXp { .. }));
    let amounts = [
        (i64::from(quest.reward_coins), ":coins:"),
        (i64::from(quest.reward_xp), ":xp:"),
        (level_xp, ":xp:"),
    ];
    let amounts = amounts.into_iter().filter(|(amount, _)| *amount > 0);
    let mut rewards = Vec::from_iter(amounts.map(|(amount, sign)| format!("{amount} {sign}")));
    let count = others.count();
    if count > 0 {
        rewards.push(format!("+{count} :star:"));
    }
    rewards
}
