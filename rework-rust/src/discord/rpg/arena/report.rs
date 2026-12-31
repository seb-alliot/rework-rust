//! What became of a duel.
use super::{ARENA, Streaks};
use crate::fights::{DEFEAT, FightTexts, VICTORY};
use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Seat, View};
use guild_adventures::arena::duel::{Exchange, Left, Report};
use guild_rpg::chance::js_numbers::rounded;

const SHOWN_EXCHANGES: usize = 5;
const LONGEST_FIELD: usize = 1_024;

pub(super) fn view(seat: &Seat<'_>, opponent_id: &str, fought: &Report) -> View {
    let (you, opponent) = (seat.said("rpg_arena_log_you"), format!("<@{opponent_id}>"));
    let (points, rating) = (fought.points.to_string(), fought.rating.to_string());
    let told = [
        ("id", opponent_id),
        ("points", points.as_str()),
        ("rating", rating.as_str()),
    ];
    let gauge = |left: Left| {
        let (health, most) = (rounded(left.health) as i64, rounded(left.most) as i64);
        seat.emojis.health_in_fight(health, most)
    };
    let gauges = format!(
        "{you} {}\n{opponent} {}",
        gauge(fought.own),
        gauge(fought.other)
    );
    let last = fought.exchanges.len().saturating_sub(SHOWN_EXCHANGES);
    let exchanges = fought.exchanges[last..].iter().map(|exchange| {
        let who = if exchange.is_own { &you } else { &opponent };
        written(seat, who, exchange)
    });
    let exchanges: Vec<String> = exchanges.collect();
    let mut exchanges = exchanges.join("\n").shortened(LONGEST_FIELD);
    if exchanges.is_empty() {
        exchanges.push('—');
    }
    let (coins, xp) = (fought.coins.to_string(), fought.xp.to_string());
    let reward = [("coins", coins.as_str()), ("xp", xp.as_str())];
    let reward = seat.said_with("rpg_arena_reward_value", &reward);
    let mut fields = vec![
        (seat.said("rpg_arena_field_duel"), gauges, false),
        (seat.said("rpg_arena_field_log"), exchanges, false),
        (seat.said("rpg_arena_field_reward"), reward, false),
    ];
    fields.extend(seat.level_reached(fought.level));

    let (title, color) = if fought.is_won {
        ("rpg_arena_win_title", VICTORY)
    } else {
        ("rpg_arena_lose_title", DEFEAT)
    };
    let embed = Embed {
        title: seat.said(title),
        description: Some(seat.said_with("rpg_arena_result_desc", &told)),
        color,
        fields,
        footer: Some(seat.streak(fought.streak)),
        ..Embed::default()
    };
    let looks = ("rpgWar", "rpg_arena_btn_again");
    let again = Rpg::button(seat, Style::Danger, looks, "nav", &[ARENA]);
    let row = Component::buttons(vec![again, Rpg::home_button(seat)]);
    View::of_embeds(vec![embed]).with_rows([row])
}

fn written(seat: &Seat<'_>, who: &str, exchange: &Exchange) -> String {
    let mut told = format!("{who} — **{}**", exchange.damage);
    if exchange.is_critical {
        told.push(' ');
        told.push_str(&seat.emojis.icon("rpgCrit"));
    }
    if let Some(skill) = exchange.skill_name {
        told.push_str(&format!(" *({skill})*"));
    }
    told
}
