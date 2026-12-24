//! What the forms of the page hold, by their part. A detection turned off only sends
//! its switch: its body is turned off in the page.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::labels::{actions, lasts};
use crate::formulaires::security::{Kind, Setting, Written};

/// The lists followed when none is picked.
const USUAL_CATEGORIES: [&str; 3] = ["HATE", "ANTISEMITISM", "EXTREMISM"];

/// How long a wave can block its tag, in hours.
pub const BLOCK_HOURS: [i64; 5] = [0, 6, 24, 72, 168];

/// The wave presets: their label, what they say, then the arrivals and the seconds
/// they count.
pub const WAVE_PRESETS: [(&str, &str, &str, i64, i64); 3] = [
    ("SOFT", "tam_preset_soft", "8 / 1 min", 8, 60),
    ("NORMAL", "tam_preset_normal", "5 / 2 min", 5, 120),
    ("STRICT", "tam_preset_strict", "3 / 5 min", 3, 300),
];

pub fn setting(name: &str, kind: Kind) -> Setting {
    Setting {
        name: name.to_string(),
        kind,
    }
}

pub fn one_of<const N: usize>(name: &str, values: [&str; N]) -> Setting {
    let values = values.map(str::to_string).to_vec();
    setting(name, Kind::Choice(values, Written::Text))
}

/// Minutes: the longest is brought back within its limit when it is written.
pub fn minutes(name: &str) -> Setting {
    whole(name, 1, i64::from(i32::MAX))
}

fn whole(name: &str, min: i64, max: i64) -> Setting {
    setting(name, Kind::Whole { min, max })
}

/// The actions a detection can take: neither a role nor a ticket.
pub fn is_for_detections(action: &str) -> bool {
    action != "ROLE" && action != "TICKET"
}

/// An action and how long it lasts, when it does.
fn action(name: &str, duration: &str, sent: &StrMap) -> Vec<Setting> {
    let offered = actions(is_for_detections);
    let offered = offered.iter().map(|action| action.value.to_string());
    let mut asked = vec![setting(
        name,
        Kind::Choice(offered.collect(), Written::Text),
    )];
    if !duration.is_empty() && sent.get(name).is_some_and(|action| lasts(action)) {
        asked.push(minutes(duration));
    }
    asked
}

/// The settings the form `part` sent; `None` when there is no such part.
pub fn settings_of(part: &str, sent: &StrMap) -> Option<Vec<Setting>> {
    let switch = |name: &str| setting(name, Kind::Switch);
    let detection = |name: &str, body: Vec<Setting>| {
        let mut asked = vec![switch(name)];
        if sent.contains_key(name) {
            asked.extend(body);
        }
        asked
    };
    Some(match part {
        "state" => vec![switch("enabled"), switch("testMode")],
        "watched" => vec![
            switch("onJoin"),
            switch("onTagChange"),
            setting("alertChannelId", Kind::Text),
            setting("exemptRoleIds", Kind::List(None)),
        ],
        "wave" => {
            let mut body = action("waveAction", "waveDurationMin", sent);
            body.push(one_of("waveMode", ["ADAPTIVE", "FIXED"]));
            if sent.get("waveMode").is_some_and(|mode| mode == "FIXED") {
                body.push(whole("waveThreshold", 2, 100));
                body.push(whole("waveWindowSec", 10, 3600));
            }
            let hours = BLOCK_HOURS.map(|hours| hours.to_string()).to_vec();
            body.push(setting(
                "waveBlockHours",
                Kind::Choice(hours, Written::Number),
            ));
            body.push(switch("waveReportFleet"));
            detection("waveEnabled", body)
        }
        "adoption" => {
            let mut body = action("massAdoptAction", "", sent);
            body.push(whole("massAdoptThreshold", 2, 100));
            body.push(whole("massAdoptWindowMin", 1, 1440));
            detection("massAdoptEnabled", body)
        }
        "new-accounts" => {
            let mut body = action("newAccountAction", "newAccountDurationMin", sent);
            body.push(whole("newAccountDays", 1, 365));
            body.push(one_of("newAccountScope", ["UNKNOWN", "ANY"]));
            detection("newAccountEnabled", body)
        }
        "impersonation" => detection(
            "impersonationEnabled",
            action("impersonationAction", "impersonationDurationMin", sent),
        ),
        "shared-list" => detection(
            "sharedListEnabled",
            action("sharedListAction", "sharedListDurationMin", sent),
        ),
        "allowlist" => detection(
            "allowlistOnly",
            action("allowlistAction", "allowlistDurationMin", sent),
        ),
        // Its switch only shows the lists: none is followed once it is off.
        "kept-lists" => {
            let mut asked = vec![setting("presetCategories", Kind::List(None))];
            if sent.contains_key("presetOn") {
                asked.extend(action("presetAction", "presetDurationMin", sent));
                asked.push(setting("presetExcluded", Kind::Text));
            }
            asked
        }
        _ => return None,
    })
}

/// `written` as the settings take it: no channel is null, the tags are a list, and
/// the usual lists are followed when they are turned on with none picked.
pub fn completed(mut written: Map<String, Value>, sent: &StrMap) -> Map<String, Value> {
    if let Some(channel) = written.get_mut("alertChannelId")
        && channel.as_str().is_some_and(str::is_empty)
    {
        *channel = Value::Null;
    }
    if let Some(tags) = written.get_mut("presetExcluded") {
        *tags = json!(tags_in(tags.as_str().unwrap_or_default()));
    }
    if sent.contains_key("presetOn")
        && let Some(categories) = written.get_mut("presetCategories")
        && categories.as_array().is_some_and(Vec::is_empty)
    {
        *categories = json!(USUAL_CATEGORIES);
    }
    written
}

/// The tags of a text, separated by spaces, commas or semicolons.
pub fn tags_in(text: &str) -> Vec<String> {
    let entries = text.split(|letter: char| letter.is_whitespace() || ",;".contains(letter));
    let mut tags: Vec<String> = Vec::new();
    for tag in entries.map(str::to_uppercase).filter(|tag| !tag.is_empty()) {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// What the templates that save at once write.
pub fn template_settings(template: &str) -> Option<Value> {
    Some(match template {
        "wave" => json!({
            "enabled": true, "waveEnabled": true, "waveMode": "ADAPTIVE", "wavePreset": "NORMAL",
            "waveAction": "JAIL", "waveBlockHours": 24, "waveReportFleet": true,
        }),
        "shared" => {
            json!({ "enabled": true, "sharedListEnabled": true, "sharedListAction": "JAIL" })
        }
        "mine" => json!({
            "enabled": true, "impersonationEnabled": true, "impersonationAction": "JAIL",
        }),
        "young" => json!({
            "enabled": true, "newAccountEnabled": true, "newAccountDays": 7,
            "newAccountAction": "ALERT",
        }),
        _ => return None,
    })
}

pub fn wave_preset_settings(preset: &str) -> Option<Value> {
    let (name, _, _, count, seconds) = WAVE_PRESETS
        .into_iter()
        .find(|(name, ..)| *name == preset)?;
    Some(json!({ "wavePreset": name, "waveThreshold": count, "waveWindowSec": seconds }))
}
