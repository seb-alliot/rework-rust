//! How the server takes appeals: `POST /dashboard/{guild_id}/security/sanctions/appeals`,
//! and `…/ban-notice`, the switch of one of these settings. Written by
//! `guild::moderation::ban_appeals::change_settings`, or by the bot, which takes them all
//! when the module is turned on or off.
use runique::sea_orm::ActiveValue;
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use base_web::response::Failure;
use base_writing::sent_values::{is_truthy, number};
use entities_sanctions::ban_appeal_config::{self, ActiveModel, SanctionType, VerificationLevel};
use form_shared::{
    name_field_as,
    page_form::{
        Field, PageForm,
        Sent::{Number, Several, Toggle, Words, WordsOrNull},
        describe,
    },
    settings_parts::{ON, field_text, whole_number_field},
};

/// The sanctions a member may contest, in the order the page lists them.
const CONTESTABLE: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];
/// The levels the page offers.
const LEVELS: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];
/// The most days before another appeal.
const LONGEST_COOLDOWN: f64 = 365.0;
/// In days.
const LONGEST_WINDOW: f64 = 3650.0;

const LEVEL: &str = "appeal_verification_level";
const TYPES: &str = "appealableTypes";

#[form(
    schema = ban_appeal_config,
    fields = [
        enabled, form_id, staff_channel_id, invite_channel_id, notify_on_ban_dm,
        appeal_verification, appeal_verification_level, appeal_save_ip, appeal_save_device,
        cooldown_days, max_sanctions_per_appeal, appeal_window_days, notify_on_sanction_dm,
        exclude_issuing_moderator, notify_issuing_moderator, welcome_text, accept_message,
        deny_message
    ]
)]
pub struct AppealSettings;

impl PageForm for AppealSettings {
    const NAME: &'static str = "appeal_settings";
    const FIELDS: &'static [Field] = &[
        ("enabled", Toggle),
        ("formId", WordsOrNull),
        ("staffChannelId", WordsOrNull),
        ("inviteChannelId", WordsOrNull),
        ("notifyOnBanDM", Toggle),
        ("appealVerification", Toggle),
        ("appealVerificationLevel", Words),
        ("appealSaveIp", Toggle),
        ("appealSaveDevice", Toggle),
        ("cooldownDays", Number),
        (TYPES, Several),
        ("maxSanctionsPerAppeal", Number),
        ("appealWindowDays", Number),
        ("notifyOnSanctionDM", Toggle),
        ("excludeIssuingModerator", Toggle),
        ("notifyIssuingModerator", Toggle),
        ("welcomeText", Words),
        ("acceptMessage", Words),
        ("denyMessage", Words),
    ];
    const SENT_AS: &'static [(&'static str, &'static str)] = &[
        ("notify_on_ban_dm", "notifyOnBanDM"),
        ("notify_on_sanction_dm", "notifyOnSanctionDM"),
    ];
}

impl RuniqueForm for AppealSettings {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
        let limits = [
            ("cooldown_days", "cooldownDays", 0, LONGEST_COOLDOWN),
            ("max_sanctions_per_appeal", "maxSanctionsPerAppeal", 1, 10.0),
            ("appeal_window_days", "appealWindowDays", 0, LONGEST_WINDOW),
        ];
        for (name, sent, least, most) in limits {
            whole_number_field(form, name, least, Some(most as i64));
            name_field_as(form, name, sent);
        }
        form.field(&offering(ChoiceField::new(LEVEL), &LEVELS));
        name_field_as(form, LEVEL, "appealVerificationLevel");
        form.field(&offering(ChoiceField::new(TYPES).multiple(), &CONTESTABLE));
    }
}

fn offering(field: ChoiceField, values: &[&str]) -> ChoiceField {
    let add = |field: ChoiceField, value: &&str| field.add_choice(value, "");
    values.iter().fold(field, add)
}

fn invalid() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t("api.payload_invalid"))
}

/// The settings kept by sanction, each under `{name}-{sanction}`; null when none is.
fn by_sanction(sent: &StrMap, name: &str, read: impl Fn(&str) -> Option<Value>) -> Value {
    let kept = CONTESTABLE.iter().filter_map(|kind| {
        let value = read(sent.get(&format!("{name}-{kind}"))?)?;
        Some((ToString::to_string(kind), value))
    });
    let kept: Map<String, Value> = kept.collect();
    if kept.is_empty() {
        Value::Null
    } else {
        Value::Object(kept)
    }
}

/// `None` for a sanction left to the usual cooldown.
fn cooldown(days: f64) -> Option<Value> {
    (days >= 0.0).then(|| json!(days.round().min(LONGEST_COOLDOWN) as i32))
}

