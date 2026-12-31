//! The guild of the player, or how to find one.
use super::{DIRECTORY, VILLAGE, WAR, texts::GuildTexts};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{Panel, Rpg, Screen, Seat, View, icons::colors};
use discord_shared::screens::embeds;
use entities_games::rpg_guild::Model as Guild;
use guild_adventures::guilds::{
    directory::own,
    war::{self, Between, Scope, War},
};
use guild_progression::{players::Playing, refusals::Stopped};

const WARNING: u32 = 0xfee75c;

const DIRECTORY_LOOKS: (&str, &str) = ("rpgClan", "rpg_guilds_btn_directory");

pub struct GuildScreen;

fn war_button(seat: &Seat<'_>) -> Button {
    seat.section_button(Style::Primary, ("rpgWar", "rpg_war_btn_open"), WAR)
}

impl Screen for GuildScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        if !seat.settings().guilds_enabled {
            let title = seat.said("rpg_guild_disabled_title");
            let why = seat.said("rpg_guild_disabled_desc");
            let embed = embeds::failure(seat.call.lang, &title, why).await;
            // The war of the clans needs no guild.
            let row = Component::buttons(vec![war_button(seat), Rpg::home_button(seat)]);
            return Ok(View::of_embeds(vec![embed]).with_rows([row]));
        }
        match own(seat).await? {
            Some((guild, members)) => shown(seat, &guild, &members).await,
            None => without_guild(seat).await,
        }
    }
}

async fn without_guild(seat: &Seat<'_>) -> Result<View, Stopped> {
    // Their clan may get what they gain all the same.
    let team = war::team_of(seat).await?;
    let team = team.map_or_else(
        || seat.said("rpg_guild_war_none"),
        |team| seat.said_with("rpg_guild_war_team", &[("team", &team.name)]),
    );
    let embed = Embed {
        title: seat.said("rpg_guild_no_guild_title"),
        description: Some(seat.said("rpg_guild_no_guild_desc")),
        color: colors::TEAM,
        fields: vec![(seat.said("rpg_guild_field_war"), team, false)],
        ..Embed::default()
    };
    let found = ("rpgGuild", "rpg_hub_guild_btn_create");
    let join = ("rpgClan", "rpg_hub_guild_btn_join");
    let row = Component::buttons(vec![
        Rpg::button(seat, Style::Success, found, "guildcreateopen", &[]),
        seat.section_button(Style::Primary, DIRECTORY_LOOKS, DIRECTORY),
        Rpg::button(seat, Style::Secondary, join, "guildjoinopen", &[]),
        war_button(seat),
        Rpg::home_button(seat),
    ]);
    Ok(View::of_embeds(vec![embed]).with_rows([row]))
}

async fn shown(seat: &Seat<'_>, guild: &Guild, members: &[(String, i32)]) -> Result<View, Stopped> {
    let members: Vec<String> = members
        .iter()
        .map(|(user_id, level)| format!("<@{user_id}> (Niveau {level})"))
        .collect();
    let members = seat.members(&members);
    let place = place_at_war(seat).await?;
    let values = [
        ("emoji", guild.emoji.as_str()),
        ("name", guild.name.as_str()),
    ];
    let embed = Embed {
        title: seat.said_with("rpg_guild_title", &values),
        description: Some(seat.description_of(guild)),
        color: colors::TEAM,
        fields: vec![
            seat.level_field(guild),
            seat.treasury_field(guild),
            seat.xp_field(guild),
            seat.field("rpgWar", "rpg_guild_field_war", place, false),
            seat.field("rpgClan", "rpg_guild_field_members", members, false),
        ],
        ..Embed::default()
    };

    let give = ("coins", "rpg_hub_guild_btn_deposit");
    let mut first = vec![Rpg::button(
        seat,
        Style::Success,
        give,
        "guilddepositopen",
        &[],
    )];
    if seat.settings().village_enabled {
        let id = Rpg::id(seat, "nav", &[VILLAGE]);
        let village = Button::new(Style::Primary, id, seat.said("rpg_hub_btn_village"));
        first.push(village.with_emoji("🏘️"));
    }
    first.push(war_button(seat));
    first.push(seat.section_button(Style::Secondary, DIRECTORY_LOOKS, DIRECTORY));
    first.push(Rpg::home_button(seat));

    let mut second = Vec::with_capacity(2);
    if guild.owner_id == seat.user_id() {
        let edit = ("settings", "rpg_guild_edit_btn");
        second.push(Rpg::button(
            seat,
            Style::Primary,
            edit,
            "guildeditopen",
            &[],
        ));
    }
    let leave = ("rpgTravel", "rpg_hub_guild_btn_leave");
    second.push(Rpg::button(
        seat,
        Style::Danger,
        leave,
        "guildleaveask",
        &[],
    ));
    let rows = [Component::buttons(first), Component::buttons(second)];
    Ok(View::of_embeds(vec![embed]).with_rows(rows))
}

/// Where the team of the player stands, in a line.
async fn place_at_war(seat: &Seat<'_>) -> Result<String, Stopped> {
    let front = match war::read(seat, Scope::Season).await? {
        War::Open(front) => front,
        War::Closed(_) => return Ok(seat.said("rpg_guild_war_off")),
    };
    let Some(team) = front.own else {
        return Ok(seat.said("rpg_guild_war_none"));
    };
    let (rank, points) = (team.rank.to_string(), team.points.to_string());
    let mut values = vec![("team", team.name.as_str()), ("rank", rank.as_str())];
    // Between guilds, the score is the level already shown above.
    let text = match front.between {
        Between::Guilds => "rpg_guild_war_rank",
        Between::Clans { .. } => {
            values.push(("points", points.as_str()));
            "rpg_guild_war_standing"
        }
    };
    Ok(seat.said_with(text, &values))
}

/// Asks before leaving: the last one out dissolves the guild.
pub(super) struct LeavingScreen;

impl Screen for LeavingScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let embed = Embed {
            title: seat.said("rpg_hub_guild_leave_confirm_title"),
            description: Some(seat.said("rpg_hub_guild_leave_confirm_desc")),
            color: WARNING,
            ..Embed::default()
        };
        let button = |style: Style, action: &str, label: &str| {
            Button::new(style, Rpg::id(seat, action, &[]), seat.said(label))
        };
        let row = Component::buttons(vec![
            button(
                Style::Danger,
                "guildleaveyes",
                "rpg_hub_guild_leave_confirm_yes",
            ),
            button(
                Style::Secondary,
                "guildleaveno",
                "rpg_hub_guild_leave_confirm_no",
            ),
        ]);
        Ok(View::of_embeds(vec![embed]).with_rows([row]))
    }
}
