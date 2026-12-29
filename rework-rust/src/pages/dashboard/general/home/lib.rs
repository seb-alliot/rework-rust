//! `/dashboard/{guild_id}`: the home page of a server. Under the greeting and what
//! there is to do, the blocks the member chose, drawn from the layout they saved.
//! `?layout=channels-1-2,…` answers these blocks alone: the script of the page asks
//! for those that take time to read once it is there, for others while the member lays
//! the page out, and what is changed in one of them is answered the same way (`writes`).
mod blocks;
mod cards;
mod home_blocks;
pub mod kept_layouts;
mod layout;
mod opened_home;
mod routes;
mod studio;
mod texts;
pub mod writes;

use runique::chrono::{Datelike, Timelike};
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use base_web::response::Failure;
use blocks::Block;
use dashboard_frame::visit::member_visit::Visit;
use guild_custom_domains::owner_visited;
use home_blocks::{
    activity_card::{Measure, Period},
    todo_list::{PutAside, Todo},
    wellbeing_agenda::Agenda,
};
use opened_home::Opened;
use studio::{Picture, Saved, Studio};
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/general/home.html";

/// The blocks alone.
const BLOCKS: &str = "pages/dashboard/general/home_blocks.html";

/// The server where Kotbo is helped with.
const SUPPORT: &str = "https://discord.gg/Anh9ed9WRz";
const VOTE: &str = "https://top.gg/bot/1481651387317354598/vote";

/// What the script says by itself: the answer to a form says the rest.
const SAID: [&str; 12] = [
    "home_module_added",
    "home_name_required",
    "home_link_copied",
    "home_share_error",
    "home_preset_exported",
    "home_invalid_format",
    "home_json_import_error",
    "home_layout_exported",
    "home_imported_label",
    "home_my_layout",
    "home_current_export",
    "home_template_applied",
];

/// What the activity card shows, and the ranking whose whole list is open. A value
/// it doesn't know counts as none.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    period: Period,
    metric: Measure,
    all: Option<String>,
    /// Blocks asked for alone.
    layout: Option<String>,
    /// Of the link that shares a layout.
    #[serde(rename = "importPreset")]
    shared: Option<String>,
}

impl Asked {
    fn period(&self) -> Period {
        self.period
    }

    fn metric(&self) -> Measure {
        self.metric
    }

    /// What the links of the other blocks keep in the address.
    fn kept(&self) -> Vec<(&'static str, String)> {
        let mut kept = Vec::new();
        if self.period != Period::default() {
            kept.push(("period", self.period.days().to_string()));
        }
        if self.metric != Measure::default() {
            kept.push(("metric", self.metric.key().to_string()));
        }
        kept
    }
}

/// What `pages/dashboard/general/home.html` shows. A block without its data says so.
#[derive(Serialize)]
struct HomePage {
    greeting: String,
    summary: String,
    /// Said of `TodoPart` and of `BlocksPart`.
    is_part: bool,
    picture: Picture,
    /// A server's own bot leads neither to Kotbo's support nor to its votes.
    is_white_label: bool,
    support: &'static str,
    vote: &'static str,
    todo: Option<Todo>,
    /// `None` out of the wellbeing cell, or when nothing is due.
    agenda: Option<Agenda>,
    blocks: Vec<Block>,
    studio: Studio,
    text: &'static Texts,
}

/// What `home_blocks.html` shows.
#[derive(Serialize)]
struct BlocksPart {
    blocks: Vec<Block>,
    here: String,
    /// Once what it counts has changed: it takes the place of the one shown, and the
    /// bell of the top bar with it.
    summary: Option<String>,
    text: &'static Texts,
}

/// What `_home_todo.html` shows.
#[derive(Serialize)]
struct TodoPart {
    todo: Option<Todo>,
    summary: String,
    is_part: bool,
    text: &'static Texts,
}

/// `/dashboard/{guild_id}/home`: what the page sends goes under it.
fn here(guild_id: &str) -> String {
    format!("{}/home", link_to(guild_id, "/"))
}

pub async fn home(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(opened) = Opened::read(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if let Some(written) = &asked.layout {
        let items = layout::read_block_list(written);
        let part = BlocksPart {
            blocks: opened.blocks(&engine, &visit, &asked, items).await?,
            here: here(visit.guild_id()),
            summary: None,
            text: kept_texts(texts::TEXTS),
        };
        return Ok(visit.show_part(BLOCKS, "home", &part).await);
    }

    let saved = Saved::read(&engine, &visit).await?;
    let layout = layout::complete(saved.layout.as_ref());
    // A layout saved before a right was withdrawn keeps the block: it isn't shown.
    let shown = layout.iter().filter(|item| item.visible).cloned().collect();
    let ((todo, summary), agenda, blocks, owner) = tokio::join!(
        opened.waiting(&engine, &visit, saved.aside),
        Agenda::ask(&visit, &opened.state, &opened.zone),
        opened.first_blocks(&engine, &visit, &asked, shown),
        owner_visited(&engine.db, visit.headers()),
    );
    let blocks = blocks?;
    let now = Utc::now().with_timezone(&opened.zone);
    let page = HomePage {
        greeting: text_with(
            match now.hour() {
                18.. => "home_greeting_evening",
                12.. => "home_greeting_afternoon",
                _ => "home_greeting_morning",
            },
            &[("name", &visit.member.session.username)],
        ),
        summary,
        is_part: false,
        picture: Picture::of_day(now.weekday().num_days_from_sunday() as usize),
        is_white_label: owner?.is_some(),
        support: SUPPORT,
        vote: VOTE,
        todo,
        agenda,
        blocks,
        studio: Studio {
            // As `layout_presets` draws them, so that it fits in an address.
            shared: asked.shared.clone().filter(|token| {
                let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
                !token.is_empty() && token.chars().all(fits)
            }),
            ..Studio::of(here(visit.guild_id()), &layout, |id| {
                opened.is_open(&visit, id)
            })
        },
        text: kept_texts(texts::TEXTS),
    };

    Ok(visit.show(TEMPLATE, &opened.shell, "home", &page).await)
}
