//! The quests under way (`buildQuestsView` of `rpgPanelService.ts`).
use base_discord::requests::messages::Embed;
use discord_game_screens::{
    FittedList, GameIcons, Gauge, Panel, Rpg, Screen, Seat, View, icons::colors,
    lists::LONGEST_FIELD,
};
use guild_adventures::goals::{Followed, followed};
use guild_progression::refusals::Stopped;

pub struct QuestsScreen;

impl Screen for QuestsScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let mut quests = followed(seat).await?;
        let title = seat.said("rpg_quests_title");
        let mut embed = Embed {
            title: format!("{} {title}", seat.emojis.icon("rpgKey")),
            color: colors::HUB,
            ..Embed::default()
        };
        if quests.is_empty() {
            embed.description = Some(seat.said("rpg_quests_empty"));
            return Ok(Rpg::alone(seat, embed));
        }
        // What is left to do first, the closest to its end before the others.
        quests.sort_by(|one, other| {
            let undone_first = one.is_done().cmp(&other.is_done());
            undone_first.then_with(|| other.share().total_cmp(&one.share()))
        });
        let count = quests.len().to_string();
        embed.description = Some(seat.said_with("rpg_quests_desc", &[("count", &count)]));
        let lines: Vec<String> = quests.iter().map(|quest| told(seat, quest)).collect();
        let lines = lines.fitted("\n\n", LONGEST_FIELD, |hidden| {
            seat.said_with("rpg_quests_more", &[("count", &hidden.to_string())])
        });
        embed.fields = vec![(seat.said("rpg_quests_field_running"), lines, false)];
        Ok(Rpg::alone(seat, embed))
    }
}

/// What a quest asks, how far it is, and what it brings.
fn told(seat: &Seat<'_>, followed: &Followed) -> String {
    let quest = &followed.quest;
    let marker = if followed.is_done() { "✅" } else { "▶️" };
    let scope = followed.team.as_ref().map_or_else(
        || seat.said("rpg_quests_member_scope"),
        |team| seat.said_with("rpg_quests_team_scope", &[("team", team)]),
    );
    let rewards = [
        ("coins", quest.reward_coins, ""),
        ("rpgXp", quest.reward_xp, " XP"),
        ("rpgClan", quest.reward_clan_points, ""),
    ];
    let rewards: Vec<String> = rewards
        .into_iter()
        .filter(|(_, amount, _)| *amount > 0)
        .map(|(icon, amount, unit)| format!("{} {amount}{unit}", seat.emojis.icon(icon)))
        .collect();
    let rewards = if rewards.is_empty() {
        seat.said("rpg_quests_no_reward")
    } else {
        rewards.join(" · ")
    };
    let ends = followed.ends_at.and_utc().timestamp().to_string();
    let ends = seat.said_with("rpg_quests_ends", &[("ts", &ends)]);
    let target = quest.target;
    let reached = Ord::min(followed.current, target);
    let (reached, target) = (i64::from(reached), i64::from(target));
    let gauge = seat.emojis.counted_gauge(reached, target, Gauge::Xp);
    format!(
        "{marker} {} **{}** — {}\n{gauge}\n-# {scope} · {rewards} · {ends}",
        quest.emoji,
        quest.name,
        objective(seat, quest.objective.db_value())
    )
}

/// What a quest counts; its code for an objective without a text.
fn objective(seat: &Seat<'_>, code: &str) -> String {
    let key = format!("rpg_quest_objective_{}", code.to_lowercase());
    let said = seat.said(&key);
    // A text that doesn't exist comes back as its own key.
    if said.ends_with(&key) {
        code.to_string()
    } else {
        said
    }
}
