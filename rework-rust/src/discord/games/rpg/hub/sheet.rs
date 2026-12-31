//! The character at the top of the first screen: what they wear and are worth, their purse,
//! their class and their guild (`buildHubContainer` of `rpgPanelService.ts`).
use runique::prelude::*;
use twilight_model::user::User;

use super::{card::Drawn, gear::Gear};
use crate::{bag_screens::item_texts::ItemTexts, journeys::DestinationTexts};
use base_discord::requests::{attached_files::AttachedFile, messages::components::Component};
use discord_game_screens::{GameIcons, GameText, Gauge, Seat, icons::gauge_number};
use discord_shared::sending::calls::shown_name;
use entities_games::{
    rpg_guild::{Entity as Guilds, Model as Guild},
    rpg_profile::Model as Player,
    rpg_title::{Entity as Titles, Model as Title},
};
use guild_progression::{
    characters::xp_to_leave,
    players::{Playing, slots::Wears},
    refusals::Stopped,
    worth::Belongings,
};
use guild_rpg::{characters::statistics::Statistics, fighters::classes::class};
use guild_rpg_pictures::character_card::PICTURE_NAME;

const LONGEST_GUILD_NAME: usize = 30;
const BETWEEN: &str = "  ·  ";

pub(super) struct Sheet {
    pub(super) player: Player,
    pub(super) parts: Vec<Component>,
    /// The card its parts show.
    pub(super) picture: Option<AttachedFile>,
}

/// The character of `whose`, shown to who sits in `seat`.
pub(super) async fn read(
    seat: &Seat<'_>,
    whose: &impl Playing,
    account: &User,
) -> Result<Sheet, Stopped> {
    let db = seat.db();
    let name = shown_name(None, account);
    let player = whose.player().await?;
    let belongings = Belongings::of(db, whose.settings(), std::slice::from_ref(&player)).await?;
    let statistics = belongings.statistics_of(&player);
    let title = match player.active_title_id.as_deref() {
        Some(id) => search!(Titles => Id eq id).first(db).await?,
        None => None,
    };
    let guild = match player.rpg_guild_id.as_deref() {
        Some(id) => search!(Guilds => Id eq id).first(db).await?,
        None => None,
    };
    let gear = Gear::of(db, &player).await?;
    let picture = Drawn {
        seat,
        account,
        player: &player,
        statistics: &statistics,
        gear: &gear,
        guild: guild.as_ref(),
        title: title.as_ref(),
    };
    let picture = picture.card().await;
    let mut parts = Vec::with_capacity(5);
    if picture.is_some() {
        parts.push(Component::text(heading(seat, &player, name, None)));
        let address = format!("attachment://{PICTURE_NAME}");
        parts.push(Component::gallery([address]));
    } else {
        // The card says most of it: without one, words must.
        let figures = figures(seat, &player, &statistics);
        let worn = gear.in_words(seat, &player);
        parts.push(Component::text(heading(
            seat,
            &player,
            name,
            title.as_ref(),
        )));
        parts.push(Component::text(format!("{figures}\n\n{worn}")));
    }
    parts.push(Component::separator(true));
    parts.push(Component::text(summary(seat, &player, guild.as_ref())));
    let notes = notes(seat, &player);
    if !notes.is_empty() {
        parts.push(Component::text(format!("-# {}", notes.join(BETWEEN))));
    }
    Ok(Sheet {
        player,
        parts,
        picture,
    })
}

fn heading(seat: &Seat<'_>, player: &Player, name: &str, title: Option<&Title>) -> String {
    let icon = seat.emojis.icon("rpgCharacter");
    let head = seat.said_with("rpg_profile_title", &[("name", name)]);
    let title = title.map_or_else(String::new, |title| format!("*{}*\n", title.name));
    let place = if player.is_traveling {
        let to = player.travel_destination.as_deref().unwrap_or_default();
        let to = seat.destination_name(to);
        let going = seat.said_with("rpg_profile_traveling", &[("dest", &to)]);
        format!("{} {going}", seat.emojis.icon("rpgTravel"))
    } else {
        let resting = seat.said("rpg_profile_resting");
        format!("{} {resting}", seat.emojis.icon("rpgRest"))
    };
    format!("## {icon} {head}\n{title}{place}")
}

