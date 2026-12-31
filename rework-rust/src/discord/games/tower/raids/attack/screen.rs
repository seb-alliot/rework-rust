//! The raid on the screen of a player: the announcement may be far, or gone
//! (`buildRaidView` of `rpgPanelService.ts`).
use runique::prelude::*;

use super::{
    ATTACK,
    teams::{Progressing, field_of},
};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{Panel, Rpg, Screen, Seat, View, icons::colors};
use discord_shared::screens::embeds;
use guild_economy::raids::{
    assaults::{Engaged, RaidNow, Raiding},
    raid_start::raid_embed,
};
use guild_progression::{characters::GUILDS, refusals::Stopped};

/// The name of the screen in `rpg:nav:<member>:<screen>`.
pub const RAID: &str = "raid";

pub struct RaidScreen;

impl Screen for RaidScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let title = seat.said("rpg_raid_panel_title");
        let (embed, may_strike) = match seat.raid().await? {
            RaidNow::Off => {
                let told = seat.said("rpg_raid_panel_disabled");
                (embeds::failure(seat.call.lang, &title, told).await, false)
            }
            RaidNow::Waiting(next) => {
                let told = match next {
                    Some(opens_at) => {
                        let when = format!("<t:{}:R>", opens_at.and_utc().timestamp());
                        seat.said_with("rpg_raid_panel_next", &[("when", &when)])
                    }
                    None => seat.said("rpg_raid_panel_none"),
                };
                let embed = Embed {
                    title,
                    description: Some(told),
                    color: colors::COMBAT,
                    ..Embed::default()
                };
                (embed, false)
            }
            RaidNow::Open(engaged) => {
                let lang = seat.call.lang;
                let teams = field_of(&engaged.teams, lang);
                let mut embed = raid_embed(&engaged.raid, teams, &lang);
                let you = seat.said("rpg_raid_panel_field_you");
                embed.fields.push((you, standing(seat, &engaged), false));
                (embed, engaged.may_strike())
            }
        };
        let row = row(seat, may_strike, Rpg::home_button(seat));
        Ok(View::of_embeds(vec![embed]).with_rows([row]))
    }
}

/// Where the player stands: all that the announcement can't say.
fn standing(seat: &Seat<'_>, engaged: &Engaged) -> String {
    let Some((_, name)) = &engaged.own else {
        return seat.said(if engaged.raid.team_mode == GUILDS {
            "rpg_raid_panel_no_guild"
        } else {
            "rpg_raid_panel_no_clan"
        });
    };
    let left = engaged.assaults_left.to_string();
    let told = [("team", name.as_str()), ("left", left.as_str())];
    match engaged.own_team() {
        Some(team) if team.remaining_health <= 0 => {
            seat.said_with("rpg_raid_panel_defeated", &told)
        }
        _ if engaged.assaults_left == 0 => seat.said_with("rpg_raid_panel_spent", &told),
        None => seat.said_with("rpg_raid_panel_untouched", &told),
        Some(team) => {
            let progress = team.progress(seat.call.lang);
            seat.said_with("rpg_raid_panel_engaged", &progress.with(&told))
        }
    }
}

/// What strikes when they may, then the way back.
pub(super) fn row(seat: &Seat<'_>, may_strike: bool, back: Button) -> Component {
    let looks = ("rpgFight", "rpg_raid_button_attack");
    let strike = may_strike.then(|| Rpg::button(seat, Style::Danger, looks, ATTACK, &[]));
    Component::buttons(strike.into_iter().chain([back]).collect())
}

/// Back to the raid, from the report of an assault.
pub(super) fn to_raid(seat: &Seat<'_>) -> Button {
    let looks = ("rpgBack", Rpg::HOME_LABEL);
    Rpg::button(seat, Style::Secondary, looks, "nav", &[RAID])
}
