//! The settings of the contests and the name they are kept under:
//! `/dashboard/{guild_id}/giveaways/settings/save`, and the `apply` and `rename` of
//! `/dashboard/{guild_id}/giveaways/saved/{preset_id}`. All but the name goes in the column
//! `settings`, once the bot applied it (`PUT /giveaways/config`), which holds its limits;
//! `guild::giveaways::saved_settings` writes the rest.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::announcement_look::{LOOK, as_written};
use base_web::response::Failure;
use base_writing::sent_values::{length, text};
use entities_community_life::giveaway_config_preset;
use form_shared::{
    leave_labels_to_page,
    sent_columns::as_typed,
    settings_parts::{
        ON, field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent,
    },
};

const LONGEST_NAME: usize = 80;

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
const TOGGLES: [&str; 5] = [
    "blockLinkedAccounts",
    "clanBonusEnabled",
    "showBonusRoles",
    "showParticipantCount",
    "showParticipantsButton",
];
const CHANNEL: &str = "defaultChannelId";
/// The roles with more chances, in their order. Each has its `bonus_weight_field`.
const BONUS: &str = "bonusRole";
const WITH_TEMPLATE: &str = "withTemplate";

#[form(schema = giveaway_config_preset, fields = [name])]
pub struct SavedConfiguration;

fn bonus_weight_field(role_id: &str) -> String {
    format!("bonus_weight_{role_id}")
}

/// The name of the field in which saved settings are renamed.
pub fn renamed_field(preset_id: &str) -> String {
    format!("renamed_{preset_id}")
}

impl SavedConfiguration {
    pub const NAME: &'static str = "contest_settings";

    /// The name `sent` gives to saved settings, checked.
    pub fn name_in(sent: &Value) -> Result<&str, Failure> {
        let name = text(sent.get("name"));
        if name.is_empty() || length(name) > LONGEST_NAME {
            let why = t("api.giveaway_saved_settings_name_invalid");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        Ok(name)
    }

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

    /// Empty, one is found for them.
    pub fn name(&self) -> &str {
        field_text(&self.form, "name")
    }

    /// The saved settings to write over, if any.
    pub fn over_preset(&self) -> Option<&str> {
        Some(field_text(&self.form, "over")).filter(|id| !id.is_empty())
    }

    pub fn with_template(&self) -> bool {
        field_text(&self.form, WITH_TEMPLATE) == ON
    }

    /// The name under which what is replaced is kept; empty when it already is.
    pub fn backup(&self) -> &str {
        field_text(&self.form, "backup")
    }
}

impl RuniqueForm for SavedConfiguration {
    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn customize(form: &mut Forms) {
        as_typed(form, &LOOK);
        as_typed(form, &ANSWERS);
        as_typed(form, &NUMBERS);
        as_typed(form, &[CHANNEL, "name", "over", "backup"]);
        for name in ROLES.into_iter().chain([BONUS]) {
            several_ids(form, name);
        }
        for name in TOGGLES.into_iter().chain([WITH_TEMPLATE]) {
            toggle(form, name);
        }
        leave_labels_to_page(form);
    }
}
