//! How a climb ended, as it is told to its player. Kept in the database until they come
//! back, in the words of the TypeScript bot: either one reads what the other wrote.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    serde::de::Error,
};

use super::record::NewRecord;
use base_database::whole_row::whole_row;
use entities_games::{rpg_title as title, rpg_tower_reward::Model as Reward};
use guild_rpg::chance::js_numbers::as_js;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Ending {
    Dead,
    /// Left by the player, or idle outside a fight.
    Left,
}

impl Ending {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dead => "DEAD",
            Self::Left => "LEFT",
        }
    }

    /// The end a closed climb has in its status.
    pub fn of(status: &str) -> Option<Self> {
        let mut all = [Self::Dead, Self::Left].into_iter();
        all.find(|ending| ending.name() == status)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settlement {
    pub outcome: Ending,
    pub floors_cleared: i32,
    pub kills: i32,
    /// The shards received.
    #[serde(serialize_with = "as_js")]
    pub shards: f64,
    #[serde(serialize_with = "as_js")]
    pub lost_to_death: f64,
    /// Left before the exit of a floor.
    #[serde(serialize_with = "as_js")]
    pub lost_to_leave: f64,
    /// Kept by the ceiling of the week.
    #[serde(serialize_with = "as_js")]
    pub lost_to_cap: f64,
    pub new_best: bool,
    pub milestones: Vec<Milestone>,
    /// The climb had been idle.
    pub expired: bool,
    /// Another one had settled it already: nothing was paid this time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub already_settled: bool,
    #[serde(default)]
    pub rooms_explored: i32,
    #[serde(default)]
    pub killed_by: Option<String>,
    /// The names of what was worn.
    #[serde(default)]
    pub gear: Vec<String>,
    #[serde(default)]
    pub daily: bool,
    /// Received for the days played in a row.
    #[serde(default, serialize_with = "as_js")]
    pub streak_bonus: f64,
    /// Climbed for a clan: nothing leaves that tower.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clan: bool,
    /// To announce, by whoever receives it.
    #[serde(skip)]
    pub record: Option<NewRecord>,
}

impl Settlement {
    /// One that gave nothing.
    pub(super) const fn of(outcome: Ending) -> Self {
        Self {
            outcome,
            floors_cleared: 0,
            kills: 0,
            shards: 0.0,
            lost_to_death: 0.0,
            lost_to_leave: 0.0,
            lost_to_cap: 0.0,
            new_best: false,
            milestones: Vec::new(),
            expired: false,
            already_settled: false,
            rooms_explored: 0,
            killed_by: None,
            gear: Vec::new(),
            daily: false,
            streak_bonus: 0.0,
            clan: false,
            record: None,
        }
    }
}

/// A reward of the Tower, with the name of the title it gives: a milestone just paid, or
/// what the shop shows.
#[derive(Clone, Debug)]
pub struct Milestone {
    pub reward: Reward,
    pub title_name: Option<String>,
}

impl Milestone {
    /// The rewards may be paid already: their titles go without a name when it can't be read.
    pub(in crate::tower) async fn named(db: &ADb, rewards: Vec<Reward>) -> Vec<Self> {
        let names = title_names(db, &rewards).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "titres des récompenses de la Tour non lus");
            HashMap::new()
        });
        let rewards = rewards.into_iter();
        rewards
            .map(|reward| Self {
                title_name: (reward.title_id.as_ref()).and_then(|id| names.get(id).cloned()),
                reward,
            })
            .collect()
    }
}

async fn title_names(db: &ADb, rewards: &[Reward]) -> Result<HashMap<String, String>, DbErr> {
    let ids = rewards
        .iter()
        .filter_map(|reward| reward.title_id.as_deref());
    let ids: Vec<&str> = ids.collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let names: Vec<(String, String)> = search!(title::Entity => Id in (ids))
        .into_select()
        .select_only()
        .columns([title::Column::Id, title::Column::Name])
        .into_tuple()
        .all(db)
        .await?;
    Ok(names.into_iter().collect())
}

/// The whole row, each column under its name in the database, and `titleName`.
impl Serialize for Milestone {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let mut whole = whole_row(&self.reward);
        whole["titleName"] = json!(self.title_name);
        whole.serialize(out)
    }
}

impl<'de> Deserialize<'de> for Milestone {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let mut whole = Map::<String, Value>::deserialize(from)?;
        let title_name = whole.remove("titleName");
        let row: Map<String, Value> = whole.into_iter().map(as_in_the_row).collect();
        Ok(Self {
            reward: serde_json::from_value(Value::Object(row)).map_err(D::Error::custom)?,
            title_name: title_name.and_then(|name| name.as_str().map(str::to_string)),
        })
    }
}

/// The database says `createdAt`, at a time that names its zone; the row says
/// `created_at`, always in UTC.
fn as_in_the_row((column, value): (String, Value)) -> (String, Value) {
    let mut name = String::with_capacity(column.len() + 2);
    for letter in column.chars() {
        if letter.is_ascii_uppercase() {
            name.push('_');
        }
        name.push(letter.to_ascii_lowercase());
    }
    let value = match value {
        Value::String(date) if name.ends_with("_at") => date.trim_end_matches('Z').into(),
        other => other,
    };
    (name, value)
}
