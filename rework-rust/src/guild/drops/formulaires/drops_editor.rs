//! `POST /dashboard/{guild_id}/drops`: the settings all the drops share and those
//! of each kind, in one form. Each part has its own route
//! (`guild::drops::settings_changes`), which holds its limits: only those named in
//! `edited` are written.
//!
//! The items that may fall are lines with their own numbered fields, `item_0_id`…:
//! the page only draws those in use.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::settings_parts::{
    ON, field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent,
};

/// The part of the settings all the kinds share, as `edited` names it.
pub const SHARED_PART: &str = "global";
/// The kinds, as the bot names them.
pub const KINDS: [&str; 5] = ["XP", "RPG_XP", "CLAN_POINTS", "COINS", "RPG_ITEM"];
/// The kind that draws among the items.
pub const ITEM_KIND: &str = "RPG_ITEM";
/// The bot's own limit.
pub const MOST_ITEMS: usize = 25;
/// What the page has the shares of the items add up to; the bot takes any total.
pub const ALL_SHARES: i64 = 100;

const EDITED: &str = "edited";
/// The kind the history shows, which stays the same once saved.
const HISTORY: &str = "history";

const SHARED_TOGGLES: [&str; 2] = ["dropMentionJackpotOnly", "dropJackpotEnabled"];
const SHARED_NUMBERS: [&str; 4] = [
    "dropLifetimeMinutes",
    "dropDeleteAfterMinutes",
    "dropJackpotChance",
    "dropJackpotMultiplier",
];
const SHARED_IDS: [&str; 2] = ["dropChannelId", "dropMentionRoleId"];
const DAILY_LIMIT: &str = "dropClaimRules.dailyLimit";
const MEMBER_DAYS: &str = "dropClaimRules.minMemberDays";
const REQUIRED_ROLE: &str = "dropClaimRules.requiredRoleId";

/// The fields of a kind come after its name: `XP-interval`.
const KIND_TOGGLES: [&str; 4] = ["on", "first-on", "race-on", "window-on"];
const KIND_NUMBERS: [&str; 11] = [
    "interval",
    "messages",
    "window",
    "first-min",
    "first-max",
    "race-min",
    "race-max",
    "race-own",
    "window-min",
    "window-max",
    "window-own",
];
const KIND_CHANNEL: &str = "channel";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct DropsEditor {
    pub form: Forms,
}

/// The name of a field of the item `at`: `id` or `weight`.
pub fn item_field(at: usize, part: &str) -> String {
    format!("item_{at}_{part}")
}

impl DropsEditor {
    pub const NAME: &'static str = "drops_editor";

    pub fn is_edited(&self, part: &str) -> bool {
        ids_sent(&self.form, EDITED).iter().any(|each| each == part)
    }

    pub fn shown_history(&self) -> Option<String> {
        let kind = field_text(&self.form, HISTORY);
        (!kind.is_empty()).then(|| kind.to_string())
    }

    /// What `guild::drops::settings_changes::save_settings` reads.
    pub fn shared_settings(&self) -> Map<String, Value> {
        let mut settings = toggles_sent(&self.form, &SHARED_TOGGLES);
        settings.extend(numbers_sent(&self.form, &SHARED_NUMBERS));
        for name in SHARED_IDS {
            settings.insert(name.to_string(), id_sent(&self.form, name));
        }
        // A rule left empty is off.
        let rules = json!({
            "dailyLimit": self.number(DAILY_LIMIT),
            "minMemberDays": self.number(MEMBER_DAYS),
            "requiredRoleId": id_sent(&self.form, REQUIRED_ROLE),
        });
        settings.insert("dropClaimRules".to_string(), rules);
        settings
    }

    /// What `guild::drops::settings_changes::write_kind` reads.
    pub fn settings_of(&self, kind: &str) -> Value {
        let is_on = |name: &str| field_text(&self.form, &format!("{kind}-{name}")) == ON;
        let number = |name: &str| self.number(&format!("{kind}-{name}"));
        let mut settings = json!({
            "enabled": is_on("on"),
            "channelId": id_sent(&self.form, &format!("{kind}-{KIND_CHANNEL}")),
            "intervalMinutes": number("interval"),
            "activity": {
                "minMessages": number("messages"),
                "windowMinutes": number("window"),
            },
            "first": {
                "enabled": is_on("first-on"),
                "minAmount": number("first-min"),
                "maxAmount": number("first-max"),
            },
            "race": {
                "enabled": is_on("race-on"),
                "minAmount": number("race-min"),
                "maxAmount": number("race-max"),
                "winnerCount": number("race-own"),
            },
            "window": {
                "enabled": is_on("window-on"),
                "minAmount": number("window-min"),
                "maxAmount": number("window-max"),
                "durationMinutes": number("window-own"),
            },
        });
        if kind == ITEM_KIND {
            let items = self.items().into_iter();
            let items: Vec<Value> = items
                .map(|(id, weight)| json!({ "itemId": id, "weight": weight }))
                .collect();
            settings["items"] = json!(items);
        }
        settings
    }

    /// The items picked, each with its share; `null` for one left empty.
    fn items(&self) -> Vec<(String, Value)> {
        (0..MOST_ITEMS)
            .filter_map(|at| {
                let id = field_text(&self.form, &item_field(at, "id")).to_string();
                (!id.is_empty()).then(|| (id, self.number(&item_field(at, "weight"))))
            })
            .collect()
    }

    /// `null` when the field is empty.
    fn number(&self, name: &str) -> Value {
        let mut sent = numbers_sent(&self.form, &[name]);
        sent.remove(name).unwrap_or(Value::Null)
    }
}

impl FormAccess for DropsEditor {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord. The
    // routes bring the numbers back within their limits.
    fn register_fields(form: &mut Forms) {
        several_ids(form, EDITED);
        for name in SHARED_TOGGLES {
            toggle(form, name);
        }
        for name in SHARED_NUMBERS.into_iter().chain([DAILY_LIMIT, MEMBER_DAYS]) {
            form.field(&NumericField::float(name));
        }
        for name in SHARED_IDS.into_iter().chain([REQUIRED_ROLE, HISTORY]) {
            form.field(&TextField::plaintext(name));
        }
        for kind in KINDS {
            for name in KIND_TOGGLES {
                toggle(form, &format!("{kind}-{name}"));
            }
            for name in KIND_NUMBERS {
                form.field(&NumericField::float(&format!("{kind}-{name}")));
            }
            form.field(&TextField::plaintext(&format!("{kind}-{KIND_CHANNEL}")));
        }
        for at in 0..MOST_ITEMS {
            form.field(&TextField::plaintext(&item_field(at, "id")));
            form.field(&NumericField::float(&item_field(at, "weight")));
        }
    }
}

impl RuniqueForm for DropsEditor {}
