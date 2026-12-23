//! `/admin/activation`: the codes that open Kotbo to a server, and making one,
//! as `admin/Activation.svelte`. `activation.js` works the form out.
use runique::prelude::*;

use super::{console::Console, figures::ZONE, searched_list::ListTools, visit::Visit};
use crate::{
    administration::activation_codes,
    pages::dashboard::shared::{
        form_choices::SelectOption,
        local_dates::{DatedText, LocalDate, Written},
        route_answers::read_long_answer_or_say,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/administration/activation.html";
const PATH: &str = "/admin/activation";
const PERMANENT: &str = "PERMANENT";
const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

/// The accesses a code gives, and their names.
const KINDS: [(&str, &str); 3] = [
    (PERMANENT, "cns_access_permanent"),
    ("TRIAL", "cns_access_trial"),
    ("SUBSCRIPTION", "cns_access_subscription"),
];

/// A unit of the form, its name, and the usual lengths in it.
const UNITS: [(&str, &str, [u32; 3]); 3] = [
    ("minute", "cns_codes_minutes", [15, 30, 60]),
    ("hour", "cns_codes_hours", [1, 6, 24]),
    ("day", "cns_codes_days", [7, 15, 30]),
];
const USUAL_UNIT: &str = "day";

const TEXTS: &[&str] = &[
    "aact_code_deleted",
    "aact_code_generated",
    "aact_code_generated_duration",
    "aact_duration_invalid",
    "cns_access_type",
    "cns_actions",
    "cns_codes_access",
    "cns_codes_available",
    "cns_codes_code",
    "cns_codes_copy",
    "cns_codes_disabled",
    "cns_codes_length",
    "cns_codes_limited_about",
    "cns_codes_load_failed",
    "cns_codes_none",
    "cns_codes_none_desc",
    "cns_codes_none_found",
    "cns_codes_none_found_desc",
    "cns_codes_note",
    "cns_codes_note_ph",
    "cns_codes_permanent_about",
    "cns_codes_unit",
    "cns_col_server",
    "cns_generate_code",
    "pf_copied",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Code {
    id: String,
    code: String,
    is_active: bool,
    used_by_guild_id: Option<String>,
    guild_name: Option<String>,
    access_type: String,
    duration_minutes: Option<i64>,
    label: Option<String>,
    access_expires_at: Option<DateTime<Utc>>,
    access_expired_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Free,
    Used,
    Off,
}

/// What `pages/administration/activation.html` shows.
#[derive(Serialize)]
struct CodesPage {
    /// Why there is no list.
    failure: Option<String>,
    kinds: Vec<SelectOption>,
    units: Vec<SelectOption>,
    presets: Vec<Presets>,
    tools: ListTools,
    rows: Vec<Row>,
    text: Texts,
}

/// The usual lengths, shown for their unit.
#[derive(Serialize)]
struct Presets {
    unit: &'static str,
    amounts: [u32; 3],
}

#[derive(Serialize)]
struct Row {
    id: String,
    code: String,
    label: Option<String>,
    /// What it is searched by, and picked by.
    words: String,
    state: &'static str,
    access: String,
    is_permanent: bool,
    /// When the access of its server ended, or how long it has left.
    ended: Option<DatedText>,
    left: Option<DatedText>,
    /// The one that used it.
    server: Option<UsedBy>,
    is_active: bool,
    remove: String,
    question: String,
}

#[derive(Serialize)]
struct UsedBy {
    id: String,
    name: String,
}

pub async fn activation(visit: Visit) -> Response {
    let codes = activation_codes::read(visit.engine(), visit.admin());
    let codes = read_long_answer_or_say::<Vec<Code>>(codes).await;
    let console = Console::of(&visit.session, PATH).described(text("cns_codes_desc"));
    let page = CodesPage::of(codes);
    visit.show(TEMPLATE, &console, "codes", &page).await
}

impl CodesPage {
    fn of(codes: Result<Vec<Code>, String>) -> Self {
        let (codes, failure) = match codes {
            Ok(codes) => (codes, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        let count = |state: State| codes.iter().filter(|code| code.state() == state).count();
        Self {
            failure,
            kinds: KINDS
                .iter()
                .map(|(kind, name)| SelectOption::of(kind, name, *kind == PERMANENT))
                .collect(),
            units: UNITS
                .iter()
                .map(|(unit, name, _)| SelectOption::of(unit, name, *unit == USUAL_UNIT))
                .collect(),
            presets: UNITS
                .iter()
                .map(|(unit, _, amounts)| Presets {
                    unit,
                    amounts: *amounts,
                })
                .collect(),
            tools: ListTools::of(
                "cns_codes_search",
                ("cns_codes_count_one", "cns_codes_count_many"),
                &[
                    ("", "cns_filter_all", codes.len()),
                    (State::Free.id(), "cns_codes_free", count(State::Free)),
                    (State::Used.id(), "cns_codes_used", count(State::Used)),
                    (State::Off.id(), "cns_codes_off", count(State::Off)),
                ],
            ),
            rows: codes.into_iter().map(Row::of).collect(),
            text: texts(TEXTS),
        }
    }
}

impl State {
    fn id(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Used => "used",
            Self::Off => "off",
        }
    }
}

impl Code {
    fn state(&self) -> State {
        let is_used = self.used_by_guild_id.is_some();
        if is_used && self.access_expired_at.is_none() {
            State::Used
        } else if !is_used && self.is_active {
            State::Free
        } else {
            State::Off
        }
    }

    /// `Permanent`, `Essai 15 jours`.
    fn access(&self) -> String {
        let kind = KINDS.iter().find(|(kind, _)| *kind == self.access_type);
        let kind = text(kind.unwrap_or(&KINDS[0]).1);
        match self.duration_minutes.filter(|_| !self.is_permanent()) {
            Some(minutes) if minutes > 0 => format!("{kind} {}", length(minutes)),
            _ => kind,
        }
    }

    fn is_permanent(&self) -> bool {
        self.access_type == PERMANENT
    }
}

impl Row {
    fn of(code: Code) -> Self {
        let words = [
            Some(&code.code),
            code.label.as_ref(),
            code.guild_name.as_ref(),
            code.used_by_guild_id.as_ref(),
        ];
        let words: Vec<&str> = words.into_iter().flatten().map(String::as_str).collect();
        let words = words.join("\n");
        let at = |date: &DateTime<Utc>| LocalDate::of(date, Written::DayAndTime, &ZONE);
        let expires_at = code.access_expires_at.as_ref();
        let expires_at = expires_at.filter(|_| code.access_expired_at.is_none());
        let question = match code.guild_name.as_deref() {
            Some(name) => format!(
                "{}\n{}",
                text_with("cns_codes_remove_used", &[("name", name)]),
                text("cns_codes_remove_used_desc")
            ),
            None => text_with("cns_codes_remove_free", &[("code", &code.code)]),
        };
        Self {
            words,
            state: code.state().id(),
            access: code.access(),
            is_permanent: code.is_permanent(),
            ended: code
                .access_expired_at
                .as_ref()
                .map(|date| DatedText::of("cns_codes_ended", at(date))),
            left: expires_at.map(|date| {
                let time = length(minutes_to(date));
                // Its `{date}` stays, which the browser writes.
                let said = text_with("cns_codes_left", &[("time", &time)]);
                DatedText::said(&said, at(date))
            }),
            remove: text(if code.used_by_guild_id.is_some() {
                "cns_codes_revoke"
            } else {
                "cns_codes_remove"
            }),
            question,
            server: code.used_by_guild_id.map(|id| UsedBy {
                id,
                name: code
                    .guild_name
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| text("cns_server_unknown")),
            }),
            is_active: code.is_active,
            id: code.id,
            code: code.code,
            label: code.label.filter(|label| !label.is_empty()),
        }
    }
}

/// How many minutes are left before `date`, the one under way included.
fn minutes_to(date: &DateTime<Utc>) -> i64 {
    let seconds = (*date - Utc::now()).num_seconds().max(0);
    (seconds as f64 / 60.0).ceil() as i64
}

/// `15 jours`, `2 heures 30 minutes`: the two largest units.
fn length(minutes: i64) -> String {
    let unit = |count: i64, name: &str| {
        let form = if count > 1 { "many" } else { "one" };
        text_with(
            &format!("da_age_{name}_{form}"),
            &[("count", &count.to_string())],
        )
    };
    let (days, hours) = (
        minutes / MINUTES_PER_DAY,
        minutes % MINUTES_PER_DAY / MINUTES_PER_HOUR,
    );
    let rest = minutes % MINUTES_PER_HOUR;
    let (first, second) = if days > 0 {
        (unit(days, "day"), (hours, "hour"))
    } else if hours > 0 {
        (unit(hours, "hour"), (rest, "minute"))
    } else {
        return unit(minutes.max(1), "minute");
    };
    match second {
        (0, _) => first,
        (count, name) => format!("{first} {}", unit(count, name)),
    }
}
