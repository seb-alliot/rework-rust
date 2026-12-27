//! `/admin/whitelabel`: the bots Kotbo runs under another name, and the
//! servers' own ones, as `admin/WhiteLabel.svelte`. `?open=` shows one beside
//! the list, with the servers it serves.
mod bot_answers;
mod page_content;
mod page_texts;

use runique::prelude::*;

use administration_frame::{console::Console, visit::Visit};
use administration_servers::whitelabel as instances;
use bot_answers::{Details, Instances, Servers};
use page_content::{InstancesPage, Panel, Row};
use page_texts::TEXTS;
use tools::{
    answers::route_answers::{path_with, read_long_answer_or_say},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/whitelabel.html";

const PATH: &str = "/admin/whitelabel";

/// What the name of a server's own bot starts with.
const OF_SERVER: &str = "cb-";

#[derive(Deserialize)]
pub struct Asked {
    /// The instance shown beside the list.
    open: Option<String>,
}

pub async fn whitelabel(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let list = instances::read(visit.engine(), visit.admin());
    let (list, opened) = tokio::join!(
        read_long_answer_or_say::<Instances>(list),
        opened_panel(&visit, asked.open.as_deref()),
    );
    let mut failures = Vec::new();
    let list = list.unwrap_or_else(|why| {
        failures.push(why);
        Instances {
            instances: Vec::new(),
        }
    });
    let panel = match opened.transpose() {
        Ok(panel) => panel,
        Err(why) => {
            failures.push(why);
            None
        }
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_wl_desc"));
    let page = InstancesPage {
        failures,
        rows: list.instances.into_iter().map(Row::of).collect(),
        panel,
        created: text_with("awl_instance_created", &[("name", "{instance.name}")]),
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "whitelabel", &page).await
}

async fn opened_panel(visit: &Visit, id: Option<&str>) -> Option<Result<Panel, String>> {
    let id = id.filter(|id| !id.is_empty())?;
    let details = async {
        instances::read_one(visit.engine(), visit.admin(), path_with("instance_id", id)?).await
    };
    let (details, servers) = tokio::join!(
        read_long_answer_or_say::<Details>(details),
        visit.ask_bot::<Servers>("/api/admin/guilds"),
    );
    Some(details.map(|details| Panel::of(details.instance, servers.map(|answer| answer.guilds))))
}
