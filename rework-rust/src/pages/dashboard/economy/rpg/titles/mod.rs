//! The titles the players wear, what each one adds, and who has it.
mod form;

use std::collections::{HashMap, HashSet};

use runique::prelude::*;

use super::Known;
use dashboard_frame::visit::member_visit::Visit;
use form::Form;
use guild_economy::people::{players, titles};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

/// `/economy/titles`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    titles: Vec<Title>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Title {
    pub id: String,
    pub name: String,
    #[serde(default)]
    description: String,
    pub color: String,
    attack_bonus: i64,
    defense_bonus: i64,
    speed_bonus: i64,
    health_bonus: i64,
    crit_bonus: i64,
    #[serde(default)]
    owners: Vec<Owner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owner {
    user_id: String,
    display_name: String,
}

/// `/economy/players`, as the bot answers it.
#[derive(Deserialize)]
struct Players {
    players: Vec<Player>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    user_id: String,
    username: String,
    display_name: Option<String>,
}

#[derive(Serialize)]
pub struct TitlesTab<'a> {
    titles: Vec<Card<'a>>,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Card<'a> {
    id: &'a str,
    name: &'a str,
    color: &'a str,
    description: &'a str,
    bonuses: Vec<String>,
    owned_by: String,
    owners: Vec<Holder<'a>>,
    /// Empty when everyone has it.
    players: Vec<Offered<'a>>,
    /// Where a player is given it.
    grants: String,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Holder<'a> {
    name: &'a str,
    revokes: String,
    question: String,
}

/// A player who doesn't have it.
#[derive(Serialize)]
struct Offered<'a> {
    id: &'a str,
    name: &'a str,
}

/// The titles of the server, for what gives one; empty when the bot doesn't
/// answer.
pub async fn saved_titles(visit: &Visit) -> Vec<Title> {
    let answer = read_answer::<Answer>(titles::read(visit.engine(), visit.member.clone())).await;
    answer.map(|answer| answer.titles).unwrap_or_default()
}

pub type TitlesById<'a> = HashMap<&'a str, &'a Title>;

pub fn by_id(titles: &[Title]) -> TitlesById<'_> {
    let titles = titles.iter();
    titles.map(|title| (title.id.as_str(), title)).collect()
}

/// Those a form offers.
pub fn choices(titles: &[Title]) -> Vec<Choice> {
    titles
        .iter()
        .map(|title| Choice {
            id: title.id.clone(),
            name: title.name.clone(),
        })
        .collect()
}

/// What to say when none is picked, or when there is none.
pub fn none_picked(titles: &[Title]) -> String {
    text(if titles.is_empty() {
        "eco_bestiary_title_empty"
    } else {
        "eco_bestiary_title_none"
    })
}

/// What this tab reads.
pub struct Read {
    titles: Vec<Title>,
    players: Vec<Player>,
}

impl Read {
    pub async fn of(visit: &Visit) -> Option<Self> {
        let (answer, players) = tokio::join!(
            read_answer::<Answer>(titles::read(visit.engine(), visit.member.clone())),
            read_answer::<Players>(players::read(visit.engine(), visit.member.clone())),
        );
        Some(Self {
            titles: answer?.titles,
            players: players.map(|answer| answer.players).unwrap_or_default(),
        })
    }
}

impl<'a> TitlesTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let titles = &read.titles;
        let players = if known.may_manage {
            read.players.as_slice()
        } else {
            &[]
        };
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| titles.iter().find(|title| title.id == id));
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Self {
            form: is_written.then(|| Form::of(edited, known)),
            titles: titles
                .iter()
                .map(|title| Card::of(title, players, known))
                .collect(),
        }
    }
}

impl<'a> Card<'a> {
    fn of(title: &'a Title, players: &'a [Player], known: &Known) -> Self {
        let address = format!("{}/titles/{}", known.home, title.id);
        let owners = title.owners.iter().map(|owner| owner.user_id.as_str());
        let owners: HashSet<_> = owners.collect();
        Self {
            id: &title.id,
            name: &title.name,
            color: &title.color,
            description: &title.description,
            bonuses: bonuses(title),
            owned_by: text_with(
                "eco_title_owners",
                &[("count", &title.owners.len().to_string())],
            ),
            owners: title
                .owners
                .iter()
                .map(|owner| Holder {
                    name: &owner.display_name,
                    revokes: format!("{address}/owners/{}/revoke", owner.user_id),
                    question: text_with(
                        "eco_title_revoke_confirm",
                        &[("name", &title.name), ("player", &owner.display_name)],
                    ),
                })
                .collect(),
            players: players
                .iter()
                .filter(|player| !owners.contains(player.user_id.as_str()))
                .map(|player| Offered {
                    id: &player.user_id,
                    name: player.display_name.as_ref().unwrap_or(&player.username),
                })
                .collect(),
            grants: format!("{address}/owners"),
            edit: format!("{}?edit={}", known.address, title.id),
            delete: format!("{address}/delete"),
            question: text_with("eco_title_delete_confirm", &[("name", &title.name)]),
        }
    }
}

/// `Force (ATK) +5`…, those it has.
fn bonuses(title: &Title) -> Vec<String> {
    [
        ("eco_atk", title.attack_bonus, ""),
        ("eco_def", title.defense_bonus, ""),
        ("eco_spd", title.speed_bonus, ""),
        ("eco_bestiary_health", title.health_bonus, ""),
        ("eco_title_crit", title.crit_bonus, " %"),
    ]
    .into_iter()
    .filter(|(_, value, _)| *value != 0)
    .map(|(name, value, unit)| format!("{} +{}{unit}", text(name), number(value)))
    .collect()
}
