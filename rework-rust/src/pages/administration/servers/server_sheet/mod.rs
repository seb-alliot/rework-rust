//! `/admin/servers/{guild_id}`: all the bot knows of a server. Its parts come
//! together and `shown_panels.js` goes from one to the other, but for the
//! members, longer to read, which are asked for when they are opened.
pub(crate) mod activity;
pub(crate) mod answer;
mod members;
pub(crate) mod overview;
mod page_content;
mod page_texts;
mod setup;

use runique::prelude::*;

use self::{
    answer::Sheet,
    members::Answer,
    overview::{CURVES, DRAWINGS},
};
use crate::layout::{console::Console, visit::Visit};
use base::common::writing::format::is_discord_id;
use page_content::{ServerSheet, headed};
use pages_core::dashboard::shared::{page::page_links::query_of, writing::translated_texts::text};

const TEMPLATE: &str = "pages/administration/server_sheet.html";

const PARENT: &str = "/admin/servers";

const MEMBERS: &str = "members";

/// The parts of the sheet and their names.
const VIEWS: [(&str, &str); 6] = [
    ("overview", "cns_sheet_overview"),
    ("activity", "cns_sheet_activity"),
    (MEMBERS, "cns_members"),
    ("setup", "cns_sheet_setup"),
    ("moderation", "cns_space_moderation"),
    ("journal", "cns_sheet_journal"),
];

const PERIODS: [(&str, &str); 3] = [
    ("7", "cns_days_7"),
    ("30", "cns_days_30"),
    ("90", "cns_days_90"),
];

const USUAL_PERIOD: &str = "30";

#[derive(Deserialize)]
pub struct GuildInPath {
    guild_id: String,
}

/// What of the sheet is shown.
#[derive(Deserialize)]
pub struct Asked {
    days: Option<String>,
    view: Option<String>,
    curve: Option<String>,
    drawing: Option<String>,
}

/// The same once checked. Its links say it whole: the script reads there what
/// each one shows.
#[derive(Clone, Copy)]
struct Picked {
    days: &'static str,
    view: &'static str,
    curve: &'static str,
    drawing: &'static str,
}

/// `asked` if it is one of `choices`, else `usual`.
pub(crate) fn known(
    choices: &[(&'static str, &str)],
    asked: Option<&str>,
    usual: &'static str,
) -> &'static str {
    choices
        .iter()
        .find(|(value, _)| Some(*value) == asked)
        .map_or(usual, |(value, _)| *value)
}

impl Picked {
    fn of(asked: &Asked) -> Self {
        Self {
            days: known(&PERIODS, asked.days.as_deref(), USUAL_PERIOD),
            view: known(&VIEWS, asked.view.as_deref(), VIEWS[0].0),
            curve: known(&CURVES, asked.curve.as_deref(), CURVES[0].0),
            drawing: known(&DRAWINGS, asked.drawing.as_deref(), DRAWINGS[0].0),
        }
    }

    fn link(self) -> String {
        query_of(&[
            ("days", self.days),
            ("view", self.view),
            ("curve", self.curve),
            ("drawing", self.drawing),
        ])
    }
}

pub async fn server_sheet(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Response {
    if !is_discord_id(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let picked = Picked::of(&asked);
    let days = picked.days;
    let sheet = format!("/api/admin/insights/guilds/{guild_id}?days={days}");
    let members = format!("/api/admin/insights/guilds/{guild_id}/members?days={days}");
    let (sheet, members) = tokio::join!(visit.ask_bot_or_say::<Sheet>(&sheet), async {
        if picked.view == MEMBERS {
            Some(visit.ask_bot_or_say::<Answer>(&members).await)
        } else {
            None
        }
    },);
    let (heading, description) = match &sheet {
        Ok(sheet) => headed(sheet),
        Err(_) => (text("cns_server_unknown"), String::new()),
    };
    let console =
        Console::of(&visit.session, PARENT).under(PARENT, "cns_all_servers", heading, description);
    let page = ServerSheet::of(guild_id, sheet, members, picked);
    visit.show(TEMPLATE, &console, "server", &page).await
}