/// The three gauges in words, then what the character is worth in a fight.
fn figures(seat: &Seat<'_>, player: &Player, statistics: &Statistics) -> String {
    let emojis = &seat.emojis;
    // Whole, like the others. Taking off what gave health must not leave more than the most.
    let most_health = statistics.max_health as i64;
    let health = i64::from(player.health).min(most_health);
    let (xp, next) = (i64::from(player.xp), i64::from(xp_to_leave(player.level)));
    let energy = i64::from(player.energy);
    let most_energy = i64::from(player.most_energy(seat.settings()));
    let gauges = [
        format!(
            "{} {health} / {most_health} {}",
            emojis.icon("rpgHp"),
            emojis.gauge(health, most_health, Gauge::Health)
        ),
        format!(
            "{} {xp} / {next} {}",
            emojis.icon("rpgXp"),
            emojis.gauge(xp, next, Gauge::Xp)
        ),
        format!(
            "{} {} / {} {}",
            emojis.icon("rpgEnergy"),
            gauge_number(energy),
            gauge_number(most_energy),
            emojis.gauge(energy, most_energy, Gauge::Energy)
        ),
    ];
    let fighting = seat.said_with(
        "rpg_profile_combat_stats_value",
        &[
            ("iAtk", &emojis.icon("rpgAtk")),
            ("atk", &statistics.attack.to_string()),
            ("iDef", &emojis.icon("rpgDef")),
            ("def", &statistics.defense.to_string()),
            ("iSpd", &emojis.icon("rpgSpd")),
            ("spd", &statistics.speed.to_string()),
        ],
    );
    let critical = (statistics.critical_chance * 100.0).round().to_string();
    let critical = seat.said_with(
        "rpg_profile_crit_value",
        &[("iCrit", &emojis.icon("rpgCrit")), ("crit", &critical)],
    );
    format!("{}\n\n{fighting}\n{critical}", gauges.join("\n"))
}

/// What is looked at the most before playing, on one line.
fn summary(seat: &Seat<'_>, player: &Player, guild: Option<&Guild>) -> String {
    let settings = seat.settings();
    let purse = format!(
        "{} **{}** {}",
        settings.currency_emoji, player.balance, settings.currency_name
    );
    let class = class(player.class_name.as_deref()).map_or_else(
        || {
            let level = seat.rule("classUnlockLevel");
            let none = seat.said_number("rpg_profile_class_none", "level", level);
            format!("{} {none}", seat.emojis.icon("rpgEnchant"))
        },
        |class| format!("{} **{}**", class.emoji, class.name),
    );
    let guild = guild.map_or_else(
        || {
            let none = seat.said("rpg_profile_guild_none");
            format!("{} {none}", seat.emojis.icon("rpgGuild"))
        },
        |guild| {
            let name = guild.name.shortened(LONGEST_GUILD_NAME);
            let coins = seat.emojis.icon("coins");
            format!("{} **{name}** · {coins} {}", guild.emoji, guild.treasury)
        },
    );
    [purse, class, guild].join(BETWEEN)
}

/// The passive of the class, and the points left to spend.
fn notes(seat: &Seat<'_>, player: &Player) -> Vec<String> {
    let passive = class(player.class_name.as_deref());
    let passive = passive.map(|class| format!("*{}*", class.passive_name));
    let points = [
        ("rpg_profile_pending_stat_points", player.stat_points),
        ("rpg_profile_pending_skill_points", player.skill_points),
    ];
    let points = points.into_iter().filter(|(_, left)| *left > 0);
    passive
        .into_iter()
        .chain(points.map(|(text, left)| seat.said_number(text, "points", left)))
        .collect()
}
