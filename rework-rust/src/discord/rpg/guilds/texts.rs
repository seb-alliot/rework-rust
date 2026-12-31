//! What the screens of a guild say alike, whether the player is in it or not.
use base_discord::requests::messages::components::{Button, Style};
use discord_game_screens::{FittedList, GameIcons, Gauge, Panel, Rpg, Seat, lists::LONGEST_FIELD};
use entities_games::rpg_guild::Model as Guild;
use guild_adventures::guilds::{capacity, directory::Listed};
use guild_progression::characters::guild_xp_to_leave;
use guild_rpg::characters::village::Perks;

/// Name, value, and whether it sits beside the others.
pub type Field = (String, String, bool);

pub trait GuildTexts {
    /// `label` is the key of the name, which `icon` comes before.
    fn field(&self, icon: &str, label: &str, value: String, is_beside: bool) -> Field;

    fn level_field(&self, guild: &Guild) -> Field;
    fn xp_field(&self, guild: &Guild) -> Field;
    fn treasury_field(&self, guild: &Guild) -> Field;

    fn description_of(&self, guild: &Guild) -> String;

    /// How many are in it, and how many it may hold.
    fn occupancy(&self, listed: &Listed) -> String;

    /// The members in the field of an embed, those left out counted.
    fn members(&self, members: &[String]) -> String;

    /// What the village gives, in a line.
    fn perks_line(&self, perks: &Perks) -> String;

    /// A button that leads to the screen `section`.
    fn section_button(&self, style: Style, looks: (&str, &str), section: &str) -> Button;
}

impl GuildTexts for Seat<'_> {
    fn field(&self, icon: &str, label: &str, value: String, is_beside: bool) -> Field {
        let name = format!("{} {}", self.emojis.icon(icon), self.said(label));
        (name, value, is_beside)
    }

    fn level_field(&self, guild: &Guild) -> Field {
        let level = guild.level.to_string();
        let level = self.said_with("rpg_profile_level_value", &[("level", &level)]);
        self.field("star", "rpg_guild_field_level", level, true)
    }

    fn xp_field(&self, guild: &Guild) -> Field {
        let (xp, needed) = (guild.xp, guild_xp_to_leave(guild.level));
        let gauge = self.emojis.gauge(xp.into(), needed.into(), Gauge::Xp);
        let told = format!("{xp} / {needed} XP\n{gauge}");
        self.field("rpgXp", "rpg_guild_field_xp", told, false)
    }

    fn treasury_field(&self, guild: &Guild) -> Field {
        let amount = guild.treasury.to_string();
        let amount = self.said_with("rpg_guild_treasury_value", &[("amount", &amount)]);
        self.field("coins", "rpg_guild_field_treasury", amount, true)
    }

    fn description_of(&self, guild: &Guild) -> String {
        let written = guild.description.as_ref().filter(|text| !text.is_empty());
        written.map_or_else(|| self.said("rpg_guild_no_description"), Clone::clone)
    }

    fn occupancy(&self, listed: &Listed) -> String {
        let most = capacity(listed.guild.level).to_string();
        let members = listed.members.to_string();
        let values = [("members", members.as_str()), ("capacity", most.as_str())];
        self.said_with("rpg_guilds_occupancy", &values)
    }

    fn members(&self, members: &[String]) -> String {
        members.fitted(", ", LONGEST_FIELD, |hidden| {
            self.said_with("rpg_guild_members_more", &[("count", &hidden.to_string())])
        })
    }

    fn perks_line(&self, perks: &Perks) -> String {
        let shares = [
            ("rpgShop", '−', perks.shop_discount),
            ("rpgForge", '+', perks.forge_success),
            ("rpgXp", '+', perks.more_xp),
            ("coins", '+', perks.more_coins),
        ];
        let shares =
            shares
                .into_iter()
                .filter(|(.., share)| *share > 0.0)
                .map(|(icon, sign, share)| {
                    let percent = (share * 100.0).round();
                    format!("{} {sign}{percent} %", self.emojis.icon(icon))
                });
        let numbers = [
            ("rpgAtk", perks.attack),
            ("rpgDef", perks.defense),
            ("rpgHp", perks.max_health),
        ];
        let numbers = numbers
            .into_iter()
            .filter(|(_, more)| *more > 0.0)
            .map(|(icon, more)| format!("{} +{more}", self.emojis.icon(icon)));
        let parts: Vec<String> = shares.chain(numbers).collect();
        if parts.is_empty() {
            self.said("rpg_village_no_perk")
        } else {
            parts.join(" · ")
        }
    }

    fn section_button(&self, style: Style, looks: (&str, &str), section: &str) -> Button {
        Rpg::button(self, style, looks, "nav", &[section])
    }
}
