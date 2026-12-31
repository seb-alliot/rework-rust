//! Where a player stands in the arena, and who they may challenge.
use super::Streaks;
use base_discord::requests::messages::{
    Embed,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use entities_games::{rpg_arena_match::Model as FoughtDuel, rpg_arena_record::Model as Record};
use guild_adventures::arena::{
    ENERGY_COST, Hindrance, LEAST_LEVEL,
    ratings::{Opponent, Tier},
    standings::{self, Standings},
};
use guild_progression::{players::Playing, refusals::Stopped};

/// What `rpg:nav:` calls the arena.
pub const ARENA: &str = "arena";
/// What `rpg:` calls the menu of the opponents.
pub(super) const FIGHT: &str = "arenafight";
const LONGEST_FIELD: usize = 1_024;

pub struct ArenaScreen;

impl Screen for ArenaScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let seen = standings::of(seat).await?;
        let own = &seen.own;
        let tier = Tier::of(own.rating);
        let (rating, rank, total) = (
            own.rating.to_string(),
            seen.rank.to_string(),
            seen.total.to_string(),
        );
        let values = [
            ("emoji", tier.emoji),
            ("tier", tier.name),
            ("rating", rating.as_str()),
            ("rank", rank.as_str()),
            ("total", total.as_str()),
        ];
        let title = seat.said("rpg_arena_title");
        let embed = Embed {
            title: format!("{} {title}", seat.emojis.icon("rpgWar")),
            description: Some(seat.said_with("rpg_arena_desc", &values)),
            color: colors::COMBAT,
            fields: fields(seat, &seen),
            footer: closed_for(seat, &seen),
            ..Embed::default()
        };
        // Why there is nobody to choose is under the screen.
        let menu = embed.footer.is_none().then(|| {
            let id = Rpg::id(seat, FIGHT, &[]);
            let asked = Asked::one(id, seat.said("rpg_arena_select_placeholder"));
            let choices = seen.opponents.iter().map(|one| choice(seat, one));
            Component::menu(Menu::of_choices(asked, choices.collect()))
        });
        let rows = menu.into_iter().chain([Rpg::home_row(seat)]);
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

fn choice(seat: &Seat<'_>, opponent: &Opponent) -> Choice {
    let tier = Tier::of(opponent.rating);
    let level = opponent.level.to_string();
    Choice {
        label: format!("{} · {} pts", tier.name, opponent.rating),
        value: opponent.user_id.clone(),
        description: Some(seat.said_with("rpg_arena_opponent_desc", &[("level", &level)])),
        emoji: tier.emoji.as_emoji(),
        is_chosen: false,
    }
}

/// Why nobody can be challenged, `None` when somebody can.
fn closed_for(seat: &Seat<'_>, seen: &Standings) -> Option<String> {
    let (text, name, value) = match seen.hindrance {
        Some(Hindrance::Level) => {
            let level = seat.rule(LEAST_LEVEL).into();
            ("rpg_arena_blocked_level", "level", level)
        }
        Some(Hindrance::Energy) => {
            let cost = seat.rule(ENERGY_COST).into();
            ("rpg_arena_blocked_energy", "energy", cost)
        }
        Some(Hindrance::Waiting(seconds)) => ("rpg_arena_blocked_cooldown", "seconds", seconds),
        None if seen.opponents.is_empty() => {
            let level = seat.rule(LEAST_LEVEL).into();
            ("rpg_arena_no_opponent", "level", level)
        }
        None => return None,
    };
    let value: i64 = value;
    Some(seat.said_with(text, &[(name, &value.to_string())]))
}

fn fields(seat: &Seat<'_>, seen: &Standings) -> Vec<(String, String, bool)> {
    let own = &seen.own;
    let (wins, losses) = (own.wins.to_string(), own.losses.to_string());
    let (best, streak) = (own.best_rating.to_string(), seat.streak(own.streak));
    let record = [
        ("wins", wins.as_str()),
        ("losses", losses.as_str()),
        ("best", best.as_str()),
        ("streak", streak.as_str()),
    ];
    let (cost, level) = (seat.rule(ENERGY_COST), seat.rule(LEAST_LEVEL));
    let (cost, level) = (cost.to_string(), level.to_string());
    let entry = [("energy", cost.as_str()), ("level", level.as_str())];
    let mut fields = vec![
        (
            seat.said("rpg_arena_field_record"),
            seat.said_with("rpg_arena_record_value", &record),
            true,
        ),
        (
            seat.said("rpg_arena_field_entry"),
            seat.said_with("rpg_arena_entry_value", &entry),
            true,
        ),
    ];
    let leaders = seen.leaders.iter().enumerate();
    let leaders: Vec<String> = leaders
        .map(|(at, record)| standing(seat, record, at + 1))
        .collect();
    let defenses = seen.defenses.iter().map(|duel| defense(seat, duel));
    let defenses: Vec<String> = defenses.collect();
    let lists = [
        ("rpg_arena_field_leaderboard", leaders),
        ("rpg_arena_field_defenses", defenses),
    ];
    for (name, lines) in lists {
        if !lines.is_empty() {
            let lines = lines.join("\n").shortened(LONGEST_FIELD);
            fields.push((seat.said(name), lines, false));
        }
    }
    fields
}

fn standing(seat: &Seat<'_>, record: &Record, rank: usize) -> String {
    let place = match rank {
        1 => seat.emojis.icon("rank1"),
        2 => seat.emojis.icon("rank2"),
        3 => seat.emojis.icon("rank3"),
        _ => format!("**#{rank}**"),
    };
    let user = format!("<@{}>", record.user_id);
    let user = if record.user_id == seat.user_id() {
        format!("__{user}__")
    } else {
        user
    };
    format!(
        "{place} {user} — {} **{}** ({}V / {}D)",
        Tier::of(record.rating).emoji,
        record.rating,
        record.wins,
        record.losses
    )
}

fn defense(seat: &Seat<'_>, duel: &FoughtDuel) -> String {
    let text = if duel.winner_id == seat.user_id() {
        "rpg_arena_defense_won"
    } else {
        "rpg_arena_defense_lost"
    };
    let points = duel.rating_change.to_string();
    let values = [
        ("id", duel.challenger_id.as_str()),
        ("points", points.as_str()),
    ];
    seat.said_with(text, &values)
}
