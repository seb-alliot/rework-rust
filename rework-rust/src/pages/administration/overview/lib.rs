//! `/admin`: what waits for a decision, the figures that count, a server to
//! find, and the health of the bot over time.
mod answers;
mod bot_health;
mod main_figures;
mod routes;
mod server_finder;
mod todo;

use runique::prelude::*;

use self::{
    answers::Answers,
    todo::{Todo, todos},
};
use administration_frame::{console::Console, figures::Tile, visit::Visit};
use bot_health::{HealthCard, MEASURES, WINDOWS};
use main_figures::tiles;
use server_finder::{Done, Finder, Offer, Sent, offers};
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, number},
};

pub use routes::routes;

const TEMPLATE: &str = "pages/administration/overview.html";

const PATH: &str = "/admin";

/// How often the page is read again, in seconds.
const REFRESH: u32 = 60;

const DAYS_OF_A_WEEK: i64 = 7;

/// How many servers the search lists.
const MOST_FOUND: usize = 6;

const FREE_PLAN: &str = "FREE";

const TEXTS: &[&str] = &[
    "adm_err_couldn_t_load_the_servers_try_again",
    "cns_actions_empty",
    "cns_actions_link",
    "cns_actions_title",
    "cns_announce",
    "cns_announcements_empty",
    "cns_announcements_link",
    "cns_announcements_title",
    "cns_finder_all",
    "cns_finder_label",
    "cns_finder_none",
    "cns_finder_placeholder",
    "cns_finder_title",
    "cns_generate_code",
    "cns_health_empty",
    "cns_health_title",
    "cns_measure",
    "cns_offers_empty",
    "cns_offers_label",
    "cns_offers_link",
    "cns_offers_title",
    "cns_period",
    "cns_quiet_desc",
    "cns_quiet_title",
    "cns_refresh",
    "cns_todo_title",
    "adm_err_couldn_t_load_billing_try_again",
];

/// `?window=` and `?metric=`: what the health is drawn of.
#[derive(Deserialize)]
pub struct Asked {
    window: Option<String>,
    metric: Option<String>,
}

/// What `pages/administration/overview.html` shows.
#[derive(Serialize)]
struct Overview {
    todos: Vec<Todo>,
    todo_count: String,
    /// Whether one of them can't wait.
    is_pressing: bool,
    /// Nothing waits, as far as what was read says.
    is_quiet: bool,
    tiles: Vec<Tile>,
    finder: Finder,
    /// `None` when the bot didn't say.
    offers: Option<Vec<Offer>>,
    announcements: Vec<Sent>,
    decisions: Vec<Done>,
    health: HealthCard,
    refresh: u32,
    text: &'static Texts,
}

pub async fn overview(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let window = known(&WINDOWS, asked.window.as_deref());
    let metric = known(&MEASURES, asked.metric.as_deref());
    let answers = Answers::read(&visit, window).await;
    let console = Console::of(&visit.session, PATH);
    let page = Overview::of(answers, window, metric);
    visit.show(TEMPLATE, &console, "overview", &page).await
}

/// `asked` if it is one of `choices`, else the first one.
fn known(choices: &[(&'static str, &str)], asked: Option<&str>) -> &'static str {
    choices
        .iter()
        .find(|(value, _)| Some(*value) == asked)
        .map_or(choices[0].0, |(value, _)| *value)
}

impl Overview {
    fn of(answers: Answers, window: &'static str, metric: &'static str) -> Self {
        let todos = todos(&answers);
        Self {
            todo_count: number(todos.len() as i64),
            is_pressing: todos.iter().any(|todo| todo.tone == "danger"),
            is_quiet: todos.is_empty(),
            todos,
            tiles: tiles(&answers),
            finder: Finder::of(answers.servers),
            offers: answers.billing.map(offers),
            announcements: answers.announcements.into_iter().map(Sent::of).collect(),
            decisions: answers.decisions.into_iter().map(Done::of).collect(),
            health: HealthCard::of(
                answers.stats.as_ref(),
                answers.health.as_ref(),
                window,
                metric,
            ),
            refresh: REFRESH,
            text: kept_texts(TEXTS),
        }
    }
}
