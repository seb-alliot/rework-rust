//! The forms of `/dashboard/{guild_id}/giveaways`, under the names the bot and
//! `guild::giveaways` read, which hold their limits.
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{self, Map, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    ON, id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent, written,
};

/// The look of an announcement, which a contest may keep for itself.
pub const LOOK: [&str; 12] = [
    "embedColorActive",
    "embedColorPending",
    "embedColorEnded",
    "embedColorValidated",
    "titleTemplate",
    "descriptionTemplate",
    "footerTemplate",
    "thumbnailUrl",
    "imageUrl",
    "joinButtonLabel",
    "joinButtonEmoji",
    "joinButtonStyle",
];
/// What the bot answers, which only the server decides.
const ANSWERS: [&str; 10] = [
    "announceWinnersTemplate",
    "announceNoWinnerTemplate",
    "joinReplyTemplate",
    "leaveReplyTemplate",
    "deniedBlockedTemplate",
    "deniedRequiredTemplate",
    "deniedAccountAgeTemplate",
    "deniedMemberAgeTemplate",
    "deniedLevelTemplate",
    "deniedLinkedTemplate",
];
const PICTURES: [&str; 2] = ["thumbnailUrl", "imageUrl"];
const ROLES: [&str; 3] = ["managerRoleIds", "requiredRoleIds", "blockedRoleIds"];
const NUMBERS: [&str; 4] = [
    "minAccountAgeDays",
    "minMemberAgeDays",
    "minLevel",
    "clanBonusWeight",
];
const TOGGLES: [&str; 3] = ["blockLinkedAccounts", "clanBonusEnabled", "showBonusRoles"];
const CHANNEL: &str = "defaultChannelId";
/// The roles with more chances, in their order. Each has its `bonus_weight_field`.
const BONUS: &str = "bonusRole";

const CONTEST_TEXTS: [&str; 12] = [
    "name",
    "prize",
    "description",
    "channelId",
    "rpgItemId",
    "durationUnit",
    "endMode",
    "endsAt",
    "conditions",
    "lookSource",
    "winnerCount",
    "durationValue",
];
const REWARDS: [&str; 2] = ["rpgXp", "rpgCoins"];
const CONTEST_TOGGLES: [&str; 4] = [
    "needValidation",
    "createDiscordEvent",
    "ignoreBonuses",
    "useRewards",
];
const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

/// The window a contest is launched from, or kept under a name.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ContestWindow {
    pub form: Forms,
}

/// The settings of the contests, with the name they are saved under.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ContestSettings {
    pub form: Forms,
}

/// When a contest ends.
pub enum Ending {
    /// So many minutes after it is launched.
    After(i64),
    /// At a time on the clock of the browser; `None` when it can't be read.
    At(Option<NaiveDateTime>),
}

fn bonus_weight_field(role_id: &str) -> String {
    format!("bonus_weight_{role_id}")
}

/// The name of the field in which saved settings are renamed.
pub fn renamed_field(preset_id: &str) -> String {
    format!("renamed_{preset_id}")
}

/// What was written, its spaces included.
fn as_written<'a>(form: &'a Forms, name: &str) -> &'a str {
    let field = form.fields().get(name);
    field.map(|field| field.value()).unwrap_or_default()
}

fn look_written(form: &Forms) -> Map<String, Value> {
    LOOK.iter()
        .map(|name| (ToString::to_string(&name), json!(as_written(form, name))))
        .collect()
}

impl ContestWindow {
    pub const NAME: &'static str = "contest_window";

    pub fn ending(&self) -> Ending {
        if written(&self.form, "endMode") == "date" {
            let at = written(&self.form, "endsAt");
            // Browsers may add the seconds.
            let at = at.get(..16).unwrap_or(at);
            return Ending::At(NaiveDateTime::parse_from_str(at, FIELD_TIME).ok());
        }
        let count = written(&self.form, "durationValue").parse::<i64>().ok();
        let unit = match written(&self.form, "durationUnit") {
            "days" => 1_440,
            "hours" => 60,
            _ => 1,
        };
        Ending::After(
            count
                .filter(|count| *count != 0)
                .unwrap_or(1)
                .saturating_mul(unit),
        )
    }

    /// The name of the template; empty, one is found for it.
    pub fn name(&self) -> &str {
        written(&self.form, "name")
    }

    /// `POST /giveaways`. `of_the_bot`: the look the bot has without settings.
    pub fn contest(&self, minutes: i64, of_the_bot: &Value) -> Value {
        let mut contest = self.shared(minutes, of_the_bot);
        // Always there, even empty: the bot would otherwise take an inherited one.
        contest.insert(
            "description".into(),
            json!(as_written(&self.form, "description")),
        );
        contest.insert("channelId".into(), json!(written(&self.form, "channelId")));
        Value::Object(contest)
    }

    /// `/giveaways/templates`. No item is `null` there, and an empty text above.
    pub fn template(&self, name: &str, minutes: i64, of_the_bot: &Value) -> Value {
        let mut template = self.shared(minutes, of_the_bot);
        template.insert("name".into(), json!(name));
        for name in ["description", "channelId"] {
            template.insert(name.into(), id_sent(&self.form, name));
        }
        if template["rpgItemId"] == "" {
            template.insert("rpgItemId".into(), Value::Null);
        }
        Value::Object(template)
    }

