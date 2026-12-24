//! `/dashboard/{guild_id}/lotteries`: members get tickets, the bot draws the
//! winners. The address holds the tab (`?tab=history`, `?tab=overview`), the
//! form (`?new=1`, `?copy={id}`, `?edit={id}`) and the sales of a lottery
//! (`?stats={id}`), with the member looked for in them (`&member=`).
pub mod answer;
mod cards;
mod form;
pub mod labels;
pub mod lines;
mod overview;
mod page_content;
mod page_texts;
mod routes;
mod sales;
pub mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use answer::{Answer, Lottery, Status};
use base::common::web::response::Failure;
use form::Start;
use page_content::show;
use page_texts::TEXTS;
use pages_core::dashboard::shared::page::member_visit::Visit;

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/economy/lotteries.html";

/// What the tabs and the buttons change, for htmx.
const PART: &str = "pages/dashboard/economy/_lotteries_content.html";

const PATH: &str = "/lotteries";

const MODULE: &str = "lottery";

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Tab {
    #[default]
    Current,
    History,
    /// For who runs the server: it says what each member played.
    Overview,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    #[serde(default)]
    tab: Tab,
    new: Option<String>,
    copy: Option<String>,
    edit: Option<String>,
    stats: Option<String>,
    member: Option<String>,
}

pub async fn lotteries(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

impl Tab {
    /// What its address asks, without the `?`.
    fn asks(self) -> &'static str {
        match self {
            Self::Current => "",
            Self::History => "tab=history",
            Self::Overview => "tab=overview",
        }
    }

    fn address(self, page: &str) -> String {
        match self.asks() {
            "" => page.to_owned(),
            asks => format!("{page}?{asks}"),
        }
    }
}

/// What the address opens over the list, once checked.
enum Window<'a> {
    Form(Start<'a>),
    Sales(&'a Lottery),
}

impl Asked {
    fn tab_for(&self, may_manage: bool) -> Tab {
        match self.tab {
            Tab::Overview if !may_manage => Tab::Current,
            tab => tab,
        }
    }

    /// The same tab, without its window.
    fn closed(self) -> Self {
        Self {
            tab: self.tab,
            ..Self::default()
        }
    }

    /// A lottery that is gone, or closed to the member, opens nothing.
    fn window<'a>(&self, answer: &'a Answer, may_manage: bool) -> Option<Window<'a>> {
        if !may_manage {
            return None;
        }
        let find = |id: &Option<String>| {
            let id = id.as_deref()?;
            answer.lotteries.iter().find(|lottery| lottery.id == id)
        };
        if let Some(lottery) = find(&self.edit).filter(|lottery| !lottery.is_over()) {
            Some(Window::Form(Start::Edit(lottery)))
        } else if let Some(lottery) = find(&self.copy) {
            Some(Window::Form(Start::Copy(lottery)))
        } else if self.new.is_some() {
            Some(Window::Form(Start::Blank))
        } else {
            let sold = find(&self.stats).filter(|lottery| lottery.status != Status::Draft);
            sold.map(Window::Sales)
        }
    }
}

impl Answer {
    /// The open ones, the next draw first, then the drafts.
    fn current(&self) -> Vec<&Lottery> {
        let mut current: Vec<_> = self
            .lotteries
            .iter()
            .filter(|lottery| !lottery.is_over())
            .collect();
        current.sort_by_key(|lottery| match lottery.status {
            Status::Open => (0, lottery.ends_at.timestamp()),
            _ => (1, 0),
        });
        current
    }
}

/// Where the list shows `lottery`.
fn place_of(lottery: &Lottery, address: &str) -> String {
    let list = if lottery.is_over() {
        Tab::History.address(address)
    } else {
        address.to_owned()
    };
    format!("{list}#lottery-{}", lottery.id)
}
