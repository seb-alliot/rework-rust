//! What the bot answers about the levels.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::level_curve::{Gains, LevelCurve, USUAL};
use form_shared::settings_parts::ON;
use guild_leveling::formulaires::{RoleMultiplier, XpGains};

/// `/leveling`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub config: Config,
    #[serde(default)]
    pub rewards: Vec<Reward>,
    #[serde(default)]
    pub stats: Stats,
    /// The names of the members of the blacklist.
    #[serde(default)]
    pub blacklist_names: HashMap<String, String>,
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub enabled: bool,
    pub xp_min: i64,
    pub xp_max: i64,
    pub cooldown_seconds: i64,
    pub vocal_xp_per_min: i64,
    /// `DM` for a private message, nothing for where the member wrote.
    pub level_up_channel_id: Option<String>,
    pub level_up_message: Option<String>,
    pub stack_rewards: bool,
    pub ignored_channels: Vec<String>,
    pub ignored_roles: Vec<String>,
    pub xp_multipliers: Option<Map<String, Value>>,
    pub length_bonus_enabled: bool,
    pub length_bonus_threshold: i64,
    pub length_bonus_max_multiplier: f64,
    pub curve_base_xp: i64,
    pub curve_linear_xp: i64,
    pub curve_exponent: f64,
    pub max_level: i64,
    pub voice_require_unmuted: bool,
    pub voice_require_undeafened: bool,
    pub voice_ignore_afk_channel: bool,
    pub voice_min_members: i64,
    pub daily_xp_cap: i64,
    pub progression_blacklist_user_ids: Vec<String>,
    pub progression_blacklist_role_ids: Vec<String>,
    pub progression_blacklist_channel_ids: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            xp_min: 15,
            xp_max: 25,
            cooldown_seconds: 60,
            vocal_xp_per_min: 5,
            level_up_channel_id: None,
            level_up_message: None,
            stack_rewards: false,
            ignored_channels: Vec::new(),
            ignored_roles: Vec::new(),
            xp_multipliers: None,
            length_bonus_enabled: false,
            length_bonus_threshold: 200,
            length_bonus_max_multiplier: 2.0,
            curve_base_xp: USUAL.base_xp,
            curve_linear_xp: USUAL.linear_xp,
            curve_exponent: USUAL.exponent,
            max_level: USUAL.max_level,
            voice_require_unmuted: true,
            voice_require_undeafened: true,
            voice_ignore_afk_channel: true,
            voice_min_members: 1,
            daily_xp_cap: 0,
            progression_blacklist_user_ids: Vec::new(),
            progression_blacklist_role_ids: Vec::new(),
            progression_blacklist_channel_ids: Vec::new(),
        }
    }
}

impl Config {
    /// What the forms may send, as their fields hold it.
    fn saved(&self) -> Vec<(&'static str, String)> {
        let toggled = |is_on: bool| if is_on { ON.to_string() } else { String::new() };
        let written = |text: &Option<String>| text.clone().unwrap_or_default();
        vec![
            ("xpMin", self.xp_min.to_string()),
            ("xpMax", self.xp_max.to_string()),
            ("cooldownSeconds", self.cooldown_seconds.to_string()),
            ("vocalXpPerMin", self.vocal_xp_per_min.to_string()),
            ("voiceMinMembers", self.voice_min_members.to_string()),
            ("dailyXpCap", self.daily_xp_cap.to_string()),
            (
                "lengthBonusThreshold",
                self.length_bonus_threshold.to_string(),
            ),
            (
                "lengthBonusMaxMultiplier",
                self.length_bonus_max_multiplier.to_string(),
            ),
            ("voiceRequireUnmuted", toggled(self.voice_require_unmuted)),
            (
                "voiceRequireUndeafened",
                toggled(self.voice_require_undeafened),
            ),
            (
                "voiceIgnoreAfkChannel",
                toggled(self.voice_ignore_afk_channel),
            ),
            ("lengthBonusEnabled", toggled(self.length_bonus_enabled)),
            (
                "progressionBlacklistUserIds",
                self.progression_blacklist_user_ids.join(","),
            ),
            (
                "progressionBlacklistRoleIds",
                self.progression_blacklist_role_ids.join(","),
            ),
            (
                "progressionBlacklistChannelIds",
                self.progression_blacklist_channel_ids.join(","),
            ),
            ("ignoredChannels", self.ignored_channels.join(",")),
            ("ignoredRoles", self.ignored_roles.join(",")),
            (XpGains::MULTIPLIERS, self.multipliers()),
            ("curveBaseXp", self.curve_base_xp.to_string()),
            ("curveLinearXp", self.curve_linear_xp.to_string()),
            ("curveExponent", self.curve_exponent.to_string()),
            ("maxLevel", self.max_level.to_string()),
            ("stackRewards", toggled(self.stack_rewards)),
            ("levelUpChannelId", written(&self.level_up_channel_id)),
            ("levelUpMessage", written(&self.level_up_message)),
        ]
    }

    fn multipliers(&self) -> String {
        let written = |(role_id, times): (&String, &Value)| {
            let times = times.as_f64()?;
            let role_id = role_id.clone();
            Some(RoleMultiplier { role_id, times }.written())
        };
        let saved = self.xp_multipliers.iter().flatten();
        saved.filter_map(written).collect::<Vec<_>>().join(",")
    }

    /// The form `F` as the settings are saved, even when the request sends it.
    pub fn form<F: RuniqueForm>(&self, request: &Page, form_name: &'static str) -> F {
        let mut form = request.form::<F>(form_name);
        for (name, saved) in self.saved() {
            if form.forms().fields().contains_key(name) {
                form.add_value(name, &saved);
            }
        }
        form
    }

    pub fn gains(&self) -> Gains {
        Gains {
            xp_min: self.xp_min,
            xp_max: self.xp_max,
            cooldown_seconds: self.cooldown_seconds,
            vocal_xp_per_min: self.vocal_xp_per_min,
        }
    }

    pub fn curve(&self) -> LevelCurve {
        LevelCurve {
            base_xp: self.curve_base_xp,
            linear_xp: self.curve_linear_xp,
            exponent: self.curve_exponent,
            max_level: self.max_level,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reward {
    pub id: String,
    pub level: i64,
    pub role_id: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub member_count: i64,
    pub total_xp: i64,
    pub avg_level: i64,
    pub max_level: i64,
}

/// `GET /clans`, read back: the clan that won the season earns more.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clans {
    pub clans_enabled: bool,
    pub clan_reward_xp_boost: bool,
    pub clan_reward_xp_boost_rate: f64,
    /// Several ids, with a comma between, when they are as good as each other.
    last_winning_clan_id: Option<String>,
    #[serde(default)]
    clans: Vec<Clan>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clan {
    id: String,
    pub name: String,
    pub role_id: Option<String>,
}

impl Clans {
    pub fn had_a_winner(&self) -> bool {
        self.last_winning_clan_id
            .as_ref()
            .is_some_and(|ids| !ids.is_empty())
    }

    pub fn winners(&self) -> impl Iterator<Item = &Clan> {
        let ids: Vec<&str> = self
            .last_winning_clan_id
            .iter()
            .flat_map(|ids| ids.split(','))
            .collect();
        self.clans
            .iter()
            .filter(move |clan| ids.contains(&clan.id.as_str()))
    }
}

/// `/leveling/role-resync`, as its route answers it: the roles left to put right.
#[derive(Default, Deserialize, Serialize)]
pub struct RoleResync {
    pub pending: i64,
    pub done: i64,
    pub running: bool,
}
