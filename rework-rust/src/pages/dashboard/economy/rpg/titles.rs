//! The titles the players wear, what each one adds, and who has it.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::Known;
use crate::guild::economy::players;
use crate::guild::economy::titles;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    member_visit::Visit,
    translated_texts::{number, text, text_with},
};

const USUAL_COLOR: &str = "#fbbf24";

/// The bot's own limits.
const MOST_STATS: i64 = 1000;
const MOST_HEALTH: i64 = 10_000;
const MOST_CRITICAL: i64 = 25;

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
pub struct TitlesTab {
    titles: Vec<Card>,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Card {
    id: String,
    name: String,
    color: String,
    description: String,
    bonuses: Vec<String>,
    owned_by: String,
    owners: Vec<Holder>,
    /// Empty when everyone has it.
    players: Vec<Choice>,
    /// Where a player is given it.
    grants: String,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Holder {
    name: String,
    revokes: String,
    question: String,
}

#[derive(Serialize)]
struct Form {
    title: String,
    saves: String,
    kept: String,
    name: String,
    /// `{count} / 24…`: the page's script counts.
    name_hint: String,
    color: String,
    description: String,
    bonuses: Vec<Bonus>,
}

#[derive(Serialize)]
struct Bonus {
    name: &'static str,
    label: String,
    value: i64,
    max: i64,
}

/// The titles of the server, for what gives one; empty when the bot doesn't
/// answer.
pub async fn saved(visit: &Visit) -> Vec<Title> {
    let answer = read_answer::<Answer>(titles::read(visit.engine(), visit.member.clone())).await;
    answer.map(|answer| answer.titles).unwrap_or_default()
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

impl TitlesTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let players = async {
            if !known.may_manage {
                return None;
            }
            read_answer::<Players>(players::read(
                known.visit.engine(),
                known.visit.member.clone(),
            ))
            .await
        };
        let (answer, players) = tokio::join!(
            read_answer::<Answer>(titles::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            players
        );
        let titles = answer?.titles;
        let players = players.map(|answer| answer.players).unwrap_or_default();
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| titles.iter().find(|title| title.id == id));
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Some(Self {
            form: is_written.then(|| Form::of(edited, known)),
            titles: titles
                .iter()
                .map(|title| Card::of(title, &players, known))
                .collect(),
        })
    }
}

impl Card {
    fn of(title: &Title, players: &[Player], known: &Known) -> Self {
        let address = format!("{}/titles/{}", known.home, title.id);
        let has_it = |player: &&Player| {
            title
                .owners
                .iter()
                .any(|owner| owner.user_id == player.user_id)
        };
        Self {
            id: title.id.clone(),
            name: title.name.clone(),
            color: title.color.clone(),
            description: title.description.clone(),
            bonuses: bonuses(title),
            owned_by: text_with(
                "eco_title_owners",
                &[("count", &title.owners.len().to_string())],
            ),
            owners: title
                .owners
                .iter()
                .map(|owner| Holder {
                    name: owner.display_name.clone(),
                    revokes: format!("{address}/owners/{}/revoke", owner.user_id),
                    question: text_with(
                        "eco_title_revoke_confirm",
                        &[("name", &title.name), ("player", &owner.display_name)],
                    ),
                })
                .collect(),
            players: players
                .iter()
                .filter(|player| !has_it(player))
                .map(|player| Choice {
                    id: player.user_id.clone(),
                    name: player
                        .display_name
                        .as_ref()
                        .unwrap_or(&player.username)
                        .clone(),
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

impl Form {
    fn of(edited: Option<&Title>, known: &Known) -> Self {
        let bonus = |name, label, read: fn(&Title) -> i64, max| Bonus {
            name,
            label: text(label),
            value: edited.map_or(0, read),
            max,
        };
        let mut critical = bonus(
            "critBonus",
            "eco_title_crit",
            |title| title.crit_bonus,
            MOST_CRITICAL,
        );
        critical.label.push_str(" (%)");
        Self {
            title: text(if edited.is_some() {
                "eco_title_modal_edit"
            } else {
                "eco_title_modal_create"
            }),
            saves: format!("{}/titles/save", known.home),
            kept: edited
                .map_or_else(|| json!({}), |title| json!({ "id": title.id }))
                .to_string(),
            name: edited.map(|title| title.name.clone()).unwrap_or_default(),
            name_hint: text("eco_title_name_hint"),
            color: edited.map_or_else(|| USUAL_COLOR.to_owned(), |title| title.color.clone()),
            description: edited
                .map(|title| title.description.clone())
                .unwrap_or_default(),
            bonuses: vec![
                bonus("attackBonus", "eco_atk", |t| t.attack_bonus, MOST_STATS),
                bonus("defenseBonus", "eco_def", |t| t.defense_bonus, MOST_STATS),
                bonus("speedBonus", "eco_spd", |t| t.speed_bonus, MOST_STATS),
                bonus(
                    "healthBonus",
                    "eco_bestiary_health",
                    |t| t.health_bonus,
                    MOST_HEALTH,
                ),
                critical,
            ],
        }
    }
}
