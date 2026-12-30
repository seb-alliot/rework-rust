//! Who may enter a draw: the conditions a draw or a template stores, read
//! again as `normalizeConditions` of the bot's `giveawayConditions.ts` does.
//! A condition that can't be used is left out rather than failing at the
//! click.
use std::borrow::Cow;

use runique::prelude::{Serialize, serde_json::Value};

use base_writing::sent_values::length;

const MOST_CONDITIONS: usize = 15;
const MOST_ROLES: usize = 25;
const MOST_DAYS: i64 = 3650;
const MOST_COUNTED: i64 = 10_000_000;
const MOST_OWNED: i64 = 2_000_000_000;
pub(crate) const LONGEST_TEXT: usize = 64;
const PERIODS: [&str; 4] = ["total", "7d", "30d", "since_start"];

/// 15 to 25 digits.
fn is_identifier(id: &str) -> bool {
    (15..=25).contains(&id.len()) && id.bytes().all(|digit| digit.is_ascii_digit())
}

/// A text of 64 letters at most, without the spaces around it.
fn text_in(sent: Option<&Value>) -> Option<&str> {
    let text = sent?.as_str()?.trim();
    (!text.is_empty() && length(text) <= LONGEST_TEXT).then_some(text)
}

/// The roles named, each once: 1 to 25.
fn roles_in(sent: Option<&Value>) -> Option<Vec<&str>> {
    let mut roles: Vec<&str> = Vec::new();
    for role in sent?.as_array()?.iter().filter_map(Value::as_str) {
        if is_identifier(role) && !roles.contains(&role) {
            roles.push(role);
        }
    }
    (1..=MOST_ROLES).contains(&roles.len()).then_some(roles)
}

/// A whole number from 1 to `highest`, sent as a number.
fn whole_in(sent: Option<&Value>, highest: i64) -> Option<i64> {
    let number = sent?.as_f64()?;
    (number.fract() == 0.0 && (1.0..=highest as f64).contains(&number)).then_some(number as i64)
}

/// A condition, with only the settings its kind has.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryCondition<'a> {
    #[serde(rename = "type")]
    pub(crate) kind: &'a str,
    /// The same group: one of its conditions is enough.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) role_ids: Option<Vec<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) days: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) period: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) guild_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) guild_name: Option<Cow<'a, str>>,
}

/// The conditions `/giveaway start` adds. A number out of its limits is brought back
/// within them: stored as it is, the condition would be left out at the click.
impl<'a> EntryCondition<'a> {
    pub fn role(role_id: &'a str) -> Self {
        Self {
            kind: "roles_any",
            role_ids: Some(vec![role_id]),
            ..Self::default()
        }
    }

    pub fn level(least: i64) -> Self {
        Self {
            kind: "level",
            min: Some(least.clamp(1, MOST_OWNED)),
            ..Self::default()
        }
    }

    pub fn messages(least: i64) -> Self {
        Self {
            kind: "messages",
            min: Some(least.clamp(1, MOST_COUNTED)),
            period: Some("total"),
            ..Self::default()
        }
    }

    pub fn account_age(days: i64) -> Self {
        Self::age("account_age", days)
    }

    pub fn member_age(days: i64) -> Self {
        Self::age("member_age", days)
    }

    fn age(kind: &'static str, days: i64) -> Self {
        Self {
            kind,
            days: Some(days.clamp(1, MOST_DAYS)),
            ..Self::default()
        }
    }

    pub fn topgg_vote() -> Self {
        Self {
            kind: "topgg_vote",
            ..Self::default()
        }
    }
}

fn usable_condition(sent: &Value) -> Option<EntryCondition<'_>> {
    let kind = sent.as_object()?.get("type")?.as_str()?;
    let of = |name: &str| sent.get(name);
    let one_of =
        |name: &str, known: &[&str]| of(name)?.as_str().filter(|text| known.contains(text));
    let mut kept = EntryCondition {
        kind,
        group: text_in(of("group")),
        ..Default::default()
    };
    match kind {
        "roles_all" | "roles_any" | "roles_none" => {
            kept.role_ids = Some(roles_in(of("roleIds"))?);
        }
        "account_age" | "member_age" => kept.days = Some(whole_in(of("days"), MOST_DAYS)?),
        "booster" => kept.mode = Some(one_of("mode", &["required", "excluded"])?),
        "avatar" | "banner" | "server_tag" | "topgg_vote" => {}
        "nickname_contains" | "status_contains" => kept.text = Some(text_in(of("text"))?),
        "messages" | "voice_minutes" => {
            kept.min = Some(whole_in(of("min"), MOST_COUNTED)?);
            kept.period = Some(one_of("period", &PERIODS)?);
        }
        "invites" | "level" | "xp" | "coins" | "reputation" => {
            kept.min = Some(whole_in(of("min"), MOST_OWNED)?);
        }
        "in_guild" => {
            let guild_id = of("guildId")?.as_str().filter(|id| is_identifier(id))?;
            kept.guild_id = Some(guild_id);
            kept.guild_name = text_in(of("guildName")).map(Cow::Borrowed);
        }
        _ => return None,
    }
    Some(kept)
}

/// The conditions sent, and how many of them can't be used: too many, or badly
/// filled in. What isn't a list counts for one.
pub(super) fn usable_conditions(sent: &Value) -> (Vec<EntryCondition<'_>>, usize) {
    let conditions = usable(sent);
    let count = match sent {
        Value::Null => 0,
        sent => sent.as_array().map_or(1, Vec::len),
    };
    let refused = count - conditions.len();
    (conditions, refused)
}

/// The conditions stored that can be used, 15 at most; none for what isn't a
/// list.
pub(super) fn usable(stored: &Value) -> Vec<EntryCondition<'_>> {
    stored
        .as_array()
        .map(|list| {
            list.iter()
                .take(MOST_CONDITIONS)
                .filter_map(usable_condition)
                .collect()
        })
        .unwrap_or_default()
}
