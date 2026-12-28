//! `/admin/config`: the maintenance of the bot and the errors it didn't expect,
//! as `admin/Config.svelte`. The errors come by group, the same one coming back
//! at every message; `?open=` shows those of a group, `?cursor=` the older ones.
use runique::prelude::*;

use administration_frame::{
    console::Console,
    figures::{ZONE, ago},
    visit::Visit,
};
use administration_supervision::{bot_errors, maintenance};
use base_web::response::Failure;
use tools::{
    answers::route_answers::{query_in, read_long_answer_or_say},
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, counted, number, text, text_with},
    },
};

use crate::bot_status::{self, BotStatus};

const TEMPLATE: &str = "pages/administration/configuration.html";
pub const PATH: &str = "/admin/config";
/// From how many times on an error is shown as serious.
const MANY: i64 = 10;

const TEXTS: &[&str] = &[
    "cns_cfg_off",
    "cns_cfg_older",
    "cns_cfg_on",
    "cns_cfg_purge_all",
    "cns_cfg_purge_group",
    "cns_cfg_turn_on",
    "cns_refresh",
    "d7_error_stream",
    "d7_loading_error",
    "d7_maintenance_activate",
    "d7_maintenance_deactivate",
    "d7_maintenance_mode",
    "d7_maintenance_off_desc",
    "d7_maintenance_on_desc",
    "d7_no_errors_detected",
    "d7_purge",
    "d7_purge_logs_confirm",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    open: String,
    cursor: String,
}

#[derive(Deserialize)]
struct Maintenance {
    maintenance: bool,
}

#[derive(Default, Deserialize)]
struct Groups {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    /// The last one of its errors.
    id: String,
    message: String,
    source: Option<String>,
    count: i64,
    first_at: DateTime<Utc>,
    last_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Errors {
    errors: Vec<BotError>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotError {
    message: String,
    stack: Option<String>,
    source: Option<String>,
    created_at: DateTime<Utc>,
}

/// What `pages/administration/configuration.html` shows.
#[derive(Serialize)]
struct Configuration {
    /// `None` when it can't be read.
    in_maintenance: Option<bool>,
    maintenance_failure: Option<String>,
    log_failure: Option<String>,
    bot_status: BotStatus,
    bot_status_text: &'static Texts,
    /// How many groups and errors.
    counted: String,
    groups: Vec<GroupLine>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct GroupLine {
    id: String,
    message: String,
    source: String,
    last: String,
    /// Empty for an error seen once.
    first: String,
    count: String,
    is_frequent: bool,
    question: String,
    /// Opens it, or closes it.
    href: String,
    /// Its errors, when it is open.
    opened: Option<Opened>,
}

#[derive(Serialize)]
struct Opened {
    errors: Vec<ErrorLine>,
    older: Option<String>,
}

#[derive(Serialize)]
struct ErrorLine {
    date: LocalDate,
    trace: String,
}

/// What the journal of the errors answers to `query`.
async fn errors(visit: &Visit, query: String) -> Result<Response, Failure> {
    let query = query_in(&format!("{PATH}{query}"))?;
    bot_errors::read(visit.engine(), visit.admin(), query).await
}

pub async fn configuration(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let of_group = query_of(&[("group", &asked.open), ("cursor", &asked.cursor)]);
    let (maintenance, groups, opened, bot_status) = tokio::join!(
        read_long_answer_or_say::<Maintenance>(maintenance::read(visit.engine(), visit.admin())),
        read_long_answer_or_say::<Groups>(errors(&visit, query_of(&[("view", "groups")]))),
        async {
            // One purged since is simply closed.
            if asked.open.is_empty() {
                return None;
            }
            read_long_answer_or_say::<Errors>(errors(&visit, of_group))
                .await
                .ok()
        },
        BotStatus::read(&visit),
    );
    let (in_maintenance, maintenance_failure) = match maintenance {
        Ok(read) => (Some(read.maintenance), None),
        Err(why) => (None, Some(why)),
    };
    let (groups, log_failure) = match groups {
        Ok(read) => (read.groups, None),
        Err(why) => (Vec::new(), Some(why)),
    };
    let total = groups.iter().map(|group| group.count).sum();
    let page = Configuration {
        in_maintenance,
        maintenance_failure,
        counted: if log_failure.is_some() {
            String::new()
        } else {
            format!(
                "{}, {}",
                counted(
                    groups.len() as i64,
                    "cns_cfg_groups_one",
                    "cns_cfg_groups_many"
                ),
                counted(total, "cns_cfg_errors_one", "cns_cfg_errors_many"),
            )
        },
        log_failure,
        bot_status,
        bot_status_text: kept_texts(bot_status::TEXTS),
        groups: lines(groups, opened),
        text: kept_texts(TEXTS),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_cfg_desc"));
    visit.show(TEMPLATE, &console, "configuration", &page).await
}

/// The groups, `opened` under its own. A new error gives its group another id:
/// it is found by what its errors say.
fn lines(groups: Vec<Group>, mut opened: Option<Errors>) -> Vec<GroupLine> {
    groups
        .into_iter()
        .map(|group| {
            let opened = opened.take_if(|opened| {
                opened.errors.first().is_some_and(|error| {
                    error.message == group.message && error.source == group.source
                })
            });
            GroupLine::of(group, opened)
        })
        .collect()
}

impl GroupLine {
    fn of(group: Group, opened: Option<Errors>) -> Self {
        let count = number(group.count);
        let source = group.source.filter(|source| !source.is_empty());
        let when = |name: &str, date| text_with(name, &[("when", &ago(Some(date)))]);
        Self {
            source: source.unwrap_or_else(|| text("d7_unknown")),
            last: when("cns_cfg_last", &group.last_at),
            first: if group.count > 1 {
                when("cns_cfg_first", &group.first_at)
            } else {
                String::new()
            },
            is_frequent: group.count >= MANY,
            question: counted(
                group.count,
                "cns_cfg_purge_question_one",
                "cns_cfg_purge_question_many",
            ),
            href: if opened.is_some() {
                PATH.to_string()
            } else {
                format!("{PATH}{}", query_of(&[("open", &group.id)]))
            },
            opened: opened.map(|errors| Opened {
                older: errors.next_cursor.map(|cursor| {
                    let query = query_of(&[("open", &group.id), ("cursor", &cursor)]);
                    format!("{PATH}{query}")
                }),
                errors: errors.errors.into_iter().map(ErrorLine::of).collect(),
            }),
            count,
            message: group.message,
            id: group.id,
        }
    }
}

impl ErrorLine {
    fn of(error: BotError) -> Self {
        let stack = error.stack.filter(|stack| !stack.is_empty());
        Self {
            date: LocalDate::of(&error.created_at, Written::Precise, &ZONE),
            trace: stack.unwrap_or(error.message),
        }
    }
}
