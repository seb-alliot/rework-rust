//! The settings of the levels, one form for each tab that saves its own:
//! `/dashboard/{guild_id}/leveling`. Each gives its `settings` under the names
//! `PATCH /leveling` reads at the bot, which keeps them within bounds.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::settings_parts::{
    decimal, field_text, ids_sent, numbers_sent, several_ids, toggle, toggles_sent,
    whole_number_field,
};

/// The sets of settings ready to use.
const PRESET_IDS: [&str; 5] = ["basic", "fast", "progressive", "prestige", "marathon"];

/// One of `PRESET_IDS`.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct LevelPreset {
    pub form: Forms,
}

/// What earns XP, and what doesn't.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct XpGains {
    pub form: Forms,
}

/// How many times more XP a role earns, written `role:times` in its field.
#[derive(Debug, Clone)]
pub struct RoleMultiplier {
    pub role_id: String,
    pub times: f64,
}

/// What each level asks for, and the bonus of the clan that won the season.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct LevelSteps {
    pub form: Forms,
}

/// Where a new level is announced, and with what words.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct LevelUpMessage {
    pub form: Forms,
}

impl LevelPreset {
    pub const NAME: &'static str = "level_preset";

    pub fn picked(&self) -> &str {
        field_text(&self.form, "preset")
    }
}

impl XpGains {
    pub const NAME: &'static str = "xp_gains";
    const NUMBERS: [&'static str; 8] = [
        "xpMin",
        "xpMax",
        "cooldownSeconds",
        "vocalXpPerMin",
        "voiceMinMembers",
        "dailyXpCap",
        "lengthBonusThreshold",
        "lengthBonusMaxMultiplier",
    ];
    const TOGGLES: [&'static str; 4] = [
        "voiceRequireUnmuted",
        "voiceRequireUndeafened",
        "voiceIgnoreAfkChannel",
        "lengthBonusEnabled",
    ];
    const IDS: [&'static str; 5] = [
        "progressionBlacklistUserIds",
        "progressionBlacklistRoleIds",
        "progressionBlacklistChannelIds",
        "ignoredChannels",
        "ignoredRoles",
    ];
    /// The multipliers of the roles: the bot takes them all at once.
    pub const MULTIPLIERS: &'static str = "xpMultipliers";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = numbers_sent(&self.form, &Self::NUMBERS);
        settings.extend(toggles_sent(&self.form, &Self::TOGGLES));
        settings.extend(Self::IDS.map(|name| (name.to_string(), json!(self.ids(name)))));
        let multipliers = self.multipliers().into_iter();
        let multipliers: Map<String, Value> = multipliers
            .map(|multiplier| (multiplier.role_id, json!(multiplier.times)))
            .collect();
        settings.insert(Self::MULTIPLIERS.to_string(), json!(multipliers));
        settings
    }

    pub fn multipliers(&self) -> Vec<RoleMultiplier> {
        let written = self.ids(Self::MULTIPLIERS);
        written
            .iter()
            .filter_map(|written| RoleMultiplier::read(written))
            .collect()
    }

    pub fn ids(&self, name: &str) -> Vec<String> {
        ids_sent(&self.form, name)
    }
}

impl RoleMultiplier {
    pub fn read(written: &str) -> Option<Self> {
        let (role_id, times) = written.split_once(':')?;
        let times = times
            .parse::<f64>()
            .ok()
            .filter(|times| times.is_finite())?;
        (!role_id.is_empty()).then(|| Self {
            role_id: role_id.to_string(),
            times,
        })
    }

    /// One more, as it is typed: any number but zero, which the bot takes as it is.
    pub fn added(role_id: &str, times: &str) -> Option<Self> {
        let added = Self::read(&format!("{role_id}:{}", times.trim()));
        added.filter(|added| added.times != 0.0)
    }

    pub fn written(&self) -> String {
        format!("{}:{}", self.role_id, self.times)
    }
}

impl LevelSteps {
    pub const NAME: &'static str = "level_steps";
    const NUMBERS: [&'static str; 4] =
        ["curveBaseXp", "curveLinearXp", "curveExponent", "maxLevel"];
    const BOOST: &'static str = "clanRewardXpBoost";
    const BOOST_RATE: &'static str = "clanRewardXpBoostRate";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = numbers_sent(&self.form, &Self::NUMBERS);
        settings.extend(toggles_sent(&self.form, &["stackRewards"]));
        settings
    }

    /// What `PATCH /clans` reads; `None` when the page didn't show it.
    pub fn boost(&self) -> Option<Map<String, Value>> {
        let mut boost = numbers_sent(&self.form, &[Self::BOOST_RATE]);
        if boost.is_empty() {
            return None;
        }
        boost.extend(toggles_sent(&self.form, &[Self::BOOST]));
        Some(boost)
    }
}

impl LevelUpMessage {
    pub const NAME: &'static str = "level_up";

    pub fn settings(&self) -> Map<String, Value> {
        let channel = Some(field_text(&self.form, "levelUpChannelId")).filter(|id| !id.is_empty());
        Map::from_iter([
            ("levelUpChannelId".to_string(), json!(channel)),
            ("levelUpMessage".to_string(), json!(self.message())),
        ])
    }

    pub fn message(&self) -> &str {
        field_text(&self.form, "levelUpMessage")
    }
}

impl FormAccess for LevelPreset {
    impl_form_access!();

    // Drawn by the page, as cards.
    fn register_fields(form: &mut Forms) {
        let mut field = RadioField::new("preset");
        for id in PRESET_IDS {
            field = field.add_choice(id, "");
        }
        form.field(&field);
        form.field_required("preset", true);
    }
}

impl FormAccess for XpGains {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in ["xpMin", "xpMax", "cooldownSeconds", "vocalXpPerMin"] {
            whole_number_field(form, name, 0, None);
        }
        whole_number_field(form, "voiceMinMembers", 1, Some(25));
        whole_number_field(form, "dailyXpCap", 0, None);
        whole_number_field(form, "lengthBonusThreshold", 1, None);
        decimal(form, "lengthBonusMaxMultiplier", 1.0, 10.0);
        for name in Self::TOGGLES {
            toggle(form, name);
        }
        for name in Self::IDS {
            several_ids(form, name);
        }
        several_ids(form, Self::MULTIPLIERS);
    }
}

impl FormAccess for LevelSteps {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        whole_number_field(form, "curveBaseXp", 1, Some(10_000));
        whole_number_field(form, "curveLinearXp", 0, Some(10_000));
        decimal(form, "curveExponent", 1.0, 4.0);
        whole_number_field(form, "maxLevel", 0, Some(1_000));
        toggle(form, "stackRewards");
        toggle(form, Self::BOOST);
        decimal(form, Self::BOOST_RATE, 1.0, 10.0);
    }
}

impl FormAccess for LevelUpMessage {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("levelUpChannelId"));
        form.field(&TextField::plaintext("levelUpMessage"));
    }
}

impl RuniqueForm for LevelPreset {}
impl RuniqueForm for XpGains {}
impl RuniqueForm for LevelSteps {}
impl RuniqueForm for LevelUpMessage {}
