//! The sheet of a guild, read by its members and by the others.
use super::{DIRECTORY, GUILD, texts::GuildTexts};
use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
};
use discord_game_screens::{GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use discord_shared::screens::embeds;
use guild_adventures::guilds::directory::sheet;
use guild_progression::refusals::Stopped;

const LONGEST_NAME: usize = 60;

pub(super) struct GuildSheet {
    pub guild_id: String,
}

impl Screen for GuildSheet {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let Some(sheet) = sheet(seat, &self.guild_id).await? else {
            let title = seat.said("rpg_guilds_title");
            let why = seat.said("rpg_guilds_not_found");
            let embed = embeds::failure(seat.call.lang, &title, why).await;
            return Ok(Rpg::alone(seat, embed));
        };
        let guild = &sheet.listed.guild;
        let occupancy = seat.occupancy(&sheet.listed);
        let leader = format!("<@{}>", guild.owner_id);
        let mut fields = vec![
            seat.level_field(guild),
            seat.field("rpgClan", "rpg_guild_field_members", occupancy, true),
            seat.field("rpgGuild", "rpg_guilds_field_leader", leader, true),
            seat.xp_field(guild),
        ];
        if let Some((count, perks)) = &sheet.village {
            let told = if *count > 0 {
                let count = count.to_string();
                let built = seat.said_with("rpg_guilds_buildings", &[("count", &count)]);
                format!("{built}\n{}", seat.perks_line(perks))
            } else {
                seat.said("rpg_guilds_no_building")
            };
            let name = format!("🏘️ {}", seat.said("rpg_village_title"));
            fields.push((name, told, false));
        }
        // Told to all, it would name the rich ones to aim at.
        if sheet.is_own {
            fields.push(seat.treasury_field(guild));
        }
        let roster = sheet.roster.iter();
        let roster: Vec<String> = roster
            .map(|(user_id, level)| format!("<@{user_id}> ({level})"))
            .collect();
        if !roster.is_empty() {
            let name = seat.said("rpg_guilds_field_roster");
            fields.push((name, seat.members(&roster), false));
        }
        let embed = Embed {
            title: format!("{} {}", guild.emoji, guild.name.shortened(LONGEST_NAME)),
            description: Some(seat.description_of(guild)),
            color: colors::TEAM,
            fields,
            ..Embed::default()
        };

        let directory = ("rpgGuild", "rpg_guilds_btn_directory");
        let mut buttons = vec![seat.section_button(Style::Secondary, directory, DIRECTORY)];
        if sheet.may_join {
            let join = ("rpgClan", "rpg_hub_guild_btn_join");
            let id = [guild.id.as_str()];
            buttons.push(Rpg::button(seat, Style::Success, join, "guildjoinid", &id));
        } else if sheet.is_own {
            let own = ("rpgGuild", "rpg_hub_btn_guild");
            buttons.push(seat.section_button(Style::Primary, own, GUILD));
        }
        buttons.push(Rpg::home_button(seat));
        Ok(View::of_embeds(vec![embed]).with_rows([Component::buttons(buttons)]))
    }
}
