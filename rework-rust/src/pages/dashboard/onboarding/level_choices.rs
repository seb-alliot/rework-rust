//! What the step `levels` offers: how fast the levels go up, and the roles to make for
//! them. The browser sends what was picked by its key, the values stay here.
use std::iter::repeat_with;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::server_language::ServerLanguage;
use tools::writing::translated_texts::filled;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rhythm {
    pub key: &'static str,
    #[serde(skip)]
    pub label: &'static str,
    #[serde(skip)]
    pub pitch: &'static str,
    #[serde(skip)]
    pub detail: &'static str,
    #[serde(skip)]
    pub icon: &'static str,
    xp_min: i32,
    xp_max: i32,
    cooldown_seconds: i32,
    vocal_xp_per_min: i32,
}

pub const USUAL_RHYTHM: &str = "standard";

pub static RHYTHMS: [Rhythm; 3] = [
    Rhythm {
        key: "calm",
        label: "obp_rh_slow",
        pitch: "obp_rh_slow_pitch",
        detail: "obp_rh_slow_detail",
        icon: "smile",
        xp_min: 5,
        xp_max: 10,
        cooldown_seconds: 90,
        vocal_xp_per_min: 2,
    },
    Rhythm {
        key: USUAL_RHYTHM,
        label: "obp_balanced",
        pitch: "obp_rh_standard_pitch",
        detail: "obp_rh_standard_detail",
        icon: "sliders-horizontal",
        xp_min: 15,
        xp_max: 25,
        cooldown_seconds: 60,
        vocal_xp_per_min: 5,
    },
    Rhythm {
        key: "intense",
        label: "obp_rh_fast",
        pitch: "obp_rh_fast_pitch",
        detail: "obp_rh_fast_detail",
        icon: "zap",
        xp_min: 25,
        xp_max: 40,
        cooldown_seconds: 30,
        vocal_xp_per_min: 10,
    },
];

impl Rhythm {
    pub fn named(key: &str) -> Option<&'static Self> {
        RHYTHMS.iter().find(|rhythm| rhythm.key == key)
    }

    /// What the bot saves: the levels are turned on with it.
    pub fn settings(&self) -> Value {
        json!({
            "enabled": true,
            "xpMin": self.xp_min,
            "xpMax": self.xp_max,
            "cooldownSeconds": self.cooldown_seconds,
            "vocalXpPerMin": self.vocal_xp_per_min,
        })
    }
}

/// A family of role names.
pub struct Ladder {
    pub key: &'static str,
    pub label: &'static str,
    pub pitch: &'static str,
    pub icon: &'static str,
    /// Its eight names, in the language of the server; empty for those named after their
    /// level.
    names: &'static str,
}

pub static LADDERS: [Ladder; 4] = [
    Ladder {
        key: "metals",
        label: "obl_metals",
        pitch: "obl_metals_pitch",
        icon: "award",
        names: "bot_ladder_metals",
    },
    Ladder {
        key: "seniority",
        label: "obl_seniority",
        pitch: "obl_seniority_pitch",
        icon: "clock",
        names: "bot_ladder_seniority",
    },
    Ladder {
        key: "ranks",
        label: "obl_ranks",
        pitch: "obl_ranks_pitch",
        icon: "trophy",
        names: "bot_ladder_ranks",
    },
    Ladder {
        key: "plain",
        label: "obl_plain",
        pitch: "obl_plain_pitch",
        icon: "hash",
        names: "",
    },
];

/// The levels that give a role, by how many roles there are: a formula would leave the
/// first ones too far apart.
pub const LEVELS: [&[i32]; 5] = [
    &[5, 25, 60],
    &[5, 15, 35, 70],
    &[5, 15, 30, 50, 80],
    &[5, 15, 30, 50, 75, 110],
    &[5, 10, 20, 35, 55, 80, 110, 150],
];
pub const USUAL_COUNT: usize = 5;

/// From the coldest to the warmest.
const COLORS: [&str; 8] = [
    "#94A3B8", "#38BDF8", "#22D3EE", "#34D399", "#A3E635", "#FBBF24", "#FB923C", "#F43F5E",
];

/// A role to make, and the level that gives it.
#[derive(Serialize)]
pub struct Tier {
    pub level: i32,
    pub name: String,
    color: &'static str,
}

impl Tier {
    /// What tells the role in what the bot answers.
    pub fn key(&self) -> String {
        format!("level.{}", self.level)
    }

    /// What the bot makes: a role that gives no right, not listed apart.
    pub fn asked(&self) -> Value {
        json!({
            "key": self.key(),
            "name": self.name,
            "color": self.color,
            "hoist": false,
            "power": "none",
        })
    }
}

impl Ladder {
    pub fn named(key: &str) -> Option<&'static Self> {
        LADDERS.iter().find(|ladder| ladder.key == key)
    }

    /// Its roles, the lowest first; `None` for a number of roles that isn't offered.
    pub fn tiers(&self, count: usize, language: ServerLanguage) -> Option<Vec<Tier>> {
        let levels = LEVELS.iter().find(|levels| levels.len() == count)?;
        let written = match self.names {
            "" => String::new(),
            names => language.text(names),
        };
        let mut names = spread(&written.split(',').collect::<Vec<_>>(), count).into_iter();
        let names = repeat_with(|| names.next().filter(|name| !name.is_empty()));
        let tiers = levels.iter().zip(names).zip(spread(&COLORS, count));
        let tier = |((level, name), color): ((&i32, Option<&str>), &'static str)| Tier {
            level: *level,
            name: name.map_or_else(
                || filled(language.text("bot_role_level"), "level", &level.to_string()),
                str::to_owned,
            ),
            color,
        };
        Some(tiers.map(tier).collect())
    }
}

/// `count` of `list`, the first and the last always among them.
fn spread<T: Copy>(list: &[T], count: usize) -> Vec<T> {
    if count >= list.len() || count < 2 {
        return list.to_vec();
    }
    let (last, steps) = (list.len() - 1, count - 1);
    (0..count)
        .map(|at| list[(2 * at * last + steps) / (2 * steps)])
        .collect()
}
