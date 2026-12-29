//! The message of a tournament before it starts, with what members sign up with, and once
//! it is called off.
// Bot: tournamentMessage.ts.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{
    public_page,
    texts::{format_of, listed, say, vote_length},
};
use crate::{
    board::phases,
    held::REGISTRATION,
    loading::{Entered, load},
    whole::teams,
};
use base_discord::requests::messages::{
    Message,
    action_card::{ActionCard, MenuAction, MenuGroup},
    components::{Button, Style},
};
use entities_community_life::{tournament::Model, tournament_waiter as waiter};
use guild_core::language::spoken_on;

const OPEN: u32 = 0x58_65_F2;
const CALLED_OFF: u32 = 0x2B_2D_31;
const MOST_NAMES: usize = 30;
const MOST_WAITERS: usize = 15;

/// Who signed up, and what is shown of them.
struct Signed {
    names: Vec<String>,
    waiters: Vec<String>,
}

/// A member shows by their mention, a team by its name and its size.
fn shown_name(entrant: &Entered, players: Option<usize>, team_size: i32, lang: &Lang) -> String {
    let name = match &entrant.user_id {
        _ if team_size > 1 => format!("{} ({}/{team_size})", entrant.name, players.unwrap_or(0)),
        Some(user_id) => format!("<@{user_id}>"),
        None => entrant.name.clone(),
    };
    if entrant.withdrawn_at.is_some() {
        say(lang, "embed_withdrawn", &[("name", &name)])
    } else {
        name
    }
}

async fn signed(db: &ADb, tournament: &Model, lang: &Lang) -> Result<Signed, DbErr> {
    let id = tournament.id.as_str();
    let asked = [tournament];
    let waiters = search!(waiter::Entity => TournamentId eq id, asc CreatedAt, asc Id).all(db);
    let (mut loaded, teams, waiters) = tokio::try_join!(load(db, &asked), teams(db, id), waiters)?;
    let entrants = loaded.remove(id).map(|loaded| loaded.entrants);
    let names = entrants.iter().flatten().map(|entrant| {
        let players = teams.get(&entrant.id).map(|team| team.players.len());
        shown_name(entrant, players, tournament.team_size, lang)
    });
    let waiters = waiters.into_iter().map(|waiter| {
        if tournament.team_size > 1 {
            waiter.name
        } else {
            format!("<@{}>", waiter.user_id)
        }
    });
    Ok(Signed {
        names: names.collect(),
        waiters: waiters.collect(),
    })
}

/// The buttons, then what else members can do, in the menu beside them. Before the start
/// the board is still empty: its link is in the menu.
fn actions(
    tournament: &Model,
    guild_id: &str,
    signed: usize,
    lang: &Lang,
) -> (Vec<Button>, Vec<MenuGroup>) {
    let page = public_page(guild_id, &tournament.id);
    let bracket = say(lang, "button_bracket", &[]);
    if tournament.status != REGISTRATION {
        return (vec![Button::link(page, bracket)], Vec::new());
    }
    let id = |action: &str| format!("tourney:{action}:{}", tournament.id);
    let button = |style, action: &str, label: &str| {
        let label = say(lang, label, &[]);
        Button::new(style, id(action), label)
    };
    let mut buttons = Vec::new();
    let mut others = Vec::new();
    if tournament.team_size > 1 {
        buttons.push(button(Style::Success, "teamnew", "button_team_new"));
        buttons.push(button(Style::Primary, "teamjoin", "button_team_join"));
        let mine = say(lang, "button_team_mine", &[]);
        others.push(MenuAction::new(id("teammine"), mine));
    } else {
        let places = usize::try_from(tournament.max_entrants).unwrap_or(0);
        let is_full = places > 0 && signed >= places;
        let label = if is_full {
            "button_wait"
        } else {
            "button_join"
        };
        buttons.push(button(Style::Success, "join", label));
    }
    let leave = say(lang, "button_leave", &[]);
    others.push(MenuAction::new(id("leave"), leave));
    others.push(MenuAction::link(page, bracket));
    let members = MenuGroup::new(lang.get("bot.action_menu_member"), others);
    (buttons, vec![members])
}

/// A part of the message, under its name.
fn block(name: &str, said: &str) -> String {
    format!("**{name}**\n{said}")
}

fn body(tournament: &Model, signed: &Signed, lang: &Lang) -> Vec<String> {
    let entered = signed.names.len();
    let count = if tournament.max_entrants > 0 {
        format!("{entered} / {}", tournament.max_entrants)
    } else {
        entered.to_string()
    };
    let who = if tournament.team_size > 1 {
        let size = tournament.team_size.to_string();
        say(lang, "embed_teams", &[("count", &count), ("size", &size)])
    } else {
        say(lang, "embed_entrants", &[("count", &count)])
    };
    let names = if entered == 0 {
        say(lang, "embed_no_entrant", &[])
    } else {
        listed(&signed.names, MOST_NAMES, lang)
    };
    let phases = phases::read(&tournament.phases);
    let format = format_of(&phases, entered, lang);
    let mut body = vec![
        tournament.description.clone(),
        block(&say(lang, "embed_format", &[]), &format),
        block(&who, &names),
    ];
    if tournament.vote_minutes > 0 {
        let lasts = vote_length(tournament.vote_minutes, lang);
        let votes = say(lang, "embed_votes_value", &[("duration", &lasts)]);
        body.push(block(&say(lang, "embed_votes", &[]), &votes));
    }
    if tournament.status != REGISTRATION {
        return body;
    }
    if !signed.waiters.is_empty() {
        let count = signed.waiters.len().to_string();
        let title = say(lang, "embed_waiters", &[("count", &count)]);
        body.push(block(&title, &listed(&signed.waiters, MOST_WAITERS, lang)));
    }
    let roles = tournament.required_role_ids.as_deref().unwrap_or_default();
    if !roles.is_empty() {
        let roles: Vec<String> = roles.iter().map(|id| format!("<@&{id}>")).collect();
        body.push(block(&say(lang, "embed_roles", &[]), &roles.join(" ")));
    }
    body
}

/// The message of `tournament`, which hasn't started.
pub async fn written(db: &ADb, guild_id: &str, tournament: &Model) -> Result<Message, DbErr> {
    let lang = spoken_on(db, guild_id).await;
    let signed = signed(db, tournament, &lang).await?;
    let (buttons, menu) = actions(tournament, guild_id, signed.names.len(), &lang);
    let (color, status) = if tournament.status == REGISTRATION {
        (OPEN, "status_registration")
    } else {
        (CALLED_OFF, "status_cancelled")
    };
    Ok(Message::from(ActionCard {
        color,
        title: tournament.title.clone(),
        body: body(tournament, &signed, &lang),
        facts: vec![say(&lang, status, &[])],
        buttons,
        menu,
        ..ActionCard::default()
    }))
}
