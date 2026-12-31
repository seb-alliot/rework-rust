//! The guilds of the server: without it, joining one asked for its exact name.
use super::texts::GuildTexts;
use base_discord::requests::messages::{
    Embed,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors, lists::LONGEST_FIELD,
};
use guild_adventures::guilds::{
    capacity,
    directory::{self, Listed},
};
use guild_progression::refusals::Stopped;

/// Those with a field of their own; the menu has them all.
const SHOWN: usize = 9;
const LONGEST_NAME: usize = 40;
const LONGEST_DESCRIPTION: usize = 90;
const LONGEST_LABEL: usize = 100;

pub struct DirectoryScreen;

impl Screen for DirectoryScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let listed = directory::read(seat).await?;
        let title = seat.said("rpg_guilds_title");
        let mut embed = Embed {
            title: format!("{} {title}", seat.emojis.icon("rpgGuild")),
            color: colors::TEAM,
            ..Embed::default()
        };
        if listed.guilds.is_empty() {
            embed.description = Some(seat.said("rpg_guilds_empty"));
            return Ok(Rpg::alone(seat, embed));
        }
        let count = listed.count.to_string();
        embed.description = Some(seat.said_with("rpg_guilds_desc", &[("count", &count)]));
        let shown = listed.guilds.iter().take(SHOWN).map(|one| {
            let is_own = listed.own_id.as_ref() == Some(&one.guild.id);
            let name = one.guild.name.shortened(LONGEST_NAME);
            (
                format!("{} {name}", one.guild.emoji),
                line(seat, one, is_own).shortened(LONGEST_FIELD),
                true,
            )
        });
        embed.fields = shown.collect();

        let asked = Asked::one(
            Rpg::id(seat, "guildview", &[]),
            seat.said("rpg_guilds_select_placeholder"),
        );
        let choices = listed.guilds.iter().map(|one| choice(seat, one));
        let menu = Component::menu(Menu::of_choices(asked, choices.collect()));
        Ok(View::of_embeds(vec![embed]).with_rows([menu, Rpg::home_row(seat)]))
    }
}

/// Enough to choose without opening each sheet.
fn line(seat: &Seat<'_>, listed: &Listed, is_own: bool) -> String {
    let guild = &listed.guild;
    let badge = if is_own {
        format!(" {}", seat.said("rpg_guilds_tag_mine"))
    } else if listed.is_full() {
        format!(" {}", seat.said("rpg_guilds_tag_full"))
    } else {
        String::new()
    };
    let mut told = format!(
        "{} **{}**{badge}\n{} Niv. {} · {} {}",
        guild.emoji,
        guild.name.shortened(LONGEST_NAME),
        seat.emojis.icon("star"),
        guild.level,
        seat.emojis.icon("rpgClan"),
        seat.occupancy(listed)
    );
    let description = guild.description.as_deref().unwrap_or_default();
    if !description.is_empty() {
        let description = description.shortened(LONGEST_DESCRIPTION);
        told.push_str(&format!("\n*{description}*"));
    }
    told
}

fn choice(seat: &Seat<'_>, listed: &Listed) -> Choice {
    let guild = &listed.guild;
    let (level, members) = (guild.level.to_string(), listed.members.to_string());
    let most = capacity(guild.level).to_string();
    let values = [
        ("level", level.as_str()),
        ("members", members.as_str()),
        ("capacity", most.as_str()),
    ];
    Choice {
        label: guild.name.shortened(LONGEST_LABEL),
        value: guild.id.clone(),
        description: seat
            .said_with("rpg_guilds_option_desc", &values)
            .as_description(),
        emoji: guild.emoji.as_emoji(),
        is_chosen: false,
    }
}