    fn shared(&self, minutes: i64, of_the_bot: &Value) -> Map<String, Value> {
        let form = &self.form;
        let mut sent = numbers_sent(form, &["winnerCount"]);
        let rewarded = written(form, "useRewards") == ON;
        let mut rewards = numbers_sent(form, &REWARDS);
        for name in REWARDS {
            let given = rewards.remove(name).filter(|_| rewarded);
            sent.insert(name.to_string(), given.unwrap_or(json!(0)));
        }
        let item = if rewarded {
            written(form, "rpgItemId")
        } else {
            ""
        };
        sent.insert("rpgItemId".to_string(), json!(item));
        sent.insert("prize".to_string(), json!(written(form, "prize")));
        sent.insert("durationMinutes".to_string(), json!(minutes));
        let conditions = serde_json::from_str::<Value>(written(form, "conditions")).ok();
        sent.insert(
            "conditions".to_string(),
            json!(conditions.unwrap_or(json!([]))),
        );
        sent.extend(toggles_sent(form, &CONTEST_TOGGLES[..3]));
        sent.insert("styleOverrides".to_string(), self.look(of_the_bot));
        sent
    }

    /// A plain announcement keeps the whole look of the bot and not nothing: the
    /// settings of the server lie under what a contest keeps.
    fn look(&self, of_the_bot: &Value) -> Value {
        match written(&self.form, "lookSource") {
            "server" => json!({}),
            "custom" => Value::Object(look_written(&self.form)),
            _ => {
                let look = LOOK.iter();
                let look = look.map(|name| (ToString::to_string(&name), of_the_bot[*name].clone()));
                Value::Object(look.collect())
            }
        }
    }
}

impl ContestSettings {
    pub const NAME: &'static str = "contest_settings";

    /// What the form holds, over the settings the server has. `sent`: all of it, with
    /// a weight for each role.
    pub fn over(&self, saved: &Value, sent: &StrMap) -> Value {
        let form = &self.form;
        let mut settings = saved.as_object().cloned().unwrap_or_default();
        settings.extend(toggles_sent(form, &TOGGLES));
        settings.insert(CHANNEL.to_string(), id_sent(form, CHANNEL));
        for name in ROLES {
            settings.insert(name.to_string(), json!(ids_sent(form, name)));
        }
        let mut numbers = numbers_sent(form, &NUMBERS);
        for name in NUMBERS {
            let number = numbers.remove(name).unwrap_or(Value::Null);
            settings.insert(name.to_string(), number);
        }
        for name in LOOK.into_iter().chain(ANSWERS) {
            let value = as_written(form, name);
            let before = &saved[name];
            // A colour field writes its own way: left as it was, it stays as the
            // server wrote it. A picture never set stays unset.
            let is_same = name.starts_with("embedColor")
                && before
                    .as_str()
                    .is_some_and(|before| before.eq_ignore_ascii_case(value));
            let is_unset = PICTURES.contains(&name) && value.is_empty() && before.is_null();
            if !is_same && !is_unset {
                settings.insert(name.to_string(), json!(value));
            }
        }
        let entries: Vec<Value> = ids_sent(form, BONUS)
            .into_iter()
            .map(|role| {
                let weight = sent.get(&bonus_weight_field(&role));
                let weight = weight.and_then(|weight| weight.trim().parse::<i64>().ok());
                json!({ "roleId": role, "weight": weight })
            })
            .collect();
        settings.insert("bonusEntries".to_string(), json!(entries));
        Value::Object(settings)
    }

    pub fn name(&self) -> &str {
        written(&self.form, "name")
    }

    /// The saved settings to write over, if any.
    pub fn over_preset(&self) -> Option<&str> {
        Some(written(&self.form, "over")).filter(|id| !id.is_empty())
    }

    pub fn with_template(&self) -> bool {
        written(&self.form, "withTemplate") == ON
    }

    /// The name under which what is replaced is kept; empty when it already is.
    pub fn backup(&self) -> &str {
        written(&self.form, "backup")
    }
}

impl FormAccess for ContestWindow {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in CONTEST_TEXTS.into_iter().chain(REWARDS).chain(LOOK) {
            form.field(&TextField::plaintext(name));
        }
        for name in CONTEST_TOGGLES {
            toggle(form, name);
        }
    }
}

impl FormAccess for ContestSettings {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in LOOK.into_iter().chain(ANSWERS).chain(NUMBERS) {
            form.field(&TextField::plaintext(name));
        }
        for name in [CHANNEL, "name", "over", "backup"] {
            form.field(&TextField::plaintext(name));
        }
        for name in ROLES.into_iter().chain([BONUS]) {
            several_ids(form, name);
        }
        for name in TOGGLES.into_iter().chain(["withTemplate"]) {
            toggle(form, name);
        }
    }
}

impl RuniqueForm for ContestWindow {}
impl RuniqueForm for ContestSettings {}
