//! What a season gives and gave, as it is written down. What can no longer be
//! read gives nothing, rather than a wrong reward (`@kotbo/shared`,
//! `seasons/config.ts`).
use runique::prelude::serde_json::{Value, json};

use base_writing::format::is_discord_id;

pub(crate) const MOST_COINS: i64 = 1_000_000;

/// A list of rewards, and what the server gives each one for.
pub(crate) struct PrizeList {
    /// What names it: a rank, or an amount of XP.
    named: &'static str,
    pub most: usize,
    pub highest: i64,
}

/// What each rank gives.
pub(crate) const RANKS: PrizeList = PrizeList {
    named: "rank",
    most: 10,
    highest: 100,
};

/// What earning enough experience gives.
pub(crate) const TIERS: PrizeList = PrizeList {
    named: "minXp",
    most: 5,
    highest: 10_000_000,
};

/// A role, coins or both.
#[derive(Clone)]
pub(crate) struct Prize {
    /// The rank, or the least XP.
    pub from: i64,
    pub role_id: Option<String>,
    pub coins: i64,
    /// Whether the role is taken back at the end of the next season.
    pub is_taken_back: bool,
}

/// Why a list of rewards can't be read.
#[derive(Clone, Copy)]
pub(crate) enum Wrong {
    NotAList,
    TooMany,
    From,
    Role,
    Coins,
    Empty,
    Twice,
}

/// A whole number from `lowest` to `highest`.
fn whole_number_within(value: Option<&Value>, lowest: i64, highest: i64) -> Option<i64> {
    let number = value?.as_f64().filter(|number| number.fract() == 0.0)?;
    ((lowest as f64)..=(highest as f64))
        .contains(&number)
        .then_some(number as i64)
}

impl PrizeList {
    /// The rewards of a list, sorted by what they are for; the first thing wrong when one
    /// of them can't be read.
    pub fn read(&self, sent: Option<&Value>) -> Result<Vec<Prize>, Wrong> {
        let Some(sent) = sent.filter(|sent| !sent.is_null()) else {
            return Ok(Vec::new());
        };
        let sent = sent.as_array().ok_or(Wrong::NotAList)?;
        if sent.len() > self.most {
            return Err(Wrong::TooMany);
        }
        let mut prizes: Vec<Prize> = sent
            .iter()
            .map(|item| self.prize(item))
            .collect::<Result<_, _>>()?;
        prizes.sort_by_key(|prize| prize.from);
        if prizes.windows(2).any(|pair| pair[0].from == pair[1].from) {
            return Err(Wrong::Twice);
        }
        Ok(prizes)
    }

    fn prize(&self, item: &Value) -> Result<Prize, Wrong> {
        let from = whole_number_within(item.get(self.named), 1, self.highest).ok_or(Wrong::From)?;
        let role_id = item.get("roleId").and_then(Value::as_str).map(str::trim);
        let role_id = role_id.filter(|role| !role.is_empty());
        if role_id.is_some_and(|role| !is_discord_id(role)) {
            return Err(Wrong::Role);
        }
        let coins = match item.get("coins") {
            None | Some(Value::Null) => 0,
            sent => whole_number_within(sent, 0, MOST_COINS).ok_or(Wrong::Coins)?,
        };
        if role_id.is_none() && coins == 0 {
            return Err(Wrong::Empty);
        }
        Ok(Prize {
            from,
            role_id: role_id.map(str::to_string),
            coins,
            // Without a role, there is nothing to take back.
            is_taken_back: role_id.is_some() && item.get("rotate") == Some(&Value::Bool(true)),
        })
    }

    /// The rewards written down: none at all when one of them can't be read.
    pub fn stored(&self, stored: Option<&Value>) -> Vec<Prize> {
        self.read(stored).unwrap_or_default()
    }

    /// As they are written down.
    pub fn written(&self, prizes: &[Prize]) -> Vec<Value> {
        let written = |prize: &Prize| {
            let mut reward = json!({ "roleId": prize.role_id, "coins": prize.coins });
            reward[self.named] = prize.from.into();
            if prize.is_taken_back {
                reward["rotate"] = true.into();
            }
            reward
        };
        prizes.iter().map(written).collect()
    }
}

/// What each rank gives, as the page reads it.
pub(crate) fn of_ranks(stored: Option<&Value>) -> Vec<Value> {
    RANKS.written(&RANKS.stored(stored))
}

/// What earning enough experience gives, as the page reads it.
pub(crate) fn of_tiers(stored: Option<&Value>) -> Vec<Value> {
    TIERS.written(&TIERS.stored(stored))
}

/// Whether the field is missing or as `fits` wants it.
fn fits_if_sent(entry: &Value, field: &str, fits: fn(&Value) -> bool) -> bool {
    entry.get(field).is_none_or(fits)
}

fn is_outcome(entry: &Value) -> bool {
    let one_of = |field: &str, known: &[&str]| match entry.get(field) {
        Some(Value::Null) => true,
        Some(Value::String(status)) => known.contains(&status.as_str()),
        _ => false,
    };
    let is = |field: &str, fits: fn(&Value) -> bool| entry.get(field).is_some_and(fits);
    is("userId", Value::is_string)
        && is("rank", Value::is_number)
        && is("roleId", |role| role.is_null() || role.is_string())
        && is("coins", Value::is_number)
        && one_of("roleStatus", &["given", "blocked", "member_left", "failed"])
        && one_of("coinsStatus", &["given", "economy_off", "failed"])
        && fits_if_sent(entry, "rotate", Value::is_boolean)
        && fits_if_sent(entry, "tierXp", Value::is_number)
}

/// What the members really got at the end; an entry that can't be read is
/// left out.
pub(crate) fn given(stored: Option<&Value>) -> Vec<Value> {
    let stored = stored.and_then(Value::as_array).into_iter().flatten();
    stored.filter(|entry| is_outcome(entry)).cloned().collect()
}

/// The figures kept at the end, to compare the seasons.
pub(crate) fn figures(stored: Option<&Value>) -> Option<Value> {
    let figure = |name: &str| stored?.get(name).filter(|figure| figure.is_number());
    Some(json!({
        "participants": figure("participants")?,
        "totalXp": figure("totalXp")?,
        "topXp": figure("topXp")?,
    }))
}
