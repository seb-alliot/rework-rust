//! The versions of the welcome a test compares: two to four, the first being
//! the control the others are measured against.
use runique::{
    prelude::{Serialize, StatusCode, serde_json::Value},
    translation::t,
};

use base_web::response::Failure;
use base_writing::sent_values::cut_text;

const KEYS: [&str; 4] = ["A", "B", "C", "D"];
const LONGEST_NAME: usize = 40;
/// What Discord accepts in a message.
const LONGEST_MESSAGE: usize = 2000;
const USUAL_WEIGHT: i64 = 50;
const HEAVIEST: f64 = 100.0;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub key: &'static str,
    pub name: String,
    /// Its share of the newcomers, against the weights of the others.
    pub weight: i64,
    /// Its welcome message; `None` keeps the one of the settings.
    pub message: Option<String>,
    /// The welcome card; `None` follows the settings.
    pub image_enabled: Option<bool>,
    /// `false` turns the welcome thread off for this version; `None` follows
    /// the settings.
    pub thread_enabled: Option<bool>,
}

/// Reads the versions sent, or kept in a test. Refuses anything but two to
/// four of them; what is missing in one takes its usual value.
pub fn read(sent: Option<&Value>) -> Result<Vec<Version>, Failure> {
    let sent = sent
        .and_then(Value::as_array)
        .filter(|sent| (2..=KEYS.len()).contains(&sent.len()))
        .ok_or_else(|| {
            Failure::refused(StatusCode::BAD_REQUEST, &t("bot.x6_wexp_variants_range"))
        })?;
    Ok(KEYS.into_iter().zip(sent).map(version).collect())
}

fn version((key, sent): (&'static str, &Value)) -> Version {
    let written = |field: &str, longest: usize| {
        let text = sent.get(field)?.as_str()?.trim();
        (!text.is_empty()).then(|| cut_text(text, longest).to_string())
    };
    Version {
        key,
        name: written("name", LONGEST_NAME).unwrap_or_else(|| format!("Version {key}")),
        weight: weight_in(sent.get("weight")),
        message: written("message", LONGEST_MESSAGE),
        image_enabled: sent.get("imageEnabled").and_then(Value::as_bool),
        thread_enabled: (sent.get("threadEnabled") == Some(&Value::Bool(false))).then_some(false),
    }
}

/// A whole weight from 1 to 100, the usual one for anything else.
fn weight_in(sent: Option<&Value>) -> i64 {
    let weight = match sent {
        Some(Value::Number(weight)) => weight.as_f64(),
        Some(Value::String(weight)) => weight.trim().parse().ok(),
        Some(Value::Bool(true)) => Some(1.0),
        _ => None,
    };
    match weight.map(f64::trunc) {
        Some(weight) if weight.is_finite() && weight > 0.0 => weight.min(HEAVIEST) as i64,
        _ => USUAL_WEIGHT,
    }
}
