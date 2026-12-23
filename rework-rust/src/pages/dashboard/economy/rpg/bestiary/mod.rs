//! The bosses and the monsters the players fight. A server changes those every
//! server has by making its own version of them.
mod card;
mod form;

use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use self::{card::Card, form::Form};
use super::{
    Known,
    titles::{self, Title},
};
use crate::guild::economy::bestiary;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    economy::difficulties::{Difficulties, Effect, Level, Scale, level},
    shared::translated_texts::{number, text, text_with},
};

/// How much of a level the weakest creatures get, in percent, and the level from
/// which they get it all (`rpgDifficultyPolicy.ts`).
const LEAST_WEIGHT: i64 = 45;
const FULL_WEIGHT_AT: i64 = 20;

const SHIPPED: &str = "GLOBAL";

/// `/economy/monsters`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    monsters: Vec<Monster>,
    battle_stats_days: i64,
    samples: ByKind<Fights>,
    recommendations: ByKind<Option<String>>,
}

#[derive(Deserialize)]
struct ByKind<T> {
    boss: T,
    monster: T,
}

#[derive(Deserialize)]
struct Fights {
    battles: i64,
    wins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monster {
    id: String,
    name: String,
    description: String,
    emoji: String,
    level: i64,
    health: i64,
    attack: i64,
    defense: i64,
    speed: i64,
    xp_reward: i64,
    coin_reward: i64,
    is_boss: bool,
    boss_respawn_hours: Option<i64>,
    clan_points: i64,
    first_kill_coin_reward: i64,
    first_kill_xp_reward: i64,
    first_kill_item_name: Option<String>,
    first_kill_clan_points: i64,
    first_kill_role_id: Option<String>,
    first_kill_title_id: Option<String>,
    win_title_id: Option<String>,
    enabled: bool,
    scope: String,
    overrides_global: bool,
    #[serde(default)]
    drops: Vec<Loot>,
    battles: Fights,
    /// Whether its figures aren't those of the level anymore.
    off_difficulty: Option<bool>,
    first_kill: Option<FirstKill>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Loot {
    item_name: String,
    emoji: String,
    /// Out of 1.
    chance: f64,
    #[serde(default)]
    coin_bonus: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FirstKill {
    user_id: String,
    display_name: Option<String>,
    at: DateTime<Utc>,
}

impl Fights {
    /// In percent.
    fn win_rate(&self) -> Option<i64> {
        (self.battles > 0).then(|| (self.wins as f64 / self.battles as f64 * 100.0).round() as i64)
    }
}

impl Loot {
    /// In percent.
    fn chance(&self) -> i64 {
        (self.chance * 100.0).round() as i64
    }
}

impl Monster {
    fn is_shipped(&self) -> bool {
        self.scope == SHIPPED
    }

    fn has_first_kill_reward(&self) -> bool {
        self.first_kill_coin_reward > 0
            || self.first_kill_xp_reward > 0
            || self.first_kill_clan_points > 0
            || is_filled(&self.first_kill_item_name)
            || is_filled(&self.first_kill_role_id)
            || is_filled(&self.first_kill_title_id)
    }
}

fn is_filled(value: &Option<String>) -> bool {
    value.as_ref().is_some_and(|value| !value.is_empty())
}

impl FirstKill {
    fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.user_id)
    }
}

/// What is listed.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bosses,
    Monsters,
    All,
}

impl Kind {
    const ALL: [(&'static str, Self, &'static str); 3] = [
        ("boss", Self::Bosses, "eco_bestiary_filter_boss"),
        ("monster", Self::Monsters, "eco_bestiary_filter_monster"),
        ("all", Self::All, "eco_bestiary_filter_all"),
    ];

    fn asked(kind: Option<&str>) -> (&'static str, Self) {
        let (id, kind, _) = Self::ALL
            .into_iter()
            .find(|(id, ..)| Some(*id) == kind)
            .unwrap_or(Self::ALL[0]);
        (id, kind)
    }

    fn has(self, monster: &Monster) -> bool {
        match self {
            Self::All => true,
            Self::Bosses => monster.is_boss,
            Self::Monsters => !monster.is_boss,
        }
    }
}

#[derive(Serialize)]
pub struct BestiaryTab {
    /// Whether the clans take the points of the fights; `None` without clans.
    clan_bridge: Option<bool>,
    scales: Vec<ScaleOf>,
    scale_hint: String,
    filters: Vec<Filter>,
    /// The address with what is listed.
    address: String,
    monsters: Vec<Card>,
    new_boss: String,
    new_monster: String,
    exports: String,
    export_name: String,
    import: Import,
    form: Option<Form>,
}

#[derive(Serialize)]
struct ScaleOf {
    label: String,
    difficulty: Difficulties,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
}

/// For `js/pages/dashboard/economy/rpg.js`.
#[derive(Serialize)]
struct Import {
    writes: String,
    question: String,
}

