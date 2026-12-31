//! The war of the teams: what the game brings to each, which was only shown elsewhere.
use super::{GUILD, WAR, texts::GuildTexts};
use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use discord_shared::screens::embeds;
use guild_adventures::guilds::war::{self, Between, Closed, Front, OwnTeam, Scope, Standing, War};
use guild_progression::refusals::Stopped;

const LONGEST_NAME: usize = 60;
const SEASON: &str = "season";
const WEEK: &str = "week";

#[derive(Clone, Copy, Debug, Default)]
pub struct WarScreen {
    scope: Scope,
}

impl WarScreen {
    /// What a button or the menu asks: the season unless it is the week.
    pub fn of(scope: Option<&str>) -> Self {
        let scope = if scope == Some(WEEK) {
            Scope::Week
        } else {
            Scope::Season
        };
        Self { scope }
    }

    /// Its name in the buttons, and the key of its text.
    const fn names(self) -> (&'static str, &'static str) {
        match self.scope {
            Scope::Season => (SEASON, "rpg_war_scope_season"),
            Scope::Week => (WEEK, "rpg_war_scope_week"),
        }
    }
}

impl Screen for WarScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let title = seat.said("rpg_war_title");
        let front = match war::read(seat, self.scope).await? {
            War::Open(front) => front,
            War::Closed(why) => {
                let why = seat.said(match why {
                    Closed::Clans => "rpg_war_closed_clans",
                    Closed::Bridge => "rpg_war_closed_bridge",
                    Closed::Guilds => "rpg_war_closed_guilds",
                });
                let embed = embeds::failure(seat.call.lang, &title, why).await;
                return Ok(Rpg::alone(seat, embed));
            }
        };
        let (name, label) = self.names();
        let description = match front.between {
            Between::Guilds => seat.said("rpg_war_desc_guild"),
            Between::Clans { season } => {
                let (season, scope) = (season.to_string(), seat.said(label));
                let values = [("season", season.as_str()), ("scope", scope.as_str())];
                seat.said_with("rpg_war_desc_clan", &values)
            }
        };
        let embed = Embed {
            title: format!("{} {title}", seat.emojis.icon("rpgWar")),
            description: Some(description),
            color: colors::TEAM,
            fields: fields(seat, &front),
            ..Embed::default()
        };

        // The guilds have no dated points: another period would change nothing.
        let is_dated = front.between != Between::Guilds;
        let menu = is_dated.then(|| self.scope_menu(seat));
        let refresh = ("rpgRefresh", "rpg_war_btn_refresh");
        let back = ("rpgGuild", "rpg_hub_btn_guild");
        let buttons = Component::buttons(vec![
            Rpg::button(seat, Style::Secondary, refresh, "nav", &[WAR, name]),
            seat.section_button(Style::Primary, back, GUILD),
            Rpg::home_button(seat),
        ]);
        let rows = menu.into_iter().chain([buttons]);
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

impl WarScreen {
    fn scope_menu(self, seat: &Seat<'_>) -> Component {
        let choices = [(Scope::Season, "trophy"), (Scope::Week, "calendar")];
        let choices = choices.into_iter().map(|(scope, icon)| {
            let (name, label) = Self { scope }.names();
            Choice {
                label: seat.said(label),
                value: name.to_string(),
                description: None,
                emoji: seat.emojis.icon(icon).as_emoji(),
                is_chosen: scope == self.scope,
            }
        });
        let id = Rpg::id(seat, "warscope", &[]);
        let asked = Asked::one(id, seat.said("rpg_war_scope_placeholder"));
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }
}

fn fields(seat: &Seat<'_>, front: &Front) -> Vec<(String, String, bool)> {
    let own_key = front.own.as_ref().map(|own| own.key.as_str());
    let standings = front.standings.iter().zip(1..).map(|(team, rank)| {
        let is_own = own_key == Some(team.key.as_str());
        line(seat, team, rank, is_own, front.between)
    });
    let standings: Vec<String> = standings.collect();
    let standings = if standings.is_empty() {
        seat.said("rpg_war_empty")
    } else {
        standings.join("\n")
    };
    let mut fields = vec![(seat.said("rpg_war_field_standings"), standings, false)];
    let you = seat.said("rpg_war_field_you");
    let Some(own) = &front.own else {
        fields.push((you, seat.said("rpg_war_no_team"), false));
        return fields;
    };
    fields.push((you, place(seat, own, front.between), false));
    let best = own
        .best
        .iter()
        .zip(1_i32..)
        .map(|((user_id, points), rank)| {
            let (rank, points) = (rank.to_string(), points.to_string());
            let values = [
                ("rank", rank.as_str()),
                ("id", user_id.as_str()),
                ("points", points.as_str()),
            ];
            seat.said_with("rpg_war_top_line", &values)
        });
    let best: Vec<String> = best.collect();
    if !best.is_empty() {
        fields.push((seat.said("rpg_war_field_top"), best.join("\n"), false));
    }
    fields
}

fn line(seat: &Seat<'_>, team: &Standing, rank: i32, is_own: bool, between: Between) -> String {
    let medal = match rank {
        1..=3 => seat.emojis.icon(&format!("rank{rank}")),
        _ => format!("**#{rank}**"),
    };
    let name = team.name.shortened(LONGEST_NAME);
    let name = if is_own { format!("__{name}__") } else { name };
    let members = team.members.to_string();
    let (text, counted, amount) = match between {
        Between::Guilds => ("rpg_war_line_guild", "level", team.level.to_string()),
        Between::Clans { .. } => ("rpg_war_line_clan", "points", team.points.to_string()),
    };
    let values = [(counted, amount.as_str()), ("members", members.as_str())];
    format!("{medal} {name} - {}", seat.said_with(text, &values))
}

/// Where the team of the player is, and how far from the first one.
fn place(seat: &Seat<'_>, own: &OwnTeam, between: Between) -> String {
    let team = own.name.shortened(LONGEST_NAME);
    let (rank, points) = (own.rank.to_string(), own.points.to_string());
    let (text, counted) = match between {
        Between::Guilds => ("rpg_war_you_line_guild", "level"),
        Between::Clans { .. } => ("rpg_war_you_line", "points"),
    };
    let values = [
        ("team", team.as_str()),
        ("rank", rank.as_str()),
        (counted, points.as_str()),
    ];
    let told = seat.said_with(text, &values);
    if between == Between::Guilds {
        return told;
    }
    let gap = if own.gap > 0 {
        seat.said_with("rpg_war_gap", &[("points", &own.gap.to_string())])
    } else {
        seat.said("rpg_war_leading")
    };
    format!("{told}\n{gap}")
}