fn contestable_in(types: &Value) -> Vec<SanctionType> {
    let asked = |kind: &str| {
        let types = types.as_array();
        types.is_some_and(|types| types.iter().any(|asked| asked == kind))
    };
    CONTESTABLE
        .into_iter()
        .filter(|kind| asked(kind))
        .filter_map(|kind| kind.parse().ok())
        .collect()
}

impl AppealSettings {
    /// All the settings, as the bot takes them. `sent`: what the browser sent.
    pub fn settings(&self, sent: &StrMap) -> Value {
        let mut settings = self.body(sent);
        let cooldowns = by_sanction(sent, "cooldown", |days| {
            let days = days.trim().parse::<f64>().ok();
            days.filter(|days| days.is_finite()).and_then(cooldown)
        });
        let forms = by_sanction(sent, "form", |id| (!id.is_empty()).then(|| json!(id)));
        settings.insert("cooldownByType".to_string(), cooldowns);
        settings.insert("formIdByType".to_string(), forms);
        if sent
            .get("createDefaultForm")
            .is_some_and(|sent| sent == "true")
        {
            settings.insert("createDefaultForm".to_string(), json!(true));
        }
        Value::Object(settings)
    }

    /// Whether a ban sends the way to contest it, the only setting of its switch.
    pub fn ban_notice(&self) -> Value {
        json!({ "notifyOnBanDM": field_text(&self.form, "notify_on_ban_dm") == ON })
    }

    /// The settings `sent`, each brought back within its bounds.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let whole = |name: &str, least: f64, most: f64| {
            sent.get(name).map_or(NotSet, |value| {
                let number = number(Some(value)).unwrap_or(0.0);
                Set(number.round().clamp(least, most) as i32)
            })
        };
        let is_on = |name: &str| sent.get(name).map_or(NotSet, |value| Set(is_truthy(value)));
        let switch = |name: &str| match sent.get(name) {
            None => Ok(NotSet),
            Some(Value::Bool(on)) => Ok(Set(*on)),
            Some(_) => Err(invalid()),
        };
        let text = |name: &str| match sent.get(name) {
            None => Ok(NotSet),
            Some(Value::Null) => Ok(Set(None)),
            Some(Value::String(text)) => Ok(Set(Some(text.clone()))),
            Some(_) => Err(invalid()),
        };
        let level = match sent.get("appealVerificationLevel") {
            None => NotSet,
            Some(level) => level
                .as_str()
                .and_then(|level| level.parse::<VerificationLevel>().ok())
                .map(Set)
                .ok_or_else(invalid)?,
        };
        let form_id = match text("formId")? {
            ActiveValue::Set(id) => Set(id.filter(|id| !id.is_empty())),
            _ => NotSet,
        };
        // What is set for some of the sanctions only.
        let by_type = |name: &str, read: fn(&Value) -> Option<Value>| {
            sent.get(name).map_or(NotSet, |sent| {
                let known = CONTESTABLE
                    .into_iter()
                    .filter_map(|kind| Some((kind.to_string(), read(sent.get(kind)?)?)));
                let known: Map<String, Value> = known.collect();
                Set((!known.is_empty()).then_some(Value::Object(known)))
            })
        };

        Ok(ActiveModel {
            form_id,
            staff_channel_id: text("staffChannelId")?,
            invite_channel_id: text("inviteChannelId")?,
            cooldown_days: whole("cooldownDays", 0.0, LONGEST_COOLDOWN),
            welcome_text: text("welcomeText")?,
            accept_message: text("acceptMessage")?,
            deny_message: text("denyMessage")?,
            notify_on_ban_dm: switch("notifyOnBanDM")?,
            appeal_verification: switch("appealVerification")?,
            appeal_save_ip: switch("appealSaveIp")?,
            appeal_save_device: switch("appealSaveDevice")?,
            appeal_verification_level: level,
            appealable_types: sent
                .get(TYPES)
                .map_or(NotSet, |types| Set(Some(contestable_in(types)))),
            // One at least.
            max_sanctions_per_appeal: whole("maxSanctionsPerAppeal", 1.0, 10.0),
            // None for a sanction of any age.
            appeal_window_days: sent.get("appealWindowDays").map_or(NotSet, |days| {
                let days = number(Some(days)).filter(|days| *days > 0.0);
                Set(days.map(|days| days.round().min(LONGEST_WINDOW) as i32))
            }),
            cooldown_by_type: by_type("cooldownByType", |days| {
                number(Some(days)).and_then(cooldown)
            }),
            form_id_by_type: by_type("formIdByType", |form| {
                let form = form.as_str()?.trim();
                (!form.is_empty()).then(|| json!(form))
            }),
            notify_on_sanction_dm: is_on("notifyOnSanctionDM"),
            exclude_issuing_moderator: is_on("excludeIssuingModerator"),
            notify_issuing_moderator: is_on("notifyIssuingModerator"),
            ..Default::default()
        })
    }
}
