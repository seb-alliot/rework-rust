//! How hard a part of the game is: picking a level writes again what the server
//! has, once the member has accepted what it changes.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use base::common::web::response::Failure;
use guild_economy::formulaires::DifficultyPick;
use pages_core::dashboard::{
    economy::page_writes::{Said, answer_of_write, sent_form_values},
    shared::{
        forms::htmx_forms::asking,
        writing::translated_texts::{text, text_with},
    },
};

/// How much a level changes each thing, in percent of the usual one: the bot
/// applies the same (`rpgDifficultyPolicy.ts`).
pub struct Level {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    icon: &'static str,
    pub health: i64,
    pub attack: i64,
    pub defense: i64,
    pub speed: i64,
    pub xp: i64,
    pub coins: i64,
    pub loot: i64,
    pub respawn: i64,
    pub prices: i64,
}

static LEVELS: [Level; 3] = [
    Level {
        id: "EASY",
        name: "eco_bestiary_difficulty_easy",
        description: "eco_bestiary_difficulty_easy_desc",
        icon: "shield",
        health: -35,
        attack: -30,
        defense: -40,
        speed: -10,
        xp: -10,
        coins: -10,
        loot: 25,
        respawn: -30,
        prices: -20,
    },
    Level {
        id: "NORMAL",
        name: "eco_bestiary_difficulty_normal",
        description: "eco_bestiary_difficulty_normal_desc",
        icon: "star",
        health: 0,
        attack: 0,
        defense: 0,
        speed: 0,
        xp: 0,
        coins: 0,
        loot: 0,
        respawn: 0,
        prices: 0,
    },
    Level {
        id: "HARD",
        name: "eco_bestiary_difficulty_hard",
        description: "eco_bestiary_difficulty_hard_desc",
        icon: "alert-triangle",
        health: 60,
        attack: 35,
        defense: 50,
        speed: 10,
        xp: 40,
        coins: 35,
        loot: -20,
        respawn: 50,
        prices: 25,
    },
];
const USUAL: usize = 1;

/// The level `id`, the usual one when it is unknown.
pub fn level(id: &str) -> &'static Level {
    LEVELS
        .iter()
        .find(|level| level.id == id)
        .unwrap_or(&LEVELS[USUAL])
}

/// A part of the game, and where a level picked for it is sent.
pub struct Scale<'a> {
    pub address: String,
    pub saved: &'a str,
    pub advised: Option<&'a str>,
    /// Why; empty without an advice.
    pub advice: String,
}

/// The names of the texts that say what a level would change.
pub struct Preview {
    pub apply: &'static str,
    pub explains: &'static str,
    /// Holds `{count}`.
    pub count: &'static str,
    /// Holds `{name}`, `{before}` and `{after}`.
    pub row: &'static str,
    /// Holds `{count}`: what the level leaves alone.
    pub protected: &'static str,
    /// Said over the page once it is applied.
    pub applied: &'static str,
    /// Written on the page when nothing had to change, with `{count}`.
    pub untouched: Option<&'static str>,
}

/// The rows shown of those a level changes: they don't all fit.
const MOST_SHOWN: usize = 3;

/// What became of a level picked.
pub enum Picked {
    /// The question to answer first.
    Asks(Response),
    /// It is applied, and this is said.
    Done(Said),
}

/// Applies the level `request` picked, or says first what it would change. `scope`:
/// what `route` reads beside the level.
pub async fn pick<Answer>(
    request: &Page,
    preview: &Preview,
    scope: Value,
    route: impl Fn(Value) -> Answer,
) -> Result<Picked, Failure>
where
    Answer: Future<Output = Result<Response, Failure>>,
{
    let sent = sent_form_values::<DifficultyPick>(request).await?;
    let level = sent["difficulty"].as_str().unwrap_or_default();
    let body = |is_preview: bool| {
        let mut body = scope.clone();
        body["difficulty"] = json!(level);
        body["preview"] = json!(is_preview);
        body
    };
    let planned = answer_of_write(route(body(true))).await?;
    let count_of = |name: &str| planned[name].as_i64().unwrap_or(0);
    let updated = count_of("updated");
    if updated > 0 && sent["confirmed"] != json!("on") {
        return Ok(Picked::Asks(asking(
            level,
            &details(&planned, preview),
            &text(preview.apply),
        )));
    }
    answer_of_write(route(body(false))).await?;
    let said = Said::of(preview.applied);
    Ok(Picked::Done(match preview.untouched {
        Some(untouched) if updated == 0 => said.written_on_page(text_with(
            untouched,
            &[("count", &count_of("catalogItems").to_string())],
        )),
        _ => said.on_page("eco_toast_difficulty_applied"),
    }))
}

/// What a level would change: how much, a few rows and what it leaves alone.
fn details(planned: &Value, texts: &Preview) -> String {
    let counted = |name: &str, count: &Value| {
        let count = count.as_i64().unwrap_or(0);
        (count > 0).then(|| text_with(name, &[("count", &count.to_string())]))
    };
    let amount = |value: &Value| match value {
        Value::Object(figures) => figures.get("health").cloned().unwrap_or_default(),
        value => value.clone(),
    };
    let rows = planned["preview"].as_array().cloned().unwrap_or_default();
    // From the first to the last.
    let gap = (rows.len().saturating_sub(1) as f64 / (MOST_SHOWN - 1) as f64).max(1.0);
    let sample = (0..rows.len().min(MOST_SHOWN)).map(|at| {
        let row = &rows[(at as f64 * gap).round() as usize];
        text_with(
            texts.row,
            &[
                ("before", &amount(&row["before"]).to_string()),
                ("after", &amount(&row["after"]).to_string()),
                ("name", row["name"].as_str().unwrap_or_default()),
            ],
        )
    });
    let explains = format!(
        "{} {}",
        text(texts.explains),
        counted(texts.count, &planned["updated"]).unwrap_or_default()
    );
    let untouched = [&planned["protectedItems"], &planned["protectedDrops"]];
    let untouched = untouched.into_iter().find(|count| !count.is_null());
    std::iter::once(explains)
        .chain(sample)
        .chain(untouched.and_then(|count| counted(texts.protected, count)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a level does there.
pub struct Effect {
    pub effect: String,
    /// `ATK +35 %`…
    pub changes: Vec<String>,
    /// What to answer before it is applied.
    pub question: String,
}

/// As `components/economy/difficulties.html` takes them.
#[derive(Serialize)]
pub struct Difficulties {
    address: String,
    current: String,
    advice: String,
    levels: Vec<Difficulty>,
}

#[derive(Serialize)]
struct Difficulty {
    id: &'static str,
    label: String,
    icon: &'static str,
    effect: String,
    changes: Vec<String>,
    question: String,
    is_picked: bool,
    is_advised: bool,
}

impl Difficulties {
    pub fn of(scale: Scale, effect_of: impl Fn(&Level) -> Effect) -> Self {
        let picked = level(scale.saved);
        Self {
            address: scale.address,
            current: text_with(
                "eco_bestiary_difficulty_current",
                &[("difficulty", &text(picked.name))],
            ),
            advice: scale.advice,
            levels: LEVELS
                .iter()
                .map(|level| {
                    let Effect {
                        effect,
                        changes,
                        question,
                    } = effect_of(level);
                    Difficulty {
                        id: level.id,
                        label: text(level.name),
                        icon: level.icon,
                        effect,
                        changes,
                        question,
                        is_picked: level.id == picked.id,
                        is_advised: scale.advised == Some(level.id) && level.id != picked.id,
                    }
                })
                .collect(),
        }
    }
}
