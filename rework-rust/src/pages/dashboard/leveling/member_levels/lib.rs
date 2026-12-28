//! `/dashboard/{guild_id}/leveling`: how members earn XP, what each level asks for
//! and gives, and who is the first. Each tab saves its own settings.
mod answer;
mod level_curve;
mod page_content;
mod routes;
mod steps;
mod tab_pages;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::{Loaded, Refused, load, read, show};
use tools::{
    figures::measures::CountedTab,
    page::page_links::link_to,
    writing::translated_texts::{number, text},
};

pub use routes::routes;
pub use writes::{
    add_reward, change_resync, create_channel, create_channel_at_start, draw_multipliers,
    plan_boost, read_resync, remove_reward, resume, save, stop_boost,
};

const TEMPLATE: &str = "pages/dashboard/leveling/member_levels.html";

/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/leveling/_member_levels_content.html";

const PATH: &str = "/leveling";

const MODULE: &str = "leveling";

const MEMBERS: &str = "members";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Presets,
    Gains,
    Progression,
    Announcements,
    Leaderboard,
    Import,
}

impl Tab {
    /// The presets are the way in, not one of the tabs.
    const SHOWN: [(Self, &'static str, &'static str, &'static str); 5] = [
        (Self::Gains, "gains", "lv_tab_gains", "settings"),
        (
            Self::Progression,
            "progression",
            "lv_tab_progression",
            "graduation-cap",
        ),
        (
            Self::Announcements,
            "annonces",
            "lv_tab_announcements",
            "bell",
        ),
        (
            Self::Leaderboard,
            "leaderboard",
            "lv_tab_leaderboard",
            "graduation-cap",
        ),
        (Self::Import, "import", "lv_tab_import", "upload"),
    ];

    /// Any other name opens the presets: the old dashboard's links still lead
    /// somewhere.
    fn named(name: Option<&str>) -> Self {
        Self::SHOWN
            .into_iter()
            .find_map(|(tab, each, ..)| (Some(each) == name).then_some(tab))
            .unwrap_or(Self::Presets)
    }

    /// Empty for the presets.
    fn name(self) -> &'static str {
        let shown = Self::SHOWN.iter().find(|(tab, ..)| *tab == self);
        shown.map(|(_, name, ..)| *name).unwrap_or_default()
    }

    fn address(self, guild_id: &str) -> String {
        match self.name() {
            "" => link_to(guild_id, PATH),
            name => link_to(guild_id, &format!("{PATH}/{name}")),
        }
    }

    /// `count`: the members of the ranking.
    fn all(shown: Self, guild_id: &str, may_manage: bool, count: Option<i64>) -> Vec<CountedTab> {
        Self::SHOWN
            .into_iter()
            .filter(|(each, ..)| *each != Self::Import || may_manage)
            .map(|(each, _, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: each.address(guild_id),
                active: each == shown,
                count: count
                    .filter(|count| *count > 0 && each == Self::Leaderboard)
                    .map(number),
            })
            .collect()
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    q: Option<String>,
    page: Option<i64>,
}

pub async fn member_levels(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(loaded) = load(&engine, &visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let tab = match tab_in(in_path) {
        Tab::Import if !loaded.may_manage => Tab::Presets,
        tab => tab,
    };
    Ok(Box::pin(show(&visit, request, tab, &asked, loaded, None)).await)
}

fn tab_in(in_path: Result<Path<InPath>, PathRejection>) -> Tab {
    let name = in_path.ok().and_then(|Path(InPath { tab })| tab);
    Tab::named(name.as_deref())
}

/// The step of a field that holds `value`: a tenth, unless it is finer already.
fn step_of(value: f64) -> &'static str {
    let tenths = value * 10.0;
    if (tenths - tenths.round()).abs() < 1e-9 {
        "0.1"
    } else {
        "any"
    }
}
