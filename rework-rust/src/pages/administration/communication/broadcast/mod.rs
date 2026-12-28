//! `/admin/broadcast`: the announcements sent to every server, as
//! `admin/Broadcast.svelte`. Its five views come with the page, so that a draft
//! outlives a look at the others; `?open=` shows the report of one beside the
//! history.
mod answers;
mod channels;
mod draft_answer;
mod followed;
mod history;
mod library;
mod page_content;
mod page_texts;
mod writes;

use runique::prelude::*;

use administration_communication::broadcast::{media, read_emojis, templates as saved_templates};
use administration_frame::{console::Console, visit::Visit};
use answers::{Emojis, Logs, Media, SavedTemplates, Servers};
use followed::Followed;
use history::Report;
use page_content::{Answers, BroadcastPage};
use tools::{
    answers::route_answers::{query_in, read_answer, read_long_answer_or_say},
    writing::translated_texts::text,
};
pub use writes::{
    cancel, choose_channel, clear_source, follow, follow_all, remove, remove_picture,
    remove_template, save_source, save_template, send, simulate,
};

const TEMPLATE: &str = "pages/administration/broadcast.html";

const PATH: &str = "/admin/broadcast";

const HISTORY: &str = "/api/admin/broadcast?limit=50";

const CHANNELS: &str = "/api/admin/broadcast/channels";

const COMPOSE: &str = "compose";

const VIEWS: [(&str, &str); 5] = [
    (COMPOSE, "cns_bc_tab_compose"),
    ("media", "anx_exp_images"),
    ("templates", "giv_tab_templates"),
    ("channels", "cns_channels_title"),
    ("history", "ste_history"),
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    tab: String,
    open: String,
}

pub async fn broadcast(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let answers = read_all(&visit).await;
    show(asked, visit, answers, Followed::before()).await
}

/// What the page is made of.
async fn read_all(visit: &Visit) -> Answers {
    let pictures = async {
        let latest = query_in("/media?limit=60")?;
        media::read(visit.engine(), visit.admin(), latest).await
    };
    let saved = saved_templates::read(visit.engine(), visit.admin());
    let (logs, servers, pictures, saved, emojis) = tokio::join!(
        visit.ask_bot_or_say::<Logs>(HISTORY),
        visit.ask_bot_or_say::<Servers>(CHANNELS),
        read_long_answer_or_say::<Media>(pictures),
        read_long_answer_or_say::<SavedTemplates>(saved),
        read_answer::<Emojis>(read_emojis(visit.admin())),
    );
    Answers {
        logs: logs.map(|read| read.logs),
        servers,
        pictures,
        saved: saved.map(|read| read.templates),
        emojis: emojis.unwrap_or_default().emojis,
    }
}

async fn show(asked: Asked, visit: Visit, answers: Answers, followed: Followed) -> Response {
    let listed = answers.logs.as_deref().unwrap_or_default();
    // One deleted since is simply closed.
    let report = match listed.iter().find(|log| log.id == asked.open) {
        Some(log) => Some(Report::read(&visit, log).await),
        None => None,
    };
    let page = BroadcastPage::of(answers, report, followed, &asked.tab);
    let console = Console::of(&visit.session, PATH).described(text("cns_bc_desc"));
    visit.show(TEMPLATE, &console, "broadcast", &page).await
}
