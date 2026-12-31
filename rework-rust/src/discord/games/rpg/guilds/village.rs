//! The village: what the treasury was spent on, and what the leader may build next.
use super::{GUILD, texts::GuildTexts};
use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{
    GameText, Panel, Rpg, Screen, Seat, View, icons::colors, lists::LONGEST_FIELD,
};
use discord_shared::screens::embeds;
use guild_adventures::guilds::village::{self, Blocked, Site};
use guild_economy::people::guilds::TIERS;
use guild_progression::{players::Playing, refusals::Stopped};

const LONGEST_NAME: usize = 60;
const LONGEST_LABEL: usize = 100;

pub struct VillageScreen;

impl Screen for VillageScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let title = seat.said("rpg_village_title");
        let known = seat.player().await?;
        let guild_id = match known.rpg_guild_id.as_deref() {
            None => Err("rpg_village_no_guild"),
            // A message already sent may lead here once the server closed it.
            Some(_) if !seat.settings().village_enabled => Err("rpg_err_village_closed"),
            Some(guild_id) => Ok(guild_id),
        };
        let guild_id = match guild_id {
            Ok(guild_id) => guild_id,
            Err(why) => {
                let embed = embeds::failure(seat.call.lang, &title, seat.said(why)).await;
                return Ok(Rpg::alone(seat, embed));
            }
        };
        let village = village::read(seat, guild_id).await?;
        let guild = &village.guild;

        let (level, treasury) = (guild.level.to_string(), guild.treasury.to_string());
        let perks = seat.perks_line(&village.perks);
        let values = [
            ("level", level.as_str()),
            ("treasury", treasury.as_str()),
            ("perks", perks.as_str()),
        ];
        let lang = seat.call.lang;
        let sites = village.sites.iter().map(|site| {
            let building = site.building;
            let name = building.name(lang);
            (
                format!("{} {name} ({}/{TIERS})", building.emoji, site.level),
                told(seat, site).shortened(LONGEST_FIELD),
                true,
            )
        });
        let choices: Vec<Choice> = village
            .sites
            .iter()
            .filter_map(|site| choice(seat, site))
            .collect();
        // Only the leader builds: the others would choose for nothing.
        let is_leader = guild.owner_id == seat.user_id();
        let note = if !is_leader {
            Some("rpg_village_leader_only")
        } else if choices.is_empty() {
            Some("rpg_village_nothing_buildable")
        } else {
            None
        };
        let name = guild.name.shortened(LONGEST_NAME);
        let embed = Embed {
            title: format!("{} {title} — {name}", guild.emoji),
            description: Some(seat.said_with("rpg_village_desc", &values)),
            color: colors::TEAM,
            fields: sites.collect(),
            footer: note.map(|note| seat.said(note)),
            ..Embed::default()
        };
        let menu = note.is_none().then(|| {
            let id = Rpg::id(seat, "villagebuild", &[]);
            let asked = Asked::one(id, seat.said("rpg_village_select_placeholder"));
            Component::menu(Menu::of_choices(asked, choices))
        });
        let back = ("rpgGuild", "rpg_hub_btn_guild");
        let buttons = Component::buttons(vec![
            seat.section_button(Style::Secondary, back, GUILD),
            Rpg::home_button(seat),
        ]);
        let rows = menu.into_iter().chain([buttons]);
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

/// What a building gives today, and what its next level asks.
fn told(seat: &Seat<'_>, site: &Site) -> String {
    let (lang, building) = (seat.call.lang, site.building);
    let today = if site.level > 0 {
        format!("✅ {}", building.effect(lang, site.level))
    } else {
        format!("*{}*", seat.said("rpg_village_not_built"))
    };
    let Some(next) = &site.next else {
        return format!("{today}\n🏆 {}", seat.said("rpg_village_maxed"));
    };
    let level = site.level + 1;
    let (number, cost) = (level.to_string(), next.tier.cost.to_string());
    let effect = building.effect(lang, level);
    let values = [
        ("level", number.as_str()),
        ("effect", effect.as_str()),
        ("cost", cost.as_str()),
    ];
    let upgrade = seat.said_with("rpg_village_next_tier", &values);
    let state = match next.blocked {
        Some(Blocked::GuildLevel) => {
            let level = next.tier.guild_level.to_string();
            let asked = seat.said_with("rpg_village_need_guild_level", &[("level", &level)]);
            format!("🔒 {asked}")
        }
        Some(Blocked::Treasury) => {
            let asked = seat.said_with("rpg_village_need_treasury", &[("cost", &cost)]);
            format!("💰 {asked}")
        }
        None => format!("🟢 {}", seat.said("rpg_village_ready")),
    };
    format!("{today}\n{upgrade}\n{state}")
}

/// `None` for what can't be built now.
fn choice(seat: &Seat<'_>, site: &Site) -> Option<Choice> {
    let next = site.next.as_ref().filter(|next| next.blocked.is_none())?;
    let (lang, building) = (seat.call.lang, site.building);
    let level = site.level + 1;
    let effect = building.effect(lang, level);
    Some(Choice {
        label: format!("{} → {level}", building.name(lang)).shortened(LONGEST_LABEL),
        value: building.id.to_string(),
        description: format!("{} 🪙 — {effect}", next.tier.cost).as_description(),
        emoji: building.emoji.as_emoji(),
        is_chosen: false,
    })
}
