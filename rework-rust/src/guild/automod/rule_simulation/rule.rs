//! The rule to try, as the page describes it.
// Bot: ruleSimulation.ts, `parseSimulatedRule`.
use runique::{
    prelude::{serde_json::Value, *},
    regex::RegexBuilder,
    translation::{t, tf},
};

use base_web::response::Failure;
use base_writing::sent_values::{clamped, length};

const MOST_ITEMS: usize = 1000;
const LONGEST_ITEM: usize = 200;
const LONGEST_PATTERN: usize = 300;

/// A repetition of a repetition: the bot refuses them, an expression of the kind can take
/// it minutes.
static NESTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\((?:[^()\\]|\\.)*[+*}](?:[^()\\]|\\.)*\)\s*[+*{]")
        .expect("the pattern of the nested repetitions is valid")
});

pub enum Rule {
    Spam {
        limit: usize,
        interval_seconds: i64,
    },
    Links {
        whitelist: Vec<String>,
    },
    Caps {
        threshold_percent: i32,
        min_length: usize,
    },
    Emojis {
        limit: usize,
    },
    Mentions {
        limit: usize,
    },
    Everyone,
    Keywords {
        keywords: Vec<String>,
        allowed: Vec<String>,
    },
    Expression(Regex),
}

impl Rule {
    pub fn read(sent: &Value) -> Result<Self, Failure> {
        let whole = |name: &str, least: i32, most: i32, usual: i32| {
            let number = clamped(sent.get(name), least..=most, usual);
            usize::try_from(number).unwrap_or_default()
        };
        let list = |name: &str| listed(sent.get(name));
        Ok(match sent.get("kind").and_then(Value::as_str) {
            Some("spam") => Self::Spam {
                limit: whole("limit", 2, 50, 5),
                interval_seconds: clamped(sent.get("intervalSeconds"), 1..=60, 5).into(),
            },
            Some("links") => Self::Links {
                whitelist: list("whitelist"),
            },
            Some("caps") => Self::Caps {
                threshold_percent: clamped(sent.get("thresholdPercent"), 20..=100, 80),
                min_length: whole("minLength", 1, 200, 10),
            },
            Some("emojis") => Self::Emojis {
                limit: whole("limit", 1, 100, 10),
            },
            Some("mentions") => Self::Mentions {
                limit: whole("limit", 1, 100, 5),
            },
            Some("everyone") => Self::Everyone,
            Some("keywords") => {
                let keywords = list("keywords");
                if keywords.is_empty() {
                    return Err(refused(&t("api.sim_no_word")));
                }
                Self::Keywords {
                    keywords,
                    allowed: list("allowList"),
                }
            }
            Some("regex") => Self::Expression(expression(sent.get("pattern"))?),
            _ => return Err(refused(&t("api.sim_rule_unknown"))),
        })
    }

    /// Whether the past messages lack something the bot knows live: the roles mentioned,
    /// who may mention everybody, the messages left out of the history.
    pub fn is_approximate(&self) -> bool {
        matches!(
            self,
            Self::Mentions { .. } | Self::Everyone | Self::Spam { .. }
        )
    }
}

/// Whether the rule looks for scams: the bot plays those itself, their addresses are in
/// its memory.
pub fn is_about_scams(sent: Option<&Value>) -> bool {
    let kind = sent.and_then(|rule| rule.get("kind"));
    kind.and_then(Value::as_str) == Some("scam")
}

/// The expression as Discord reads one, which has the rules of this very library.
fn expression(sent: Option<&Value>) -> Result<Regex, Failure> {
    let written = sent.and_then(Value::as_str).unwrap_or_default();
    if written.is_empty() {
        return Err(refused(&t("api.sim_no_expression")));
    }
    if length(written) > LONGEST_PATTERN {
        let most = LONGEST_PATTERN.to_string();
        return Err(refused(&tf("api.sim_expression_too_long", &[&most])));
    }
    if NESTED.is_match(written) {
        return Err(refused(&t("api.sim_expression_nested")));
    }
    let read = RegexBuilder::new(written).case_insensitive(true).build();
    read.map_err(|error| {
        // The last line says why, under a drawing of where.
        let said = error.to_string();
        let why = said.lines().last().unwrap_or_default();
        let why = why.trim_start_matches("error: ");
        refused(&tf("api.sim_expression_invalid", &[why]))
    })
}

fn listed(sent: Option<&Value>) -> Vec<String> {
    let items = sent.and_then(Value::as_array).into_iter().flatten();
    let items = items.filter_map(Value::as_str).map(str::trim);
    let items = items.filter(|item| !item.is_empty() && length(item) <= LONGEST_ITEM);
    items.take(MOST_ITEMS).map(str::to_lowercase).collect()
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}
