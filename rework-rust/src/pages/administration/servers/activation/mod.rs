//! `/admin/activation`: the codes that open Kotbo to a server, and making one,
//! as `admin/Activation.svelte`. `activation.js` works the form out.
mod codes;

use runique::prelude::*;

use administration_frame::{console::Console, searched_list::ListTools, visit::Visit};
use administration_servers::activation_codes;
use codes::{Code, Row, State};
use tools::{
    answers::route_answers::read_long_answer_or_say,
    forms::form_choices::SelectOption,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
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
    text: &'static Texts,
}

/// The usual lengths, shown for their unit.
#[derive(Serialize)]
struct Presets {
    unit: &'static str,
    amounts: [u32; 3],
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
            text: kept_texts(TEXTS),
        }
    }
}
