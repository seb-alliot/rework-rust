//! `/dashboard/{guild_id}/drops`: what falls in the channels of the server, as
//! `Drops.svelte` shows it. One form holds the shared settings and those of
//! each kind. The address holds the only kind the history shows (`?history=XP`)
//! and the date the drops shown are older than (`?before=`); htmx also asks for the
//! winners of one (`?winners=`).
mod global_form;
mod history;
mod kind_form;
mod page_content;
mod past_drops;
mod routes;
mod rules;
mod saved;
mod steps;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use self::{
    history::Place,
    kind_form::SHOWN,
    saved::{Catalogue, GameItem},
};
use base::common::web::response::Failure;
use guild_drops as drops;
use guild_economy as economy;
use page_content::{load, show};
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::htmx_forms::is_from_htmx,
    page::{member_visit::Visit, page_links::link_to},
};
use past_drops::{HISTORY, HISTORY_ID, OLDER, OLDER_ID, show_history, show_winners};

pub use routes::routes;
pub use writes::{new_item, resume, save};

const TEMPLATE: &str = "pages/dashboard/leveling/drops.html";

/// What the form changes, for htmx.
const PART: &str = "pages/dashboard/leveling/_drops_content.html";

const PATH: &str = "/drops";

const MODULE: &str = "drops";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The only kind the history shows.
    history: Option<String>,
    /// The drops that fell before that instant.
    before: Option<String>,
    /// The drop whose winners are asked for.
    winners: Option<String>,
}

impl Asked {
    /// `None` too for a kind the page doesn't know.
    fn kind(&self) -> Option<&'static str> {
        let asked = self.history.as_deref()?;
        let shown = SHOWN.iter().find(|(key, ..)| *key == asked);
        shown.map(|&(key, ..)| key)
    }

    /// The page, with its history as it is now.
    fn address(&self, guild_id: &str) -> String {
        let here = link_to(guild_id, PATH);
        match self.kind() {
            Some(kind) => format!("{here}?history={kind}"),
            None => here,
        }
    }

    fn place<'a>(&self, here: &'a str) -> Place<'a> {
        Place {
            here,
            kind: self.kind(),
            is_older: self.before.is_some(),
        }
    }
}

pub async fn drops(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    if !is_from_htmx(&request.headers) {
        return show(&engine, &visit, request, &asked).await;
    }
    if let Some(drop_id) = &asked.winners {
        return show_winners(&engine, &visit, request, drop_id).await;
    }
    let target = request.headers.get("hx-target");
    let is_for = |id: &str| target.is_some_and(|target| target.as_bytes() == id.as_bytes());
    let template = if is_for(HISTORY_ID) {
        HISTORY
    } else if is_for(OLDER_ID) {
        OLDER
    } else {
        return show(&engine, &visit, request, &asked).await;
    };
    show_history(&engine, &visit, request, &asked, template).await
}

/// The items of the game; none when they can't be read.
async fn catalogue(visit: &Visit) -> Vec<GameItem> {
    let answer = economy::objects::items::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Catalogue>(answer).await;
    answer.map(|answer| answer.items).unwrap_or_default()
}