impl BestiaryTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, titles) = tokio::join!(
            read_answer::<Answer>(bestiary::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            titles::saved(known.visit),
        );
        let answer = answer?;
        let (kind_id, kind) = Kind::asked(known.asked.kind.as_deref());
        let address = format!("{}?kind={kind_id}", known.address);
        let form = if known.may_manage {
            Form::asked(&answer.monsters, &titles, &address, known).await
        } else {
            None
        };
        let monsters_api = format!("{}/monsters", known.api);
        Some(Self {
            clan_bridge: known
                .config
                .clans_enabled
                .then_some(known.config.clan_points_from_rpg),
            scales: scales(&answer, known),
            scale_hint: format!(
                "{} {}",
                text_with(
                    "eco_difficulty_level_hint",
                    &[("floor", &LEAST_WEIGHT.to_string())],
                ),
                text("eco_difficulty_protected_hint"),
            ),
            filters: Kind::ALL
                .into_iter()
                .map(|(id, other, label)| Filter {
                    label: text(label),
                    href: format!("{}?kind={id}", known.address),
                    active: other == kind,
                })
                .collect(),
            monsters: answer
                .monsters
                .iter()
                .filter(|monster| kind.has(monster))
                .map(|monster| {
                    Card::of(monster, &titles, answer.battle_stats_days, &address, known)
                })
                .collect(),
            new_boss: format!("{address}&new=boss"),
            new_monster: format!("{address}&new=monster"),
            exports: format!("{monsters_api}/export"),
            export_name: format!("bestiaire-{}.json", Utc::now().format("%Y-%m-%d")),
            import: Import {
                writes: format!("POST {monsters_api}/import"),
                question: format!(
                    "{}\n\n{}",
                    text("eco_bestiary_import_confirm_title"),
                    text("eco_bestiary_import_confirm_desc"),
                ),
            },
            address,
            form,
        })
    }
}

fn title_name<'a>(id: &Option<String>, titles: &'a [Title]) -> Option<&'a str> {
    let id = id.as_ref()?;
    let title = titles.iter().find(|title| title.id == *id)?;
    Some(&title.name)
}

/// How hard the bosses and the monsters are, each on their own.
fn scales(answer: &Answer, known: &Known) -> Vec<ScaleOf> {
    let config = known.config;
    let days = answer.battle_stats_days;
    [
        (
            "boss",
            "eco_bestiary_filter_boss",
            &config.boss_difficulty,
            &answer.recommendations.boss,
            &answer.samples.boss,
        ),
        (
            "monster",
            "eco_bestiary_filter_monster",
            &config.monster_difficulty,
            &answer.recommendations.monster,
            &answer.samples.monster,
        ),
    ]
    .into_iter()
    .map(|(scope, label, saved, advised, fights)| {
        let label = text(label);
        let is_boss = scope == "boss";
        let scale = Scale {
            writes: format!("POST {}/monsters/difficulty", known.api),
            sent: json!({ "scope": scope }),
            saved,
            advised: advised.as_deref(),
            advice: advice(advised.as_deref(), saved, fights, days),
            texts: preview_texts(),
        };
        let difficulty = Difficulties::of(scale, |level| Effect {
            effect: text(level.description),
            changes: changes(level, is_boss),
            question: text_with(
                "eco_bestiary_difficulty_confirm_title",
                &[
                    ("scope", &label.to_lowercase()),
                    ("difficulty", &text(level.name).to_lowercase()),
                ],
            ),
        });
        ScaleOf { label, difficulty }
    })
    .collect()
}

fn preview_texts() -> Value {
    json!({
        "apply": text("eco_bestiary_difficulty_confirm_apply"),
        "explains": text("eco_bestiary_difficulty_confirm_desc"),
        "count": text("eco_difficulty_confirm_count"),
        "row": text("eco_difficulty_preview_row"),
        "protected": text("eco_difficulty_protected_drops"),
    })
}

/// What the fights say of the level; the bot has no advice after too few.
fn advice(advised: Option<&str>, saved: &str, fights: &Fights, days: i64) -> String {
    let days = days.to_string();
    let Some(advised) = advised else {
        return text_with("eco_difficulty_advice_none", &[("days", &days)]);
    };
    let rate = fights.win_rate().unwrap_or(0).to_string();
    let battles = number(fights.battles);
    let values = [
        ("rate", rate.as_str()),
        ("battles", battles.as_str()),
        ("days", days.as_str()),
    ];
    if advised == level(saved).id {
        return text_with("eco_difficulty_advice_ok", &values);
    }
    let name = text(level(advised).name).to_lowercase();
    text_with("eco_difficulty_advice", &values).replace("{difficulty}", &name)
}

fn changes(level: &Level, is_boss: bool) -> Vec<String> {
    let mut changes = vec![
        ("eco_bestiary_difficulty_stat_health", level.health),
        ("eco_bestiary_difficulty_stat_attack", level.attack),
        ("eco_bestiary_difficulty_stat_defense", level.defense),
        ("eco_bestiary_difficulty_stat_rewards", level.xp),
        ("eco_bestiary_difficulty_stat_drops", level.loot),
    ];
    if is_boss {
        changes.push(("eco_bestiary_difficulty_stat_respawn", level.respawn));
    }
    if changes.iter().all(|(_, change)| *change == 0) {
        return vec![text("eco_difficulty_untouched_stats")];
    }
    changes
        .into_iter()
        .map(|(name, change)| {
            let written = match change {
                0 => "=".to_owned(),
                change => format!("{change:+} %"),
            };
            format!("{} {written}", text(name))
        })
        .collect()
}
