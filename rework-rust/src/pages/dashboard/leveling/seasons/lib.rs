//! `/dashboard/{guild_id}/seasons`: a ranking of the XP earned over a while,
//! with rewards at its end. The address holds the tab (`?tab=all`), the form
//! (`?new=1`, `?edit={id}`), the final ranking shown (`?board={id}`) and the
//! measure compared (`?metric=`).
mod announcements;
mod answer;
mod current_season;
mod facts;
mod form;
mod page_content;
mod page_texts;
mod prizes;
mod rankings;
mod routes;
mod standings;
mod writes;

use runique::chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use answer::{Answer, Season, Stats};
use base_web::response::Failure;
use dashboard_frame::{people::assignable_roles::AssignableRoles, visit::member_visit::Visit};
use page_content::{load, show};
use tools::{forms::form_choices::Choice, page::page_links::link_to};

pub use routes::routes;
pub use writes::{change_season, instant, new_line, save_season};

const TEMPLATE: &str = "pages/dashboard/leveling/seasons.html";

/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/leveling/_seasons_content.html";

const PATH: &str = "/seasons";

const MODULE: &str = "seasons";

const ECONOMY: &str = "economy";

const ALL: &str = "all";

const PODIUM: usize = 3;

/// A figure of a season: its key, its label, and how to read it.
type Measure = (&'static str, &'static str, fn(&Stats) -> i64);

/// The figures of an ended season that can be compared.
const MEASURES: [Measure; 3] = [
    ("participants", "sea_stats_participants", |stats| {
        stats.participants
    }),
    ("totalXp", "sea_stats_total_xp", |stats| stats.total_xp),
    ("topXp", "sea_stats_top_xp", |stats| stats.top_xp),
];

#[derive(Default, Deserialize)]
pub struct Asked {
    tab: Option<String>,
    new: Option<String>,
    edit: Option<String>,
    board: Option<String>,
    metric: Option<String>,
}

/// What the page is made from.
struct Reader<'a> {
    answer: &'a Answer,
    roles: &'a AssignableRoles,
    channels: Vec<Choice>,
    economy_is_on: bool,
    may_manage: bool,
    guild_id: &'a str,
    address: &'a str,
    zone: Tz,
}

pub async fn seasons(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(loaded) = load(&engine, &visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    show(&visit, request, &asked, loaded, None).await
}

impl Asked {
    fn is_all(&self) -> bool {
        self.tab.as_deref() == Some(ALL)
    }

    /// What the address of the page holds, `?` included.
    fn query(&self) -> String {
        let asked = [
            ("tab", &self.tab),
            ("new", &self.new),
            ("edit", &self.edit),
            ("board", &self.board),
            ("metric", &self.metric),
        ];
        let asked: Vec<_> = asked
            .into_iter()
            .filter_map(|(name, value)| {
                let value = runique::urlencoding::encode(value.as_ref()?);
                Some(format!("{name}={value}"))
            })
            .collect();
        if asked.is_empty() {
            return String::new();
        }
        format!("?{}", asked.join("&"))
    }

    fn address(&self, guild_id: &str) -> String {
        format!("{}{}", link_to(guild_id, PATH), self.query())
    }
}

impl Reader<'_> {
    fn all_address(&self) -> String {
        format!("{}?tab={ALL}", self.address)
    }

    fn board_address(&self, season: &Season) -> String {
        format!("{}&board={}", self.all_address(), season.id)
    }
}
